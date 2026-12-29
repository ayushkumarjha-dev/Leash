package com.laptopcontrol.app.security

import java.math.BigInteger
import java.security.AlgorithmParameters
import java.security.GeneralSecurityException
import java.security.KeyFactory
import java.security.KeyPairGenerator
import java.security.PublicKey
import java.security.SecureRandom
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec
import java.security.spec.ECParameterSpec
import java.security.spec.X509EncodedKeySpec
import java.util.Base64
import java.util.Locale
import javax.crypto.Cipher
import javax.crypto.KeyAgreement
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * Application-layer E2EE v1 matching Leash agent-service:
 * - Ephemeral ECDH P-256 (secp256r1) against the laptop's pinned SPKI public key (`ek`)
 * - HKDF-SHA256:
 *   - prk = HMAC-SHA256(key="leash-e2ee-v1", msg=Z)
 *   - reqKey = HMAC-SHA256(prk, "req\x01")
 *   - respKey = HMAC-SHA256(prk, "resp\x01")
 * - AES-256-GCM with 12-byte random IV and 128-bit tag:
 *   - request AAD:   "req\n{METHOD}\n{PATH}"
 *   - response AAD:  "resp\n{METHOD}\n{PATH}\n{STATUS_CODE}"
 *   - telemetry AAD: "telemetry\nv1"
 *
 * Uses strictly JDK crypto + `java.util.Base64` + pure Kotlin JSON parsing so it runs
 * identically on Android API 26+ and pure JVM unit tests.
 */
object E2eeCrypto {
    const val VERSION = "v1"
    const val HEADER_E2EE = "X-Leash-E2EE"
    const val HEADER_E2EE_EPH = "X-Leash-E2EE-Eph"
    const val HEADER_RELAY_ROOM = "X-Relay-Room"

    private const val IV_LENGTH = 12
    private const val TAG_BITS = 128
    private const val SHARED_SECRET_LEN = 32
    private const val KEY_LEN = 32

    private val HKDF_SALT = "leash-e2ee-v1".toByteArray(Charsets.UTF_8)
    private val REQ_INFO = byteArrayOf('r'.code.toByte(), 'e'.code.toByte(), 'q'.code.toByte(), 1)
    private val RESP_INFO = byteArrayOf('r'.code.toByte(), 'e'.code.toByte(), 's'.code.toByte(), 'p'.code.toByte(), 1)
    private val TELEMETRY_AAD = "telemetry\nv1".toByteArray(Charsets.UTF_8)
    private val B64_URL_NOPAD_REGEX = Regex("^[A-Za-z0-9_-]+$")
    private val JSON_STRING_FIELD_REGEX = Regex(""""([A-Za-z0-9_]+)"\s*:\s*"([^"\\]*)"""")
    private val secureRandom = SecureRandom()

    private val p256Spec: ECParameterSpec by lazy {
        val params = AlgorithmParameters.getInstance("EC")
        params.init(ECGenParameterSpec("secp256r1"))
        params.getParameterSpec(ECParameterSpec::class.java)
    }

    class RequestSession internal constructor(
        val ephPublicKeySpkiB64Url: String,
        private val reqKey: ByteArray,
        private val respKey: ByteArray,
    ) : AutoCloseable {
        @Volatile
        private var closed = false

        fun encryptRequestBody(method: String, path: String, plaintext: ByteArray): ByteArray {
            check(!closed) { "E2EE session already closed" }
            val aad = requestAad(method, path)
            val (iv, ct) = aesGcmEncrypt(reqKey, plaintext, aad)
            val ivB64 = encodeB64UrlNoPad(iv)
            val ctB64 = encodeB64UrlNoPad(ct)
            return """{"iv":"$ivB64","ct":"$ctB64"}""".toByteArray(Charsets.UTF_8)
        }

        fun decryptResponseBody(method: String, path: String, statusCode: Int, envelopeJson: String): ByteArray {
            check(!closed) { "E2EE session already closed" }
            val fields = parseFlatJsonStringMap(envelopeJson)
                ?: throw GeneralSecurityException("Invalid E2EE response envelope")
            val ivB64 = fields["iv"] ?: throw GeneralSecurityException("Missing E2EE iv")
            val ctB64 = fields["ct"] ?: throw GeneralSecurityException("Missing E2EE ct")
            val iv = decodeB64UrlNoPad(ivB64)
            val ct = decodeB64UrlNoPad(ctB64)
            val aad = responseAad(method, path, statusCode)
            return aesGcmDecrypt(respKey, iv, ct, aad)
        }

        override fun close() {
            if (!closed) {
                closed = true
                reqKey.fill(0)
                respKey.fill(0)
            }
        }
    }

    fun startSession(laptopSpkiB64Url: String): RequestSession {
        val peerPublicKey = decodeP256PublicKey(laptopSpkiB64Url)
        val kpg = KeyPairGenerator.getInstance("EC")
        kpg.initialize(ECGenParameterSpec("secp256r1"), secureRandom)
        val ephPair = kpg.generateKeyPair()

        val rawSecret = KeyAgreement.getInstance("ECDH").run {
            init(ephPair.private)
            doPhase(peerPublicKey, true)
            generateSecret()
        }
        val z = normalize32ByteSecret(rawSecret)
        val prk = hmacSha256(HKDF_SALT, z)
        return try {
            val reqKey = hmacSha256(prk, REQ_INFO)
            val respKey = hmacSha256(prk, RESP_INFO)
            val ephSpkiB64 = encodeB64UrlNoPad(ephPair.public.encoded)
            RequestSession(ephSpkiB64, reqKey, respKey)
        } finally {
            rawSecret.fill(0)
            z.fill(0)
            prk.fill(0)
        }
    }

    /**
     * Derives `(reqKey, respKey)` deterministically from a raw 32-byte ECDH shared secret.
     * Exposed internally for KAT/vector unit tests.
     */
    internal fun deriveKeysFromSecret(sharedSecret: ByteArray): Pair<ByteArray, ByteArray> {
        val z = normalize32ByteSecret(sharedSecret)
        val prk = hmacSha256(HKDF_SALT, z)
        return try {
            hmacSha256(prk, REQ_INFO) to hmacSha256(prk, RESP_INFO)
        } finally {
            z.fill(0)
            prk.fill(0)
        }
    }

    fun encryptTelemetryEnvelope(telemetryKey: ByteArray, plaintext: ByteArray): String {
        require(telemetryKey.size == KEY_LEN) { "Telemetry key must be 32 bytes" }
        val (iv, ct) = aesGcmEncrypt(telemetryKey, plaintext, TELEMETRY_AAD)
        return """{"e2ee":"$VERSION","iv":"${encodeB64UrlNoPad(iv)}","ct":"${encodeB64UrlNoPad(ct)}"}"""
    }

    fun isE2eeTelemetryEnvelope(text: String): Boolean {
        val fields = parseFlatJsonStringMap(text) ?: return false
        return fields["e2ee"] == VERSION && fields.containsKey("iv") && fields.containsKey("ct")
    }

    fun decryptTelemetryEnvelope(telemetryKeyB64Url: String, envelopeJson: String): ByteArray {
        val key = decodeB64UrlNoPad(telemetryKeyB64Url)
        return try {
            if (key.size != KEY_LEN) throw GeneralSecurityException("Telemetry key must be 32 bytes")
            decryptTelemetryEnvelope(key, envelopeJson)
        } finally {
            key.fill(0)
        }
    }

    fun decryptTelemetryEnvelope(telemetryKey: ByteArray, envelopeJson: String): ByteArray {
        if (telemetryKey.size != KEY_LEN) throw GeneralSecurityException("Telemetry key must be 32 bytes")
        val fields = parseFlatJsonStringMap(envelopeJson)
            ?: throw GeneralSecurityException("Invalid telemetry E2EE envelope")
        if (fields["e2ee"] != VERSION) throw GeneralSecurityException("Unsupported telemetry E2EE version")
        val iv = decodeB64UrlNoPad(fields["iv"] ?: throw GeneralSecurityException("Missing telemetry iv"))
        val ct = decodeB64UrlNoPad(fields["ct"] ?: throw GeneralSecurityException("Missing telemetry ct"))
        return aesGcmDecrypt(telemetryKey, iv, ct, TELEMETRY_AAD)
    }

    fun isValidP256SpkiBase64Url(b64Url: String): Boolean =
        runCatching {
            decodeP256PublicKey(b64Url)
            true
        }.getOrDefault(false)

    fun isValidTelemetryKeyBase64Url(b64Url: String): Boolean =
        runCatching { decodeB64UrlNoPad(b64Url).size == KEY_LEN }.getOrDefault(false)

    fun decodeP256PublicKey(b64Url: String): PublicKey {
        val der = decodeB64UrlNoPad(b64Url)
        if (der.size !in 60..140) {
            throw GeneralSecurityException("Unexpected EC SPKI key length")
        }
        val key = KeyFactory.getInstance("EC").generatePublic(X509EncodedKeySpec(der))
        val ecKey = key as? ECPublicKey ?: throw GeneralSecurityException("Key is not an EC public key")
        val params = ecKey.params
        val expected = p256Spec
        val matchesP256 =
            params.order == expected.order &&
                params.curve == expected.curve &&
                params.generator == expected.generator &&
                params.cofactor == expected.cofactor
        if (!matchesP256) {
            throw GeneralSecurityException("EC public key is not on secp256r1 (P-256)")
        }
        // Reject point at infinity
        val w = ecKey.w
        if (w.affineX == BigInteger.ZERO && w.affineY == BigInteger.ZERO) {
            throw GeneralSecurityException("Invalid EC point")
        }
        return key
    }

    fun encodeB64UrlNoPad(bytes: ByteArray): String =
        Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)

    fun decodeB64UrlNoPad(input: String): ByteArray {
        if (input.isEmpty() || !B64_URL_NOPAD_REGEX.matches(input)) {
            throw GeneralSecurityException("Invalid base64url string")
        }
        return try {
            Base64.getUrlDecoder().decode(input)
        } catch (e: IllegalArgumentException) {
            throw GeneralSecurityException("Invalid base64url encoding", e)
        }
    }

    fun parseFlatJsonStringMap(json: String): Map<String, String>? {
        val trimmed = json.trim()
        if (!trimmed.startsWith("{") || !trimmed.endsWith("}")) return null
        val inner = trimmed.substring(1, trimmed.length - 1).trim()
        if (inner.isEmpty()) return emptyMap()
        val result = LinkedHashMap<String, String>()
        var cursor = 0
        val matches = JSON_STRING_FIELD_REGEX.findAll(inner)
        for (m in matches) {
            val between = inner.substring(cursor, m.range.first).trim()
            if (cursor == 0) {
                if (between.isNotEmpty()) return null
            } else {
                if (between != ",") return null
            }
            val key = m.groupValues[1]
            if (result.containsKey(key)) return null // reject duplicate keys
            result[key] = m.groupValues[2]
            cursor = m.range.last + 1
        }
        if (cursor == 0 || inner.substring(cursor).trim().isNotEmpty()) return null
        return result
    }

    private fun requestAad(method: String, path: String): ByteArray =
        "req\n${method.uppercase(Locale.US)}\n$path".toByteArray(Charsets.UTF_8)

    private fun responseAad(method: String, path: String, statusCode: Int): ByteArray =
        "resp\n${method.uppercase(Locale.US)}\n$path\n$statusCode".toByteArray(Charsets.UTF_8)

    private fun normalize32ByteSecret(raw: ByteArray): ByteArray {
        if (raw.size == SHARED_SECRET_LEN) return raw.copyOf()
        if (raw.size > SHARED_SECRET_LEN) {
            throw GeneralSecurityException("Unexpected ECDH secret length: ${raw.size}")
        }
        val padded = ByteArray(SHARED_SECRET_LEN)
        System.arraycopy(raw, 0, padded, SHARED_SECRET_LEN - raw.size, raw.size)
        return padded
    }

    private fun hmacSha256(key: ByteArray, msg: ByteArray): ByteArray {
        val mac = Mac.getInstance("HmacSHA256")
        mac.init(SecretKeySpec(key, "HmacSHA256"))
        return mac.doFinal(msg)
    }

    internal fun aesGcmEncrypt(key: ByteArray, plaintext: ByteArray, aad: ByteArray): Pair<ByteArray, ByteArray> {
        val iv = ByteArray(IV_LENGTH).also { secureRandom.nextBytes(it) }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(TAG_BITS, iv))
        cipher.updateAAD(aad)
        val ct = cipher.doFinal(plaintext)
        return iv to ct
    }

    internal fun aesGcmDecrypt(key: ByteArray, iv: ByteArray, ct: ByteArray, aad: ByteArray): ByteArray {
        if (iv.size != IV_LENGTH) throw GeneralSecurityException("Invalid AES-GCM IV length")
        if (ct.size < 16) throw GeneralSecurityException("Ciphertext shorter than GCM tag")
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(TAG_BITS, iv))
        cipher.updateAAD(aad)
        return cipher.doFinal(ct)
    }
}
