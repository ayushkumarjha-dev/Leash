package com.laptopcontrol.app.security

import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyPermanentlyInvalidatedException
import android.security.keystore.KeyProperties
import android.security.keystore.StrongBoxUnavailableException
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.MessageDigest
import java.security.PrivateKey
import java.security.ProviderException
import java.security.Signature
import java.security.spec.ECGenParameterSpec
import java.util.Base64
import java.util.Locale

/**
 * Hardware-backed ECDSA P-256 signing key stored in Android Keystore.
 *
 * - Uses `PURPOSE_SIGN` only (minimal key usage).
 * - Prefers StrongBox on API 28+ with graceful fallback to TEE.
 * - Requires user authentication (biometric or device screen lock) with a 30-second window.
 * - Validates canonical inputs before signing to prevent newline/header injection.
 */
object DeviceKeyManager {
    private const val ANDROID_KEYSTORE = "AndroidKeyStore"
    private const val KEY_ALIAS = "laptopcontrol_signing_key"
    private const val AUTH_VALIDITY_SECONDS = 30
    private val VALID_METHOD_REGEX = Regex("^[A-Z]{3,10}$")

    private fun keyStore(): KeyStore = KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }

    fun ensureKeyExists(): Boolean {
        val ks = keyStore()
        if (ks.containsAlias(KEY_ALIAS)) return false

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            try {
                generateKeyPair(useStrongBox = true)
                return true
            } catch (_: StrongBoxUnavailableException) {
                AppLog.i("DeviceKeyManager", "StrongBox unavailable; falling back to TEE")
            } catch (_: ProviderException) {
                AppLog.i("DeviceKeyManager", "StrongBox provider error; falling back to TEE")
            }
        }
        generateKeyPair(useStrongBox = false)
        return true
    }

    private fun generateKeyPair(useStrongBox: Boolean) {
        val kpg = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, ANDROID_KEYSTORE)
        val builder = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_SIGN,
        )
            .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
            .setDigests(KeyProperties.DIGEST_SHA256)
            .setUserAuthenticationRequired(true)
            .setInvalidatedByBiometricEnrollment(true)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P && useStrongBox) {
            builder.setIsStrongBoxBacked(true)
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            builder.setUserAuthenticationParameters(
                AUTH_VALIDITY_SECONDS,
                KeyProperties.AUTH_BIOMETRIC_STRONG or KeyProperties.AUTH_DEVICE_CREDENTIAL,
            )
        } else {
            @Suppress("DEPRECATION")
            builder.setUserAuthenticationValidityDurationSeconds(AUTH_VALIDITY_SECONDS)
        }

        kpg.initialize(builder.build())
        kpg.generateKeyPair()
    }

    /** Returns the base64-encoded SubjectPublicKeyInfo (SPKI DER) expected by agent-service. */
    fun publicKeySpkiBase64(): String {
        val cert = keyStore().getCertificate(KEY_ALIAS)
            ?: error("Signing key not found in Android Keystore")
        return Base64.getEncoder().encodeToString(cert.publicKey.encoded)
    }

    /**
     * Produces a base64 DER-encoded `SHA256withECDSA` signature over the canonical payload:
     * `"{METHOD}\n{PATH}\n{TIMESTAMP}\n{NONCE}\n{BODY_SHA256_HEX}"`
     */
    fun signRequest(
        method: String,
        path: String,
        timestampSeconds: Long,
        nonce: String,
        body: ByteArray,
    ): String {
        val canonical = buildCanonicalPayload(method, path, timestampSeconds, nonce, body)
        val privateKey = keyStore().getKey(KEY_ALIAS, null) as? PrivateKey
            ?: error("Signing private key unavailable")
        val signature = Signature.getInstance("SHA256withECDSA").apply {
            initSign(privateKey)
            update(canonical)
        }.sign()

        return Base64.getEncoder().encodeToString(signature)
    }

    internal fun buildCanonicalPayload(
        method: String,
        path: String,
        timestampSeconds: Long,
        nonce: String,
        body: ByteArray,
    ): ByteArray {
        val upperMethod = method.uppercase(Locale.US)
        require(VALID_METHOD_REGEX.matches(upperMethod)) { "Invalid HTTP method" }
        require(path.startsWith("/") && !hasControlOrWhitespace(path) && !path.contains("..")) {
            "Invalid request path"
        }
        require(nonce.isNotEmpty() && nonce.length <= 128 && !hasControlOrWhitespace(nonce)) {
            "Invalid nonce"
        }
        require(timestampSeconds > 0L) { "Invalid timestamp" }

        val bodyHashHex = MessageDigest.getInstance("SHA-256")
            .digest(body)
            .joinToString("") { "%02x".format(it) }
        return "$upperMethod\n$path\n$timestampSeconds\n$nonce\n$bodyHashHex".toByteArray(Charsets.UTF_8)
    }

    fun isKeyInvalidated(err: Throwable?): Boolean {
        var cur: Throwable? = err
        while (cur != null) {
            if (cur is KeyPermanentlyInvalidatedException) return true
            cur = cur.cause
        }
        return false
    }

    fun deleteKey() {
        runCatching {
            val ks = keyStore()
            if (ks.containsAlias(KEY_ALIAS)) {
                ks.deleteEntry(KEY_ALIAS)
            }
        }
    }

    private fun hasControlOrWhitespace(value: String): Boolean =
        value.any { ch -> ch <= ' ' || ch == '\u007f' }
}
