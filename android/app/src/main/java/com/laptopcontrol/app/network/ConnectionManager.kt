package com.laptopcontrol.app.network

import android.util.Log
import com.laptopcontrol.app.ui.model.ConnectionType
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import okhttp3.OkHttpClient
import okhttp3.Request
import org.json.JSONObject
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
 * - Local candidates ALWAYS use the certificate-pinned OkHttpClient (no redirects, no fallback).
 * - Relay `/health` ONLY wins if it explicitly reports `agent_online == true` (HTTP 200).
 * - If relay wins first, `raceResolve` returns immediately while local probes keep racing
 *   in `upgradeScope` (never blocking the caller on local timeouts).
 */
object ConnectionManager {
    private const val TAG = "LeashTiming"

    val publicTlsClient: OkHttpClient by lazy {
        OkHttpClient.Builder()
            .followRedirects(false)
            .followSslRedirects(false)
            .connectTimeout(8, TimeUnit.SECONDS)
            .readTimeout(15, TimeUnit.SECONDS)
            .writeTimeout(15, TimeUnit.SECONDS)
            .pingInterval(25, TimeUnit.SECONDS)
            .build()
    }

    suspend fun raceResolve(
        localAddress: String,
        remoteUrl: String,
        pinnedClient: OkHttpClient,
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
                    Log.i(TAG, "local_upgrade_ready ms=${ep.resolveMs}")
                    onLocalUpgrade(ep)
                }
            }
        }

        val savedLocal = localAddress.trim()
        if (savedLocal.isNotBlank()) {
            remainingProbes.incrementAndGet()
            val job = probeScope.launch(Dispatchers.IO) {
                try {
                    val url = toHttpsUrl(savedLocal)
                    val t0 = System.currentTimeMillis()
                    val ok = probePinnedLocalHealth(url, pinnedClient)
                    val ms = System.currentTimeMillis() - t0
                    Log.i(TAG, "local_saved_probe ok=$ok ms=$ms")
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
                    Log.i(TAG, "mdns_discovery found=${discovered.isNotBlank()} ms=$discMs")
                    if (discovered.isNotBlank() && discovered != savedLocal) {
                        val url = toHttpsUrl(discovered)
                        val p0 = System.currentTimeMillis()
                        val ok = probePinnedLocalHealth(url, pinnedClient)
                        val pMs = System.currentTimeMillis() - p0
                        Log.i(TAG, "local_mdns_probe ok=$ok ms=$pMs")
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
                } finally {
                    finishIfAllDone()
                }
            }
            probeJobs += job
            localJobs += job
        }

        val remoteTrimmed = remoteUrl.trim()
        if (remoteTrimmed.isNotBlank()) {
            remainingProbes.incrementAndGet()
            val job = probeScope.launch(Dispatchers.IO) {
                try {
                    val url = toHttpsUrl(remoteTrimmed)
                    val t0 = System.currentTimeMillis()
                    val online = probeRelayAgentOnline(url, publicTlsClient)
                    val ms = System.currentTimeMillis() - t0
                    Log.i(TAG, "relay_probe agent_online=$online ms=$ms")
                    if (online) {
                        submitWinner(
                            ResolvedEndpoint(
                                url,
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
            // Cancel losing probes immediately when Local won, nothing won, or caller did not ask for background upgrade.
            probeJobs.forEach { it.cancel() }
        } else {
            // Relay won first: return IMMEDIATELY to the caller while local probes continue in upgradeScope.
            // Cancel any remaining local probes as soon as one local candidate upgrades.
            upgradeScope.launch(Dispatchers.IO) {
                if (localUpgraded.await()) {
                    localJobs.forEach { it.cancel() }
                }
            }
        }

        return winner
    }

    /** Pairing helper: resolves either pinned local or relay (allows pairing over relay even without /live). */
    suspend fun resolveForPairing(
        localAddress: String,
        remoteUrl: String,
        pinnedClient: OkHttpClient,
        discoverLocal: (suspend () -> String?)? = null,
    ): ResolvedEndpoint? = raceResolve(
        localAddress = localAddress,
        remoteUrl = remoteUrl,
        pinnedClient = pinnedClient,
        discoverLocal = discoverLocal,
        upgradeScope = null,
        onLocalUpgrade = null,
    )

    private fun toHttpsUrl(addr: String): String =
        "https://${addr.removePrefix("https://").removePrefix("http://").trimEnd('/')}"

    /**
     * Probes local `/health` strictly through the certificate-pinned TLS client.
     * Any cert mismatch throws SSLHandshakeException/CertificateException and returns false.
     */
    private fun probePinnedLocalHealth(baseUrl: String, pinnedClient: OkHttpClient): Boolean = try {
        val req = Request.Builder().url("$baseUrl/health").get().build()
        pinnedClient.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) return false
            val body = resp.body?.string().orEmpty()
            runCatching { JSONObject(body).optString("status") == "ok" }.getOrDefault(false)
        }
    } catch (e: Exception) {
        Log.i(TAG, "local_probe_err=${e.javaClass.simpleName}:${e.message}")
        false
    }

    /**
     * Probes relay `/health` and ONLY returns true when the Worker confirms `agent_online == true`
     * (HTTP 200). An HTTP 503 or missing `agent_online` flag does NOT count as connected.
     */
    private fun probeRelayAgentOnline(baseUrl: String, client: OkHttpClient): Boolean = try {
        val req = Request.Builder().url("$baseUrl/health").get().build()
        client.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) {
                Log.i(TAG, "relay_probe_http=${resp.code}")
                return false
            }
            val body = resp.body?.string().orEmpty()
            val json = JSONObject(body)
            json.optBoolean("agent_online", false)
        }
    } catch (e: Exception) {
        Log.i(TAG, "relay_probe_err=${e.javaClass.simpleName}:${e.message}")
        false
    }
}
