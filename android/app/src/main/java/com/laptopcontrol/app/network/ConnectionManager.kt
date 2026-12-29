package com.laptopcontrol.app.network

import com.laptopcontrol.app.security.AppLog
import com.laptopcontrol.app.ui.model.ConnectionType
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import okhttp3.ConnectionSpec
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.ResponseBody
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

data class ResolvedEndpoint(
    val baseUrl: String,
    val type: ConnectionType,
    val client: OkHttpClient,
    val resolveMs: Long = 0L,
)

/**
 * Races pinned local HTTPS candidates (saved local address + live mDNS discovery)
 * against the Cloudflare Worker relay IN PARALLEL.
 *
 * Security rules:
 * - Rejects non-HTTPS schemes (never downgrades or silently rewrites `http://`).
 * - Local candidates ALWAYS use the certificate-pinned OkHttpClient (no redirects, no fallback).
 * - Relay `/health` ONLY wins if it explicitly reports `agent_online == true` (HTTP 200).
 * - Caps all HTTP response reads to prevent OOM DoS.
 */
object ConnectionManager {
    private const val TAG = "LeashTiming"
    const val MAX_JSON_BYTES = 256L * 1024L
    const val MAX_PHOTO_BYTES = 10L * 1024L * 1024L

    val publicTlsClient: OkHttpClient by lazy {
        OkHttpClient.Builder()
            .connectionSpecs(listOf(ConnectionSpec.RESTRICTED_TLS))
            .followRedirects(false)
            .followSslRedirects(false)
            .connectTimeout(8, TimeUnit.SECONDS)
            .readTimeout(15, TimeUnit.SECONDS)
            .writeTimeout(15, TimeUnit.SECONDS)
            .pingInterval(25, TimeUnit.SECONDS)
            .build()
    }

    fun readBodyCapped(body: ResponseBody?, maxBytes: Long): ByteArray {
        if (body == null) return ByteArray(0)
        val contentLength = body.contentLength()
        if (contentLength > maxBytes) {
            throw IOException("Response exceeded size limit")
        }
        val out = ByteArrayOutputStream()
        val buf = ByteArray(8192)
        var total = 0L
        body.byteStream().use { stream ->
            while (true) {
                val read = stream.read(buf)
                if (read <= 0) break
                total += read
                if (total > maxBytes) {
                    throw IOException("Response exceeded size limit")
                }
                out.write(buf, 0, read)
            }
        }
        return out.toByteArray()
    }

    internal fun requireHttpsEndpointUrl(addr: String, isRelay: Boolean): String? {
        val trimmed = addr.trim()
        if (trimmed.isEmpty() || trimmed.any { it.isWhitespace() || it.isISOControl() }) return null
        if (isRelay) {
            return QrPayloadParser.validateRelayUrl(trimmed)
        }
        val normalized = if (trimmed.contains("://")) {
            if (!trimmed.startsWith("https://", ignoreCase = true)) return null
            trimmed.trimEnd('/')
        } else {
            if (trimmed.contains('@') || trimmed.contains('/') || trimmed.contains('?') || trimmed.contains('#')) {
                return null
            }
            "https://${trimmed.trimEnd('/')}"
        }
        return if (normalized.startsWith("https://", ignoreCase = true)) normalized else null
    }

    suspend fun raceResolve(
        localAddress: String,
        remoteUrl: String,
        pinnedClient: OkHttpClient,
        roomId: String? = null,
        discoverLocal: (suspend () -> String?)? = null,
        upgradeScope: CoroutineScope? = null,
        onLocalUpgrade: ((ResolvedEndpoint) -> Unit)? = null,
    ): ResolvedEndpoint? {
        val startMs = System.currentTimeMillis()
        val firstWinner = CompletableDeferred<ResolvedEndpoint?>()
        val localUpgraded = CompletableDeferred<Boolean>()
        val probeScope = upgradeScope ?: CoroutineScope(SupervisorJob() + Dispatchers.IO)
        val probeJobs = mutableListOf<Job>()
        val localJobs = mutableListOf<Job>()
        val remainingProbes = AtomicInteger(0)

        fun finishIfAllDone() {
            if (remainingProbes.decrementAndGet() == 0) {
                firstWinner.complete(null)
            }
        }

        fun submitWinner(ep: ResolvedEndpoint) {
            val wonFirst = firstWinner.complete(ep)
            if (!wonFirst && ep.type == ConnectionType.Local && onLocalUpgrade != null) {
                if (localUpgraded.complete(true)) {
                    AppLog.i(TAG, "local_upgrade_ready ms=${ep.resolveMs}")
                    onLocalUpgrade(ep)
                }
            }
        }

        val savedLocal = localAddress.trim()
        val savedLocalUrl = requireHttpsEndpointUrl(savedLocal, isRelay = false)
        if (savedLocalUrl != null) {
            remainingProbes.incrementAndGet()
            val job = probeScope.launch(Dispatchers.IO) {
                try {
                    val t0 = System.currentTimeMillis()
                    val ok = probePinnedLocalHealth(savedLocalUrl, pinnedClient)
                    val ms = System.currentTimeMillis() - t0
                    AppLog.i(TAG, "local_saved_probe ok=$ok ms=$ms")
                    if (ok) {
                        submitWinner(
                            ResolvedEndpoint(
                                savedLocalUrl,
                                ConnectionType.Local,
                                pinnedClient,
                                System.currentTimeMillis() - startMs,
                            ),
                        )
                    }
                } finally {
                    finishIfAllDone()
                }
            }
            probeJobs += job
            localJobs += job
        }

        if (discoverLocal != null) {
            remainingProbes.incrementAndGet()
            val job = probeScope.launch(Dispatchers.IO) {
                try {
                    val t0 = System.currentTimeMillis()
                    val discovered = runCatching { discoverLocal() }.getOrNull()?.trim().orEmpty()
                    val discMs = System.currentTimeMillis() - t0
                    AppLog.i(TAG, "mdns_discovery found=${discovered.isNotBlank()} ms=$discMs")
                    if (discovered.isNotBlank() && discovered != savedLocal) {
                        val url = requireHttpsEndpointUrl(discovered, isRelay = false)
                        if (url != null) {
                            val p0 = System.currentTimeMillis()
                            val ok = probePinnedLocalHealth(url, pinnedClient)
                            val pMs = System.currentTimeMillis() - p0
                            AppLog.i(TAG, "local_mdns_probe ok=$ok ms=$pMs")
                            if (ok) {
                                submitWinner(
                                    ResolvedEndpoint(
                                        url,
                                        ConnectionType.Local,
                                        pinnedClient,
                                        System.currentTimeMillis() - startMs,
                                    ),
                                )
                            }
                        }
                    }
                } finally {
                    finishIfAllDone()
                }
            }
            probeJobs += job
            localJobs += job
        }

        val remoteTrimmed = remoteUrl.trim()
        val remoteHttpsUrl = requireHttpsEndpointUrl(remoteTrimmed, isRelay = true)
        if (remoteHttpsUrl != null) {
            remainingProbes.incrementAndGet()
            val job = probeScope.launch(Dispatchers.IO) {
                try {
                    val t0 = System.currentTimeMillis()
                    val online = probeRelayAgentOnline(remoteHttpsUrl, publicTlsClient, roomId)
                    val ms = System.currentTimeMillis() - t0
                    AppLog.i(TAG, "relay_probe agent_online=$online ms=$ms")
                    if (online) {
                        submitWinner(
                            ResolvedEndpoint(
                                remoteHttpsUrl,
                                ConnectionType.Remote,
                                publicTlsClient,
                                System.currentTimeMillis() - startMs,
                            ),
                        )
                    }
                } finally {
                    finishIfAllDone()
                }
            }
            probeJobs += job
        }

        if (remainingProbes.get() == 0) {
            return null
        }

        val winner = try {
            firstWinner.await()
        } catch (ce: CancellationException) {
            probeJobs.forEach { it.cancel() }
            throw ce
        }

        if (winner == null || winner.type == ConnectionType.Local || onLocalUpgrade == null || upgradeScope == null) {
            probeJobs.forEach { it.cancel() }
        } else {
            upgradeScope.launch(Dispatchers.IO) {
                if (localUpgraded.await()) {
                    localJobs.forEach { it.cancel() }
                }
            }
        }

        return winner
    }

    suspend fun resolveForPairing(
        localAddress: String,
        remoteUrl: String,
        pinnedClient: OkHttpClient,
        roomId: String? = null,
        discoverLocal: (suspend () -> String?)? = null,
    ): ResolvedEndpoint? = raceResolve(
        localAddress = localAddress,
        remoteUrl = remoteUrl,
        pinnedClient = pinnedClient,
        roomId = roomId,
        discoverLocal = discoverLocal,
        upgradeScope = null,
        onLocalUpgrade = null,
    )

    private fun probePinnedLocalHealth(baseUrl: String, pinnedClient: OkHttpClient): Boolean = try {
        val req = Request.Builder().url("$baseUrl/health").get().build()
        pinnedClient.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) return false
            val body = String(readBodyCapped(resp.body, MAX_JSON_BYTES), Charsets.UTF_8)
            runCatching { JSONObject(body).optString("status") == "ok" }.getOrDefault(false)
        }
    } catch (e: Exception) {
        AppLog.i(TAG, "local_probe_err=${e.javaClass.simpleName}")
        false
    }

    private fun probeRelayAgentOnline(
        baseUrl: String,
        client: OkHttpClient,
        roomId: String? = null,
    ): Boolean = try {
        val reqBuilder = Request.Builder().url("$baseUrl/health").get()
        if (!roomId.isNullOrBlank()) {
            reqBuilder.header(com.laptopcontrol.app.security.E2eeCrypto.HEADER_RELAY_ROOM, roomId)
        }
        client.newCall(reqBuilder.build()).execute().use { resp ->
            if (!resp.isSuccessful) {
                AppLog.i(TAG, "relay_probe_http=${resp.code}")
                return false
            }
            val body = String(readBodyCapped(resp.body, MAX_JSON_BYTES), Charsets.UTF_8)
            runCatching { JSONObject(body).optBoolean("agent_online", false) }.getOrDefault(false)
        }
    } catch (e: Exception) {
        AppLog.i(TAG, "relay_probe_err=${e.javaClass.simpleName}")
        false
    }
}
