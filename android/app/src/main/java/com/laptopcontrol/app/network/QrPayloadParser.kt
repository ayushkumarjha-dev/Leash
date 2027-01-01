package com.laptopcontrol.app.network

import com.laptopcontrol.app.security.E2eeCrypto
import java.io.ByteArrayOutputStream
import java.net.InetAddress
import java.net.URI
import java.nio.ByteBuffer
import java.nio.charset.CodingErrorAction
import java.util.Locale

data class PairingPayload(
    val host: String,
    val token: String,
    val fingerprintSha256: String,
    val port: Int? = null,
    val relayUrl: String? = null,
    val roomId: String? = null,
    val e2eePublicKeyB64: String? = null,
)

/**
 * Strictly parses and validates the one-time QR payload emitted by Leash agent-service / agent-helper:
 * `laptopcontrol://pair?host=<HOST>&port=<PORT>&fp=<SHA256_FP>&token=<HEX_TOKEN>[&name=<NAME>][&relay=<HTTPS_URL>][&room=<ID>][&ek=<B64URL_SPKI_P256>]`
 * (also accepts legacy `lc://pair?` prefix).
 *
 * Hardening guarantees (`SEC-15`):
 * - Caps length at 1024 characters
 * - Rejects whitespace, control chars, userinfo, extra path, fragments, and duplicate keys
 * - Uses strict UTF-8 percent decoding (never crashes on `%ZZ`, never converts `+` to space)
 * - Enforces full 32-byte SHA-256 hex `fp`, hex `token` (>=16 hex chars), bounded `host` & valid port
 * - Enforces `https://`-only `relay` with no userinfo, path (or `/`), query, fragment, loopback,
 *   RFC1918 private, or link-local IP addresses
 */
object QrPayloadParser {
    const val MAX_QR_LENGTH = 1024

    private val SCHEME_PREFIXES = listOf("laptopcontrol://pair?", "lc://pair?")
    private val TOKEN_REGEX = Regex("^[0-9A-Fa-f]{16,128}$")
    private val ROOM_REGEX = Regex("^[A-Za-z0-9_-]{8,64}$")
    private val FP_RAW_HEX_REGEX = Regex("^[0-9A-Fa-f]{64}$")
    private val FP_COLON_REGEX = Regex("^[0-9A-Fa-f]{2}(:[0-9A-Fa-f]{2}){31}$")
    private val FP_DASH_REGEX = Regex("^[0-9A-Fa-f]{2}(-[0-9A-Fa-f]{2}){31}$")
    private val HOST_CHARS_REGEX = Regex("^[A-Za-z0-9._\\-\\[\\]:]{1,128}$")
    private val IPV4_REGEX = Regex("^(\\d{1,3})\\.(\\d{1,3})\\.(\\d{1,3})\\.(\\d{1,3})$")
    private val IPV6_CHARS_REGEX = Regex("^[0-9A-Fa-f:.]+$")
    private val ALL_DIGITS_REGEX = Regex("^\\d+$")
    private val HEX_LABEL_REGEX = Regex("^0[xX][0-9A-Fa-f]+$")
    private val OCTAL_NUMERIC_LABEL_REGEX = Regex("^0\\d+$")

    fun parse(raw: String): PairingPayload? = runCatching {
        parseStrict(raw)
    }.getOrNull()

    private fun parseStrict(raw: String): PairingPayload? {
        if (raw.isEmpty() || raw.length > MAX_QR_LENGTH) return null
        if (raw.any { it.isWhitespace() || it.isISOControl() || it == '#' }) return null
        val matchedPrefix = SCHEME_PREFIXES.firstOrNull { raw.startsWith(it, ignoreCase = true) }
            ?: return null

        val query = raw.substring(matchedPrefix.length)
        if (query.isEmpty()) return null

        val params = parseQueryStrict(query) ?: return null
        val host = params["host"]?.takeIf { isValidHost(it) } ?: return null
        val token = params["token"]?.takeIf { TOKEN_REGEX.matches(it) } ?: return null
        val fp = params["fp"]?.let(::normalizeAndValidateFingerprint) ?: return null

        val port = if (params.containsKey("port")) {
            val rawPort = params["port"] ?: return null
            val parsedPort = rawPort.toIntOrNull() ?: return null
            if (!validatePort(parsedPort)) return null
            parsedPort
        } else {
            null
        }

        val relay = if (params.containsKey("relay")) {
            val rawRelay = params["relay"] ?: return null
            if (rawRelay.isEmpty()) return null
            validateRelayUrl(rawRelay) ?: return null
        } else {
            null
        }

        val roomId = if (params.containsKey("room")) {
            val r = params["room"] ?: return null
            if (!ROOM_REGEX.matches(r)) return null
            r
        } else {
            null
        }

        val ek = if (params.containsKey("ek")) {
            val k = params["ek"] ?: return null
            if (!E2eeCrypto.isValidP256SpkiBase64Url(k)) return null
            k
        } else {
            null
        }

        return PairingPayload(
            host = host,
            token = token.uppercase(Locale.US),
            fingerprintSha256 = fp,
            port = port,
            relayUrl = relay,
            roomId = roomId,
            e2eePublicKeyB64 = ek,
        )
    }

    private fun parseQueryStrict(rawQuery: String): Map<String, String>? {
        val result = LinkedHashMap<String, String>()
        val seenLower = HashSet<String>()
        for (segment in rawQuery.split('&')) {
            if (segment.isEmpty()) return null
            val idx = segment.indexOf('=')
            if (idx <= 0) return null
            val key = percentDecodeStrict(segment.substring(0, idx)) ?: return null
            val value = percentDecodeStrict(segment.substring(idx + 1)) ?: return null
            if (key.isEmpty() || key.any { it.isWhitespace() || it.isISOControl() }) return null
            if (value.any { it.isISOControl() }) return null
            val lower = key.lowercase(Locale.US)
            if (!seenLower.add(lower)) return null // reject duplicate keys
            result[lower] = value
        }
        return result
    }

    /**
     * Strict RFC 3986 percent-decoding:
     * - Never converts `+` to space
     * - Rejects malformed `%ZZ`, truncated `%A`, or invalid UTF-8 sequences
     */
    internal fun percentDecodeStrict(input: String): String? {
        val out = ByteArrayOutputStream(input.length)
        var i = 0
        while (i < input.length) {
            val ch = input[i]
            if (ch == '%') {
                if (i + 2 >= input.length) return null
                val hi = hexDigit(input[i + 1]) ?: return null
                val lo = hexDigit(input[i + 2]) ?: return null
                out.write((hi shl 4) or lo)
                i += 3
            } else {
                if (ch.code > 0x7F) {
                    out.write(ch.toString().toByteArray(Charsets.UTF_8))
                } else {
                    out.write(ch.code)
                }
                i++
            }
        }
        return try {
            val decoder = Charsets.UTF_8.newDecoder()
                .onMalformedInput(CodingErrorAction.REPORT)
                .onUnmappableCharacter(CodingErrorAction.REPORT)
            decoder.decode(ByteBuffer.wrap(out.toByteArray())).toString()
        } catch (_: Exception) {
            null
        }
    }

    private fun hexDigit(ch: Char): Int? = when (ch) {
        in '0'..'9' -> ch - '0'
        in 'a'..'f' -> ch - 'a' + 10
        in 'A'..'F' -> ch - 'A' + 10
        else -> null
    }

    fun normalizeAndValidateFingerprint(raw: String): String? {
        val trimmed = raw.trim()
        val hexOnly = when {
            FP_RAW_HEX_REGEX.matches(trimmed) -> trimmed
            FP_COLON_REGEX.matches(trimmed) -> trimmed.replace(":", "")
            FP_DASH_REGEX.matches(trimmed) -> trimmed.replace("-", "")
            else -> return null
        }
        val upper = hexOnly.uppercase(Locale.US)
        return upper.chunked(2).joinToString(":")
    }

    fun validatePort(port: Int): Boolean = port in 1..65535

    private fun isValidHost(host: String): Boolean {
        if (host.isEmpty() || host.length > 128) return false
        if (!HOST_CHARS_REGEX.matches(host)) return false
        if (host.contains("..")) return false

        return if (host.startsWith("[")) {
            val close = host.indexOf(']')
            if (close <= 1) return false
            val ip = host.substring(1, close)
            if (!IPV6_CHARS_REGEX.matches(ip)) return false
            val rest = host.substring(close + 1)
            if (rest.isEmpty()) return true
            if (!rest.startsWith(":")) return false
            val port = rest.substring(1).toIntOrNull() ?: return false
            validatePort(port)
        } else {
            val colonCount = host.count { it == ':' }
            if (colonCount > 1) return false
            if (colonCount == 1) {
                val sep = host.indexOf(':')
                val name = host.substring(0, sep)
                val port = host.substring(sep + 1).toIntOrNull() ?: return false
                name.isNotEmpty() && !name.contains('[') && !name.contains(']') && validatePort(port)
            } else {
                !host.contains('[') && !host.contains(']')
            }
        }
    }

    /**
     * Validates a public `https://` relay origin URL with no userinfo, path (or `/`),
     * query, fragment, loopback, private (RFC1918), or link-local IP addresses.
     */
    fun validateRelayUrl(raw: String): String? = runCatching {
        if (raw.isEmpty() || raw.length > 512) return null
        if (raw.any { it.isWhitespace() || it.isISOControl() }) return null
        if (!raw.startsWith("https://", ignoreCase = true)) return null

        val uri = URI(raw)
        if (!uri.scheme.equals("https", ignoreCase = true)) return null
        if (uri.rawAuthority.isNullOrBlank()) return null
        if (uri.rawUserInfo != null || uri.rawAuthority.contains('@')) return null
        if (uri.rawQuery != null || uri.rawFragment != null) return null
        if (!uri.rawPath.isNullOrEmpty() && uri.rawPath != "/") return null

        val host = uri.host?.takeIf { it.isNotBlank() } ?: return null
        val port = uri.port
        if (port != -1 && !validatePort(port)) return null
        if (isDisallowedRelayHost(host)) return null

        val normalizedHost = host.lowercase(Locale.US)
        val portSuffix = if (port != -1 && port != 443) ":$port" else ""
        "https://$normalizedHost$portSuffix"
    }.getOrNull()

    internal fun isDisallowedRelayHost(rawHost: String): Boolean {
        val host = rawHost.trim().removePrefix("[").removeSuffix("]").lowercase(Locale.US).trimEnd('.')
        if (host.isEmpty()) return true
        if (host == "localhost" || host.endsWith(".localhost") || host.endsWith(".local")) return true

        // Reject ambiguous decimal/hex/octal numeric IPv4 encodings.
        if (ALL_DIGITS_REGEX.matches(host)) return true
        val labels = host.split('.')
        if (labels.all { ALL_DIGITS_REGEX.matches(it) || HEX_LABEL_REGEX.matches(it) }) {
            val match = IPV4_REGEX.matchEntire(host) ?: return true
            val octets = match.groupValues.drop(1).map { part ->
                if (part.length > 1 && OCTAL_NUMERIC_LABEL_REGEX.matches(part)) return true
                part.toIntOrNull() ?: return true
            }
            if (octets.any { it !in 0..255 }) return true
            return isDisallowedIpv4(octets[0], octets[1])
        }

        if (host.contains(':')) {
            if (!IPV6_CHARS_REGEX.matches(host)) return true
            val addr = runCatching { InetAddress.getByName(host) }.getOrNull() ?: return true
            val bytes = addr.address
            if (bytes.size == 4) {
                return isDisallowedIpv4(bytes[0].toInt() and 0xFF, bytes[1].toInt() and 0xFF)
            }
            if (bytes.size == 16) {
                if (addr.isLoopbackAddress || addr.isAnyLocalAddress || addr.isLinkLocalAddress ||
                    addr.isSiteLocalAddress || addr.isMulticastAddress
                ) {
                    return true
                }
                val b0 = bytes[0].toInt() and 0xFF
                // Unique Local Address (fc00::/7)
                if ((b0 and 0xFE) == 0xFC) return true
                // IPv4-mapped (::ffff:a.b.c.d)
                val isV4Mapped = (0..9).all { bytes[it].toInt() == 0 } &&
                    (bytes[10].toInt() and 0xFF) == 0xFF &&
                    (bytes[11].toInt() and 0xFF) == 0xFF
                if (isV4Mapped) {
                    return isDisallowedIpv4(bytes[12].toInt() and 0xFF, bytes[13].toInt() and 0xFF)
                }
            }
        }

        return false
    }

    private fun isDisallowedIpv4(a: Int, b: Int): Boolean = when {
        a == 0 -> true // 0.0.0.0/8
        a == 10 -> true // RFC1918
        a == 127 -> true // loopback
        a == 169 && b == 254 -> true // link-local
        a == 172 && b in 16..31 -> true // RFC1918
        a == 192 && b == 168 -> true // RFC1918
        a >= 224 -> true // multicast & reserved
        else -> false
    }
}
