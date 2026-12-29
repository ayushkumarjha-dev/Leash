package com.laptopcontrol.app.network

import okhttp3.ConnectionSpec
import okhttp3.OkHttpClient
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.util.concurrent.TimeUnit
import javax.net.ssl.SSLContext
import javax.net.ssl.TrustManager
import javax.net.ssl.X509TrustManager

/**
 * Builds an OkHttpClient that strictly pins the laptop's self-signed TLS certificate
 * by its full 32-byte SHA-256 fingerprint using constant-time comparison, validity checks,
 * and RESTRICTED_TLS (TLS 1.3 / 1.2 strong AEAD suites only).
 */
object PinnedTlsClient {
    private const val SHA256_BYTES = 32

    fun build(expectedFingerprintSha256: String): OkHttpClient {
        val expectedBytes = parseFingerprintBytes(expectedFingerprintSha256)

        val trustManager = object : X509TrustManager {
            override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) {
                throw CertificateException("Client certificate authentication not supported")
            }

            override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {
                verifyLeafCertificate(chain, expectedBytes)
            }

            override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
        }

        val sslContext = SSLContext.getInstance("TLS").apply {
            init(null, arrayOf<TrustManager>(trustManager), SecureRandom())
        }

        return OkHttpClient.Builder()
            .sslSocketFactory(sslContext.socketFactory, trustManager)
            .connectionSpecs(listOf(ConnectionSpec.RESTRICTED_TLS))
            .hostnameVerifier { _, session ->
                // Self-signed LAN certs are identified by their pinned 32-byte SHA-256 leaf fingerprint
                // (not DNS hostname). Re-verify the peer certificate from the TLS session as defense-in-depth.
                runCatching {
                    val leaf = session.peerCertificates.firstOrNull() as? X509Certificate ?: return@runCatching false
                    leaf.checkValidity()
                    MessageDigest.isEqual(computeFingerprintBytes(leaf), expectedBytes)
                }.getOrDefault(false)
            }
            .followRedirects(false)
            .followSslRedirects(false)
            .connectTimeout(3, TimeUnit.SECONDS)
            .readTimeout(10, TimeUnit.SECONDS)
            .writeTimeout(10, TimeUnit.SECONDS)
            .pingInterval(20, TimeUnit.SECONDS)
            .build()
    }

    internal fun verifyLeafCertificate(
        chain: Array<out X509Certificate>?,
        expectedFingerprintBytes: ByteArray,
    ) {
        if (expectedFingerprintBytes.size != SHA256_BYTES) {
            throw CertificateException("Pinned TLS fingerprint must be 32 bytes (SHA-256)")
        }
        val leaf = chain?.firstOrNull()
            ?: throw CertificateException("Server presented no TLS certificate")
        leaf.checkValidity()
        val actualBytes = computeFingerprintBytes(leaf)
        if (!MessageDigest.isEqual(actualBytes, expectedFingerprintBytes)) {
            throw CertificateException("TLS certificate fingerprint mismatch")
        }
    }

    fun computeFingerprintBytes(cert: X509Certificate): ByteArray =
        MessageDigest.getInstance("SHA-256").digest(cert.encoded)

    fun computeFingerprint(cert: X509Certificate): String =
        computeFingerprintBytes(cert).joinToString(":") { "%02X".format(it) }

    internal fun parseFingerprintBytes(fp: String): ByteArray {
        val normalized = QrPayloadParser.normalizeAndValidateFingerprint(fp)
            ?: throw IllegalArgumentException("Expected a full 32-byte SHA-256 TLS certificate fingerprint")
        val hex = normalized.replace(":", "")
        require(hex.length == SHA256_BYTES * 2) { "SHA-256 fingerprint must be 64 hex characters" }
        return ByteArray(SHA256_BYTES) { idx ->
            hex.substring(idx * 2, idx * 2 + 2).toInt(16).toByte()
        }
    }
}
