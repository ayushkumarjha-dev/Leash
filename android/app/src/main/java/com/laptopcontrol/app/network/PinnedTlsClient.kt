package com.laptopcontrol.app.network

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
 * by its SHA-256 fingerprint (colon-separated uppercase hex, from the pairing QR code).
 */
object PinnedTlsClient {
    fun build(expectedFingerprintSha256: String): OkHttpClient {
        val normalizedExpected = normalizeFingerprint(expectedFingerprintSha256)

        val trustManager = object : X509TrustManager {
            override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) = Unit

            override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {
                val leaf = chain?.firstOrNull()
                    ?: throw CertificateException("Server presented no TLS certificate")
                val actual = computeFingerprint(leaf)
                if (!actual.equals(normalizedExpected, ignoreCase = true)) {
                    throw CertificateException("TLS certificate fingerprint mismatch")
                }
            }

            override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
        }

        val sslContext = SSLContext.getInstance("TLS").apply {
            init(null, arrayOf<TrustManager>(trustManager), SecureRandom())
        }

        return OkHttpClient.Builder()
            .sslSocketFactory(sslContext.socketFactory, trustManager)
            .hostnameVerifier { _, _ ->
                // Identity is bound cryptographically to the pinned self-signed leaf certificate.
                true
            }
            .followRedirects(false)
            .followSslRedirects(false)
            .connectTimeout(3, TimeUnit.SECONDS)
            .readTimeout(10, TimeUnit.SECONDS)
            .writeTimeout(10, TimeUnit.SECONDS)
            .pingInterval(20, TimeUnit.SECONDS)
            .build()
    }

    fun computeFingerprint(cert: X509Certificate): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(cert.encoded)
        return digest.joinToString(":") { "%02X".format(it) }
    }

    private fun normalizeFingerprint(fp: String): String =
        fp.trim().replace("-", ":").uppercase()
}
