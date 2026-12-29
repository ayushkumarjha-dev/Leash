package com.laptopcontrol.app

import com.laptopcontrol.app.network.ConnectionManager
import com.laptopcontrol.app.network.LaptopApiClient
import com.laptopcontrol.app.network.MdnsDiscovery
import com.laptopcontrol.app.security.BiometricErrorClassifier
import com.laptopcontrol.app.security.BiometricResult
import com.laptopcontrol.app.security.DeviceKeyManager
import com.laptopcontrol.app.security.PrefsCrypto
import com.laptopcontrol.app.ui.MainViewModel
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.net.InetAddress

class SecurityHelpersTest {
    @Test
    fun photoIdAllowlistBlocksTraversalAndInjection() {
        assertTrue(LaptopApiClient.isValidPhotoId("photo_2026-12-28_01"))
        assertFalse(LaptopApiClient.isValidPhotoId(""))
        assertFalse(LaptopApiClient.isValidPhotoId("../status"))
        assertFalse(LaptopApiClient.isValidPhotoId("abc/def"))
        assertFalse(LaptopApiClient.isValidPhotoId("abc?x=1"))
        assertFalse(LaptopApiClient.isValidPhotoId("abc#frag"))
        assertFalse(LaptopApiClient.isValidPhotoId("abc\nDEF"))
        assertFalse(LaptopApiClient.isValidPhotoId("a".repeat(65)))
    }

    @Test
    fun toWssUrlStrictlyRejectsHttpAndWs() {
        assertEquals("wss://relay.example.com", LaptopApiClient.toWssUrl("https://relay.example.com/"))
        var failedHttp = false
        try {
            LaptopApiClient.toWssUrl("http://relay.example.com")
        } catch (_: IllegalArgumentException) {
            failedHttp = true
        }
        assertTrue(failedHttp)

        assertNull(ConnectionManager.requireHttpsEndpointUrl("http://192.168.1.5:8443", isRelay = false))
        assertNull(ConnectionManager.requireHttpsEndpointUrl("ws://relay.example.com", isRelay = true))
        assertEquals(
            "https://192.168.1.5:8443",
            ConnectionManager.requireHttpsEndpointUrl("192.168.1.5:8443", isRelay = false),
        )
    }

    @Test
    fun canonicalSigningPayloadRejectsControlCharsAndTraversal() {
        val ok = DeviceKeyManager.buildCanonicalPayload("POST", "/power", 1700000000L, "nonce-1", ByteArray(0))
        assertTrue(String(ok).startsWith("POST\n/power\n1700000000\nnonce-1\n"))

        listOf("/power\nGET", "/../pair", "no-slash", "/photos/a\r\nb").forEach { badPath ->
            var threw = false
            try {
                DeviceKeyManager.buildCanonicalPayload("GET", badPath, 1700000000L, "nonce-1", ByteArray(0))
            } catch (_: IllegalArgumentException) {
                threw = true
            }
            assertTrue("Expected bad path to be rejected: $badPath", threw)
        }
    }

    @Test
    fun startScreenExtraStrictlyGatedOnDebugAndAllowlist() {
        assertNull(MainActivity.resolveDebugStartScreen("home", isDebug = false))
        assertNull(MainActivity.resolveDebugStartScreen("settings", isDebug = false))
        assertNull(MainActivity.resolveDebugStartScreen("evil_route", isDebug = true))
        assertEquals("home", MainActivity.resolveDebugStartScreen("home", isDebug = true))
    }

    @Test
    fun relockUsesMonotonicClockAndForcesRelockOnReboot() {
        assertFalse(MainActivity.shouldRelock(0L, 120_000L, 60_000L))
        assertFalse(MainActivity.shouldRelock(10_000L, 69_999L, 60_000L))
        assertTrue(MainActivity.shouldRelock(10_000L, 70_000L, 60_000L))
        // Clock went backwards -> device rebooted -> fail closed and re-lock.
        assertTrue(MainActivity.shouldRelock(50_000L, 5_000L, 60_000L))
    }

    @Test
    fun biometricErrorClassifierSplitsTempAndPermanentLockout() {
        assertTrue(
            BiometricErrorClassifier.classify(BiometricErrorClassifier.ERR_LOCKOUT, "") is BiometricResult.TemporaryLockout,
        )
        assertTrue(
            BiometricErrorClassifier.classify(BiometricErrorClassifier.ERR_LOCKOUT_PERMANENT, "") is BiometricResult.PermanentLockout,
        )
        assertEquals(
            BiometricResult.NotEnrolled,
            BiometricErrorClassifier.classify(BiometricErrorClassifier.ERR_NO_DEVICE_CREDENTIAL, ""),
        )
        assertEquals(
            BiometricResult.Cancelled,
            BiometricErrorClassifier.classify(BiometricErrorClassifier.ERR_USER_CANCELED, ""),
        )
    }

    @Test
    fun mdnsFormatHostPortBracketsIpv6AndValidatesPort() {
        val v4 = InetAddress.getByName("192.168.1.20")
        val v6 = InetAddress.getByName("fe80::1")
        assertEquals("192.168.1.20:8443", MdnsDiscovery.formatHostPort(v4, 8443))
        assertEquals("[fe80:0:0:0:0:0:0:1]:8443", MdnsDiscovery.formatHostPort(v6, 8443))
        assertNull(MdnsDiscovery.formatHostPort(v4, 0))
        assertNull(MdnsDiscovery.formatHostPort(v4, 70000))
    }

    @Test
    fun prefsCryptoEnvelopeParsesAndRejectsInvalidFormat() {
        val iv = ByteArray(12) { it.toByte() }
        val ct = ByteArray(24) { (it + 10).toByte() }
        val formatted = PrefsCrypto.formatEnvelope(iv, ct)
        assertTrue(PrefsCrypto.isEncrypted(formatted))
        assertNotNull(PrefsCrypto.parseEnvelope(formatted))
        assertNull(PrefsCrypto.parseEnvelope("enc:v1:short:aa"))
        assertNull(PrefsCrypto.parseEnvelope("plaintext"))
    }

    @Test
    fun bitmapDownsampleBoundsLargeImages() {
        assertEquals(1, MainViewModel.computeInSampleSize(1280, 720, 2048))
        assertEquals(2, MainViewModel.computeInSampleSize(4096, 2048, 2048))
        assertEquals(4, MainViewModel.computeInSampleSize(8192, 4096, 2048))
    }
}
