package com.laptopcontrol.app.network

import org.junit.Assert.assertEquals
import org.junit.Test
import java.math.BigInteger
import java.security.Principal
import java.security.PublicKey
import java.security.cert.CertificateException
import java.security.cert.CertificateExpiredException
import java.security.cert.X509Certificate
import java.util.Date

class PinnedTlsClientTest {
    private class FakeX509Certificate(
        private val derBytes: ByteArray,
        private val expired: Boolean = false,
    ) : X509Certificate() {
        override fun getEncoded(): ByteArray = derBytes
        override fun checkValidity() {
            if (expired) throw CertificateExpiredException("Certificate expired")
        }
        override fun checkValidity(date: Date?) = checkValidity()
        override fun getVersion(): Int = 3
        override fun getSerialNumber(): BigInteger = BigInteger.ONE
        override fun getIssuerDN(): Principal = Principal { "CN=test" }
        override fun getSubjectDN(): Principal = Principal { "CN=test" }
        override fun getNotBefore(): Date = Date(0)
        override fun getNotAfter(): Date = Date(Long.MAX_VALUE)
        override fun getTBSCertificate(): ByteArray = derBytes
        override fun getSignature(): ByteArray = ByteArray(0)
        override fun getSigAlgName(): String = "SHA256withECDSA"
        override fun getSigAlgOID(): String = "1.2.840.10045.4.3.2"
        override fun getSigAlgParams(): ByteArray? = null
        override fun getIssuerUniqueID(): BooleanArray? = null
        override fun getSubjectUniqueID(): BooleanArray? = null
        override fun getKeyUsage(): BooleanArray? = null
        override fun getBasicConstraints(): Int = -1
        override fun getPublicKey(): PublicKey = throw UnsupportedOperationException()
        override fun verify(key: PublicKey?) = Unit
        override fun verify(key: PublicKey?, sigProvider: String?) = Unit
        override fun toString(): String = "FakeX509Certificate"
        override fun hasUnsupportedCriticalExtension(): Boolean = false
        override fun getCriticalExtensionOIDs(): MutableSet<String> = mutableSetOf()
        override fun getNonCriticalExtensionOIDs(): MutableSet<String> = mutableSetOf()
        override fun getExtensionValue(oid: String?): ByteArray? = null
    }

    @Test
    fun acceptsExactMatchingValidCertificate() {
        val cert = FakeX509Certificate("leash-test-cert-1".toByteArray())
        val expected = PinnedTlsClient.computeFingerprintBytes(cert)
        PinnedTlsClient.verifyLeafCertificate(arrayOf(cert), expected)
    }

    @Test(expected = CertificateException::class)
    fun rejectsMismatchedFingerprint() {
        val certA = FakeX509Certificate("leash-test-cert-a".toByteArray())
        val certB = FakeX509Certificate("leash-test-cert-b".toByteArray())
        PinnedTlsClient.verifyLeafCertificate(arrayOf(certB), PinnedTlsClient.computeFingerprintBytes(certA))
    }

    @Test(expected = CertificateExpiredException::class)
    fun rejectsExpiredCertificateEvenIfFingerprintMatches() {
        val cert = FakeX509Certificate("leash-expired-cert".toByteArray(), expired = true)
        val expected = PinnedTlsClient.computeFingerprintBytes(cert)
        PinnedTlsClient.verifyLeafCertificate(arrayOf(cert), expected)
    }

    @Test(expected = CertificateException::class)
    fun rejectsEmptyChain() {
        val dummy = ByteArray(32) { 1 }
        PinnedTlsClient.verifyLeafCertificate(emptyArray(), dummy)
    }

    @Test(expected = IllegalArgumentException::class)
    fun rejectsTruncatedFingerprintInBuild() {
        PinnedTlsClient.build("09:C6:B1")
    }

    @Test
    fun parsesFull32ByteFingerprint() {
        val fp = "09:C6:B1:BE:D7:1B:73:4E:5C:3F:C8:83:40:D1:08:59:08:9C:F8:56:61:32:55:5F:52:FA:37:09:0D:93:5D:FD"
        val bytes = PinnedTlsClient.parseFingerprintBytes(fp)
        assertEquals(32, bytes.size)
        assertEquals(0x09.toByte(), bytes[0])
        assertEquals(0xFD.toByte(), bytes[31])
    }
}
