package com.laptopcontrol.app.security

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.security.GeneralSecurityException
import java.security.KeyPairGenerator
import java.security.spec.ECGenParameterSpec
import javax.crypto.KeyAgreement

class E2eeTest {
    private fun generateP256Pair() = KeyPairGenerator.getInstance("EC").run {
        initialize(ECGenParameterSpec("secp256r1"))
        generateKeyPair()
    }

    @Test
    fun requestAndResponseRoundtripMatchesLaptopSideDerivation() {
        val laptopPair = generateP256Pair()
        val laptopEkB64 = E2eeCrypto.encodeB64UrlNoPad(laptopPair.public.encoded)
        val plaintextReq = """{"action":"sleep","delay_seconds":0}""".toByteArray(Charsets.UTF_8)

        val session = E2eeCrypto.startSession(laptopEkB64)
        session.use {
            val reqWire = it.encryptRequestBody("POST", "/power", plaintextReq)
            val reqMap = E2eeCrypto.parseFlatJsonStringMap(reqWire.toString(Charsets.UTF_8))!!
            val reqIv = E2eeCrypto.decodeB64UrlNoPad(reqMap["iv"]!!)
            val reqCt = E2eeCrypto.decodeB64UrlNoPad(reqMap["ct"]!!)

            // Laptop independently computes ECDH shared secret and derives the same reqKey / respKey.
            val phoneEphPub = E2eeCrypto.decodeP256PublicKey(it.ephPublicKeySpkiB64Url)
            val laptopSecret = KeyAgreement.getInstance("ECDH").run {
                init(laptopPair.private)
                doPhase(phoneEphPub, true)
                generateSecret()
            }
            val (laptopReqKey, laptopRespKey) = E2eeCrypto.deriveKeysFromSecret(laptopSecret)

            val decryptedReq = E2eeCrypto.aesGcmDecrypt(
                laptopReqKey,
                reqIv,
                reqCt,
                "req\nPOST\n/power".toByteArray(Charsets.UTF_8),
            )
            assertArrayEquals(plaintextReq, decryptedReq)

            // Encrypt response from laptop side and decrypt on phone side.
            val plaintextResp = """{"ok":true}""".toByteArray(Charsets.UTF_8)
            val (respIv, respCt) = E2eeCrypto.aesGcmEncrypt(
                laptopRespKey,
                plaintextResp,
                "resp\nPOST\n/power\n200".toByteArray(Charsets.UTF_8),
            )
            val respEnvelope =
                """{"iv":"${E2eeCrypto.encodeB64UrlNoPad(respIv)}","ct":"${E2eeCrypto.encodeB64UrlNoPad(respCt)}"}"""

            val decryptedResp = it.decryptResponseBody("POST", "/power", 200, respEnvelope)
            assertArrayEquals(plaintextResp, decryptedResp)

            // Wrong status code / path AAD must fail closed.
            var failed = false
            try {
                it.decryptResponseBody("POST", "/power", 201, respEnvelope)
            } catch (_: GeneralSecurityException) {
                failed = true
            }
            assertTrue("Expected AAD status mismatch to fail", failed)
        }
    }

    @Test(expected = GeneralSecurityException::class)
    fun tamperedCiphertextIsRejected() {
        val laptopPair = generateP256Pair()
        val laptopEkB64 = E2eeCrypto.encodeB64UrlNoPad(laptopPair.public.encoded)
        val session = E2eeCrypto.startSession(laptopEkB64)
        session.use {
            val reqWire = it.encryptRequestBody("POST", "/pair", """{"token":"abc"}""".toByteArray())
            val reqMap = E2eeCrypto.parseFlatJsonStringMap(reqWire.toString(Charsets.UTF_8))!!
            val reqIv = E2eeCrypto.decodeB64UrlNoPad(reqMap["iv"]!!)
            val reqCt = E2eeCrypto.decodeB64UrlNoPad(reqMap["ct"]!!).also { bytes ->
                bytes[0] = (bytes[0].toInt() xor 0xFF).toByte()
            }
            val phoneEphPub = E2eeCrypto.decodeP256PublicKey(it.ephPublicKeySpkiB64Url)
            val secret = KeyAgreement.getInstance("ECDH").run {
                init(laptopPair.private)
                doPhase(phoneEphPub, true)
                generateSecret()
            }
            val (reqKey, _) = E2eeCrypto.deriveKeysFromSecret(secret)
            E2eeCrypto.aesGcmDecrypt(reqKey, reqIv, reqCt, "req\nPOST\n/pair".toByteArray())
        }
    }

    @Test
    fun telemetryEnvelopeRoundtripAndTamperRejection() {
        val key = ByteArray(32) { (it + 1).toByte() }
        val keyB64 = E2eeCrypto.encodeB64UrlNoPad(key)
        val payload = """{"cpu_percent":42.5}""".toByteArray(Charsets.UTF_8)

        val env = E2eeCrypto.encryptTelemetryEnvelope(key, payload)
        assertTrue(E2eeCrypto.isE2eeTelemetryEnvelope(env))
        assertArrayEquals(payload, E2eeCrypto.decryptTelemetryEnvelope(keyB64, env))

        val wrongKey = ByteArray(32) { (it + 2).toByte() }
        var failed = false
        try {
            E2eeCrypto.decryptTelemetryEnvelope(wrongKey, env)
        } catch (_: GeneralSecurityException) {
            failed = true
        }
        assertTrue("Expected wrong telemetry key to fail", failed)
        assertFalse(E2eeCrypto.isE2eeTelemetryEnvelope("""{"cpu_percent":42.5}"""))
    }

    @Test
    fun rejectsDuplicateKeysAndNonP256Curve() {
        assertNull(E2eeCrypto.parseFlatJsonStringMap("""{"iv":"aa","iv":"bb","ct":"cc"}"""))

        val p384 = KeyPairGenerator.getInstance("EC").run {
            initialize(ECGenParameterSpec("secp384r1"))
            generateKeyPair().public
        }
        assertFalse(E2eeCrypto.isValidP256SpkiBase64Url(E2eeCrypto.encodeB64UrlNoPad(p384.encoded)))
    }
}
