package com.laptopcontrol.app.network

import com.laptopcontrol.app.ui.model.ConnectionType
import okhttp3.OkHttpClient
import okhttp3.Request
import java.util.concurrent.TimeUnit

data class ResolvedEndpoint(
    val baseUrl: String,
    val type: ConnectionType,
    val client: OkHttpClient,
)

/**
 * Tries local pinned HTTPS candidates (saved local address + mDNS-discovered address) first,
 * then automatically falls back to the Cloudflare Worker relay URL using standard system TLS.
 */
object ConnectionManager {
    private val publicTlsClient: OkHttpClient by lazy {
        OkHttpClient.Builder()
            .connectTimeout(6, TimeUnit.SECONDS)
            .readTimeout(15, TimeUnit.SECONDS)
            .writeTimeout(15, TimeUnit.SECONDS)
            .pingInterval(20, TimeUnit.SECONDS)
            .build()
    }

    fun resolve(
        localAddress: String,
        remoteUrl: String,
        pinnedClient: OkHttpClient,
        extraLocalCandidates: List<String> = emptyList(),
    ): ResolvedEndpoint? {
        val localCandidates = (listOf(localAddress) + extraLocalCandidates)
            .map { it.trim() }
            .filter { it.isNotBlank() }
            .distinct()

        for (candidate in localCandidates) {
            val url = toHttpsUrl(candidate)
            if (probeHealth(url, pinnedClient)) {
                return ResolvedEndpoint(url, ConnectionType.Local, pinnedClient)
            }
        }

        val remoteTrimmed = remoteUrl.trim()
        if (remoteTrimmed.isNotBlank()) {
            val url = toHttpsUrl(remoteTrimmed)
            if (probeHealth(url, publicTlsClient)) {
                return ResolvedEndpoint(url, ConnectionType.Remote, publicTlsClient)
            }
        }

        return null
    }

    private fun toHttpsUrl(addr: String): String =
        "https://${addr.removePrefix("https://").removePrefix("http://").trimEnd('/')}"

    private fun probeHealth(baseUrl: String, client: OkHttpClient): Boolean = try {
        val req = Request.Builder().url("$baseUrl/health").get().build()
        client.newCall(req).execute().use { it.isSuccessful }
    } catch (_: Exception) {
        false
    }
}
