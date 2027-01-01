package com.laptopcontrol.app.network

import com.laptopcontrol.app.security.E2eeCrypto
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import java.security.KeyPairGenerator
import java.security.spec.ECGenParameterSpec

class QrPayloadParserTest {
    private val validFp =
        "09:C6:B1:BE:D7:1B:73:4E:5C:3F:C8:83:40:D1:08:59:08:9C:F8:56:61:32:55:5F:52:FA:37:09:0D:93:5D:FD"
    private val validToken = "356861F260DDBE88EF7165FE085125F8"

    private fun generateP256SpkiB64Url(): String {
        val kpg = KeyPairGenerator.getInstance("EC")
        kpg.initialize(ECGenParameterSpec("secp256r1"))
        return E2eeCrypto.encodeB64UrlNoPad(kpg.generateKeyPair().public.encoded)
    }

    @Test
    fun parsesValidPairingUri() {
        val uri = "lc://pair?host=MRXPLOIT&token=$validToken&fp=$validFp"
        val parsed = QrPayloadParser.parse(uri)
        assertNotNull(parsed)
        assertEquals("MRXPLOIT", parsed?.host)
        assertEquals(validToken, parsed?.token)
        assertEquals(validFp, parsed?.fingerprintSha256)
    }

    @Test
    fun parsesValidPairingUriWithRelayRoomAndEk() {
        val ek = generateP256SpkiB64Url()
        val uri = "lc://pair?host=MRXPLOIT&token=$validToken&fp=$validFp" +
            "&relay=https%3A%2F%2Fmy-relay.workers.dev&room=room_1234-ABCD&ek=$ek"
        val parsed = QrPayloadParser.parse(uri)
        assertNotNull(parsed)
        assertEquals("https://my-relay.workers.dev", parsed?.relayUrl)
        assertEquals("room_1234-ABCD", parsed?.roomId)
        assertEquals(ek, parsed?.e2eePublicKeyB64)
    }

    @Test
    fun parsesExactAgentServiceLaptopControlUri() {
        val ek = generateP256SpkiB64Url()
        val encodedFp = validFp.replace(":", "%3A")
        val uri = "laptopcontrol://pair?host=192.168.1.5&port=8443&fp=$encodedFp" +
            "&token=$validToken&name=MRXPLOIT%20PC" +
            "&relay=https%3A%2F%2Flaptopcontrol-relay.ayushkrjha85.workers.dev" +
            "&room=0123456789abcdef0123456789abcdef&ek=$ek"
        val parsed = QrPayloadParser.parse(uri)
        assertNotNull(parsed)
        assertEquals("192.168.1.5", parsed?.host)
        assertEquals(8443, parsed?.port)
        assertEquals(validFp, parsed?.fingerprintSha256)
        assertEquals(validToken, parsed?.token)
        assertEquals("https://laptopcontrol-relay.ayushkrjha85.workers.dev", parsed?.relayUrl)
        assertEquals("0123456789abcdef0123456789abcdef", parsed?.roomId)
        assertEquals(ek, parsed?.e2eePublicKeyB64)
        assertNull(
            QrPayloadParser.parse(
                "laptopcontrol://pair?host=192.168.1.5&port=99999&fp=$encodedFp&token=$validToken",
            ),
        )
    }

    @Test
    fun acceptsRaw64HexAndDashSeparatedFingerprint() {
        val rawHex = validFp.replace(":", "").lowercase()
        val dashed = validFp.replace(":", "-")
        assertEquals(validFp, QrPayloadParser.parse("lc://pair?host=BOX&token=$validToken&fp=$rawHex")?.fingerprintSha256)
        assertEquals(validFp, QrPayloadParser.parse("lc://pair?host=BOX&token=$validToken&fp=$dashed")?.fingerprintSha256)
    }

    @Test
    fun rejectsTruncatedFingerprintAndWeakToken() {
        assertNull(QrPayloadParser.parse("lc://pair?host=MRXPLOIT&token=$validToken&fp=09:C6:B1"))
        assertNull(QrPayloadParser.parse("lc://pair?host=MRXPLOIT&token=$validToken&fp=09:C6:B1:BE"))
        assertNull(QrPayloadParser.parse("lc://pair?host=MRXPLOIT&token=ABCD1234&fp=$validFp"))
        assertNull(QrPayloadParser.parse("lc://pair?host=MRXPLOIT&token=ZZZZZZZZZZZZZZZZ&fp=$validFp"))
    }

    @Test
    fun rejectsWhitespaceControlCharsAndOversizedPayloads() {
        assertNull(QrPayloadParser.parse("  lc://pair?host=MRXPLOIT&token=$validToken&fp=$validFp  "))
        assertNull(QrPayloadParser.parse("lc://pair?host=MRXPLOIT&token=ABCD\nEF1234567890&fp=$validFp"))
        assertNull(QrPayloadParser.parse("lc://pair?host=MRXPLOIT&token=$validToken&fp=$validFp\u0000"))
        val oversized = "lc://pair?host=MRXPLOIT&token=$validToken&fp=$validFp&room=" + "a".repeat(1025)
        assertNull(QrPayloadParser.parse(oversized))
    }

    @Test
    fun rejectsMalformedPercentEncodingAndPreservesPlusSign() {
        assertNull(QrPayloadParser.parse("lc://pair?host=MR%ZZX&token=$validToken&fp=$validFp"))
        assertNull(QrPayloadParser.parse("lc://pair?host=MR%2&token=$validToken&fp=$validFp"))
        assertEquals("a+b", QrPayloadParser.percentDecodeStrict("a+b"))
    }

    @Test
    fun rejectsDuplicateKeys() {
        assertNull(
            QrPayloadParser.parse(
                "lc://pair?host=GOOD&host=EVIL&token=$validToken&fp=$validFp",
            ),
        )
        assertNull(
            QrPayloadParser.parse(
                "lc://pair?host=GOOD&HOST=EVIL&token=$validToken&fp=$validFp",
            ),
        )
    }

    @Test
    fun rejectsInsecureOrPrivateRelayUrls() {
        val badRelays = listOf(
            "http://my-relay.workers.dev",
            "ws://my-relay.workers.dev",
            "https://user:pass@my-relay.workers.dev",
            "https://my-relay.workers.dev/extra",
            "https://my-relay.workers.dev?x=1",
            "https://my-relay.workers.dev#frag",
            "https://localhost",
            "https://127.0.0.1",
            "https://10.0.0.1",
            "https://172.16.0.5",
            "https://192.168.1.10",
            "https://169.254.169.254",
            "https://0.0.0.0",
            "https://2130706433",
            "https://0177.0.0.1",
            "https://[::1]",
            "https://[fe80::1]",
            "https://[fd00::1]",
            "https://[::ffff:127.0.0.1]",
            "https://box.local",
        )
        for (relay in badRelays) {
            assertNull(
                "Expected relay to be rejected: $relay",
                QrPayloadParser.parse("lc://pair?host=BOX&token=$validToken&fp=$validFp&relay=$relay"),
            )
        }
    }

    @Test
    fun rejectsInvalidRoomOrEk() {
        assertNull(QrPayloadParser.parse("lc://pair?host=BOX&token=$validToken&fp=$validFp&room=short"))
        assertNull(QrPayloadParser.parse("lc://pair?host=BOX&token=$validToken&fp=$validFp&room=bad!room123"))
        assertNull(QrPayloadParser.parse("lc://pair?host=BOX&token=$validToken&fp=$validFp&ek=not-a-valid-key"))
        assertNull(QrPayloadParser.parse("lc://pair?host=BOX&token=$validToken&fp=$validFp&ek=AAAA=="))
    }

    @Test
    fun rejectsInvalidHostPortAndExtraPathOrFragment() {
        assertNull(QrPayloadParser.parse("https://example.com"))
        assertNull(QrPayloadParser.parse("lc://pair?host=OnlyHost"))
        assertNull(QrPayloadParser.parse("lc://pair/extra?host=BOX&token=$validToken&fp=$validFp"))
        assertNull(QrPayloadParser.parse("lc://pair?host=BOX:99999&token=$validToken&fp=$validFp"))
        assertNull(QrPayloadParser.parse("lc://pair?host=BOX:0&token=$validToken&fp=$validFp"))
        assertNull(QrPayloadParser.parse("lc://pair?host=BOX&token=$validToken&fp=$validFp#frag"))
        assertNull(QrPayloadParser.parse(""))
    }
}
