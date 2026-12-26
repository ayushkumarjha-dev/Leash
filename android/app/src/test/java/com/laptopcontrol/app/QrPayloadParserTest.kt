package com.laptopcontrol.app.network

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class QrPayloadParserTest {
    @Test
    fun parsesValidPairingUri() {
        val uri = "lc://pair?host=MRXPLOIT&token=356861F260DDBE88EF7165FE085125F8&fp=09:C6:B1:BE:D7:1B:73:4E:5C:3F:C8:83:40:D1:08:59:08:9C:F8:56:61:32:55:5F:52:FA:37:09:0D:93:5D:FD"
        val parsed = QrPayloadParser.parse(uri)
        assertNotNull(parsed)
        assertEquals("MRXPLOIT", parsed?.host)
        assertEquals("356861F260DDBE88EF7165FE085125F8", parsed?.token)
        assertEquals("09:C6:B1:BE:D7:1B:73:4E:5C:3F:C8:83:40:D1:08:59:08:9C:F8:56:61:32:55:5F:52:FA:37:09:0D:93:5D:FD", parsed?.fingerprintSha256)
    }

    @Test
    fun parsesPairingUriWithAccidentalWhitespace() {
        val uri = "  lc://pair?host=MRXPLOIT&token=ABCD\nEF12&fp=09:C6:B1:BE  "
        val parsed = QrPayloadParser.parse(uri)
        assertNotNull(parsed)
        assertEquals("ABCDEF12", parsed?.token)
    }

    @Test
    fun parsesPairingUriWithRelay() {
        val uri = "lc://pair?host=MRXPLOIT&token=ABCD1234&fp=09:C6:B1&relay=https://my-relay.workers.dev"
        val parsed = QrPayloadParser.parse(uri)
        assertNotNull(parsed)
        assertEquals("https://my-relay.workers.dev", parsed?.relayUrl)
    }

    @Test
    fun rejectsInvalidOrIncompleteUri() {
        assertNull(QrPayloadParser.parse("https://example.com"))
        assertNull(QrPayloadParser.parse("lc://pair?host=OnlyHost"))
        assertNull(QrPayloadParser.parse(""))
    }
}
