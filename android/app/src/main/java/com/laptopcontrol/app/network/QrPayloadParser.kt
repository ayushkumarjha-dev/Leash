package com.laptopcontrol.app.network

import java.net.URLDecoder

data class PairingPayload(
    val host: String,
    val token: String,
    val fingerprintSha256: String,
    val relayUrl: String? = null,
)

/**
 * Parses the one-time QR payload emitted by LaptopControl agent-service / agent-helper:
 * `lc://pair?host=<LAPTOP_NAME>&token=<HEX_TOKEN>&fp=<SHA256_FINGERPRINT>[&relay=<WORKER_URL>]`
 */
object QrPayloadParser {
    fun parse(raw: String): PairingPayload? {
        val cleaned = raw.replace(Regex("\\s+"), "")
        if (!cleaned.startsWith("lc://pair?", ignoreCase = true)) return null

        val query = cleaned.substringAfter('?', "")
        if (query.isBlank()) return null

        val params = parseQuery(query)
        val host = params["host"]?.takeIf { it.isNotBlank() } ?: return null
        val token = params["token"]?.takeIf { it.isNotBlank() } ?: return null
        val fp = params["fp"]?.takeIf { it.isNotBlank() } ?: return null
        val relay = params["relay"]?.takeIf { it.isNotBlank() }

        return PairingPayload(
            host = host,
            token = token,
            fingerprintSha256 = fp,
            relayUrl = relay,
        )
    }

    private fun parseQuery(rawQuery: String): Map<String, String> =
        rawQuery.split('&')
            .mapNotNull { pair ->
                val idx = pair.indexOf('=')
                if (idx <= 0) return@mapNotNull null
                val key = URLDecoder.decode(pair.substring(0, idx), Charsets.UTF_8.name())
                val value = URLDecoder.decode(pair.substring(idx + 1), Charsets.UTF_8.name())
                key to value
            }
            .toMap()
}
