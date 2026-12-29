package com.laptopcontrol.app.security

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Encrypts sensitive DataStore string entries using a non-exportable AES-256-GCM master key
 * stored in `AndroidKeyStore`. Uses no external dependencies (no Tink required).
 *
 * Ciphertext format: `"enc:v1:<b64url_iv>:<b64url_ct>"`
 * AAD binds each ciphertext to its logical preference key name to prevent field-swapping.
 */
object PrefsCrypto {
    private const val ANDROID_KEYSTORE = "AndroidKeyStore"
    private const val MASTER_KEY_ALIAS = "leash_prefs_master_key_v1"
    private const val PREFIX = "enc:v1:"
    private const val TAG_BITS = 128
    private const val IV_LENGTH = 12

    private fun getOrCreateKey(): SecretKey {
        val ks = KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }
        (ks.getKey(MASTER_KEY_ALIAS, null) as? SecretKey)?.let { return it }

        val kg = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, ANDROID_KEYSTORE)
        val spec = KeyGenParameterSpec.Builder(
            MASTER_KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .setRandomizedEncryptionRequired(true)
            .build()
        kg.init(spec)
        return kg.generateKey()
    }

    fun isEncrypted(value: String): Boolean = value.startsWith(PREFIX)

    fun encrypt(fieldName: String, plaintext: String): String {
        if (plaintext.isEmpty()) return ""
        val key = getOrCreateKey()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key)
        cipher.updateAAD(fieldName.toByteArray(Charsets.UTF_8))
        val ct = cipher.doFinal(plaintext.toByteArray(Charsets.UTF_8))
        val iv = cipher.iv
        return formatEnvelope(iv, ct)
    }

    fun decrypt(fieldName: String, stored: String): String {
        if (stored.isEmpty()) return ""
        if (!isEncrypted(stored)) {
            // Legacy plaintext migration support: return raw value until rewritten.
            return stored
        }
        return runCatching {
            val (iv, ct) = parseEnvelope(stored) ?: return ""
            val key = getOrCreateKey()
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, iv))
            cipher.updateAAD(fieldName.toByteArray(Charsets.UTF_8))
            String(cipher.doFinal(ct), Charsets.UTF_8)
        }.getOrDefault("")
    }

    fun deleteMasterKey() {
        runCatching {
            val ks = KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }
            if (ks.containsAlias(MASTER_KEY_ALIAS)) {
                ks.deleteEntry(MASTER_KEY_ALIAS)
            }
        }
    }

    internal fun formatEnvelope(iv: ByteArray, ct: ByteArray): String =
        "$PREFIX${E2eeCrypto.encodeB64UrlNoPad(iv)}:${E2eeCrypto.encodeB64UrlNoPad(ct)}"

    internal fun parseEnvelope(encoded: String): Pair<ByteArray, ByteArray>? {
        if (!encoded.startsWith(PREFIX)) return null
        val rest = encoded.removePrefix(PREFIX)
        val sep = rest.indexOf(':')
        if (sep <= 0 || rest.indexOf(':', sep + 1) != -1) return null
        val iv = runCatching { E2eeCrypto.decodeB64UrlNoPad(rest.substring(0, sep)) }.getOrNull() ?: return null
        val ct = runCatching { E2eeCrypto.decodeB64UrlNoPad(rest.substring(sep + 1)) }.getOrNull() ?: return null
        if (iv.size != IV_LENGTH || ct.size < 16) return null
        return iv to ct
    }
}
