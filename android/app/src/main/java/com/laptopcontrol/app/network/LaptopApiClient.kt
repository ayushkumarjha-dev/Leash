package com.laptopcontrol.app.network

import com.laptopcontrol.app.security.DeviceKeyManager
import com.laptopcontrol.app.security.E2eeCrypto
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONObject
import java.net.URLEncoder
import java.util.UUID

class ApiHttpException(
    val statusCode: Int,
    val errorCode: String,
    override val message: String,
) : Exception(message)

/**
 * Signed HTTPS & WebSocket client matching the Leash agent-service contract.
 *
 * Security hardening:
 * - Strictly requires `https://` base URL and converts strictly to `wss://` for `/live` (`SEC-05`).
 * - Applies E2EE v1 (`X-Leash-E2EE: v1`, `X-Leash-E2EE-Eph`, `X-Relay-Room`) on relay requests
 *   when `laptopE2eePubKey` is present, signing the encrypted wire body bytes (`SEC-02`).
 * - Validates `photoId` allowlist before constructing `/photos/<id>` paths (`SEC-33`).
 * - Caps all response body reads (`SEC-37`) and sanitizes HTTP error messages (`SEC-46`).
 */
class LaptopApiClient(
    baseUrl: String,
    private val deviceId: String,
    private val client: OkHttpClient,
    private val isRelay: Boolean = false,
    private val roomId: String? = null,
    private val laptopE2eePubKey: String? = null,
    private val telemetryKeyB64Url: String? = null,
) {
    private val normalizedBaseUrl: String
    private val jsonMediaType = "application/json; charset=utf-8".toMediaType()
    private val useE2ee: Boolean
        get() = isRelay && !laptopE2eePubKey.isNullOrBlank()

    init {
        val trimmed = baseUrl.trim().trimEnd('/')
        require(trimmed.startsWith("https://", ignoreCase = true)) {
            "Insecure base URL rejected; HTTPS is required."
        }
        require(!trimmed.any { it.isWhitespace() || it.isISOControl() }) {
            "Invalid characters in base URL."
        }
        normalizedBaseUrl = trimmed
    }

    fun pair(
        token: String,
        deviceName: String,
        deviceModel: String,
        publicKeySpkiB64: String,
    ): Result<String> = runCatching {
        val path = "/pair"
        val plainBytes = JSONObject()
            .put("token", token)
            .put("device_id", deviceId)
            .put("device_name", deviceName)
            .put("device_model", deviceModel)
            .put("public_key_spki_b64", publicKeySpkiB64)
            .toString()
            .toByteArray(Charsets.UTF_8)

        val session = if (useE2ee) E2eeCrypto.startSession(laptopE2eePubKey!!) else null
        try {
            val wireBytes = session?.encryptRequestBody("POST", path, plainBytes) ?: plainBytes
            val builder = Request.Builder()
                .url("$normalizedBaseUrl$path")
                .post(wireBytes.toRequestBody(jsonMediaType))
            applyRelayAndE2eeHeaders(builder, session)

            client.newCall(builder.build()).execute().use { resp ->
                val rawBytes = ConnectionManager.readBodyCapped(resp.body, ConnectionManager.MAX_JSON_BYTES)
                val bodyText = resolveResponseBytes("POST", path, resp, rawBytes, session)
                    .toString(Charsets.UTF_8)
                if (!resp.isSuccessful) throw parseHttpError(resp.code, bodyText)
                bodyText
            }
        } finally {
            session?.close()
        }
    }

    fun getStatus(): Result<String> = executeSigned("GET", "/status", null)

    fun getActivity(): Result<String> = executeSigned("GET", "/activity", null)

    fun postPower(action: String, delaySeconds: Int = 0): Result<String> {
        val json = JSONObject()
            .put("action", action.lowercase())
            .put("delay_seconds", delaySeconds)
            .toString()
        return executeSigned("POST", "/power", json)
    }

    fun cancelTimedPower(): Result<String> = executeSigned("DELETE", "/power", null)

    fun takePhoto(): Result<String> = executeSigned("POST", "/camera", null)

    fun listPhotos(): Result<String> = executeSigned("GET", "/photos", null)

    fun deletePhoto(photoId: String): Result<String> {
        val safeId = requireValidPhotoId(photoId)
        val encoded = encodePathSegment(safeId)
        return executeSigned("DELETE", "/photos/$encoded", null)
    }

    fun downloadPhoto(photoId: String): Result<ByteArray> = runCatching {
        val safeId = requireValidPhotoId(photoId)
        val path = "/photos/${encodePathSegment(safeId)}"
        val session = if (useE2ee) E2eeCrypto.startSession(laptopE2eePubKey!!) else null
        try {
            val req = signedRequestBuilder("GET", path, ByteArray(0), session).get().build()
            client.newCall(req).execute().use { resp ->
                val rawBytes = ConnectionManager.readBodyCapped(resp.body, ConnectionManager.MAX_PHOTO_BYTES)
                val decoded = resolveResponseBytes("GET", path, resp, rawBytes, session)
                if (!resp.isSuccessful) {
                    throw parseHttpError(resp.code, decoded.toString(Charsets.UTF_8))
                }
                if (decoded.isEmpty()) error("Empty photo payload")
                decoded
            }
        } finally {
            session?.close()
        }
    }

    fun openLiveWebSocket(
        onSampleJson: (String) -> Unit,
        onClosedOrFailed: (String) -> Unit,
    ): WebSocket {
        val wsUrl = toWssUrl(normalizedBaseUrl) + "/live"
        val session = if (useE2ee) E2eeCrypto.startSession(laptopE2eePubKey!!) else null
        val req = try {
            signedRequestBuilder("GET", "/live", ByteArray(0), session)
                .url(wsUrl)
                .get()
                .build()
        } finally {
            session?.close()
        }
        return client.newWebSocket(
            req,
            object : WebSocketListener() {
                override fun onMessage(webSocket: WebSocket, text: String) {
                    if (text.length > ConnectionManager.MAX_JSON_BYTES.toInt()) return
                    val activeKey = telemetryKeyB64Url?.takeIf { it.isNotBlank() }
                    if (E2eeCrypto.isE2eeTelemetryEnvelope(text)) {
                        if (activeKey == null) return
                        val decrypted = runCatching {
                            E2eeCrypto.decryptTelemetryEnvelope(activeKey, text).toString(Charsets.UTF_8)
                        }.getOrNull() ?: return
                        onSampleJson(decrypted)
                    } else if (isRelay && activeKey != null) {
                        // Drop unencrypted telemetry frames on relay when a telemetry key is established.
                        return
                    } else {
                        onSampleJson(text)
                    }
                }

                override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                    onClosedOrFailed("Closed ($code)")
                }

                override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                    onClosedOrFailed("WebSocket disconnected")
                }
            },
        )
    }

    private fun executeSigned(method: String, path: String, jsonBody: String?): Result<String> = runCatching {
        val plainBytes = jsonBody?.toByteArray(Charsets.UTF_8) ?: ByteArray(0)
        val session = if (useE2ee) E2eeCrypto.startSession(laptopE2eePubKey!!) else null
        try {
            val wireBytes = if (plainBytes.isNotEmpty() && session != null) {
                session.encryptRequestBody(method, path, plainBytes)
            } else {
                plainBytes
            }
            // Sign the wire body bytes AFTER encryption.
            val builder = signedRequestBuilder(method, path, wireBytes, session)
            when (method) {
                "GET" -> builder.get()
                "DELETE" -> builder.delete(wireBytes.takeIf { it.isNotEmpty() }?.toRequestBody(jsonMediaType))
                else -> builder.method(method, wireBytes.toRequestBody(jsonMediaType))
            }

            client.newCall(builder.build()).execute().use { resp ->
                val rawBytes = ConnectionManager.readBodyCapped(resp.body, ConnectionManager.MAX_JSON_BYTES)
                val bodyText = resolveResponseBytes(method, path, resp, rawBytes, session)
                    .toString(Charsets.UTF_8)
                if (!resp.isSuccessful) throw parseHttpError(resp.code, bodyText)
                bodyText
            }
        } finally {
            session?.close()
        }
    }

    private fun resolveResponseBytes(
        method: String,
        path: String,
        resp: Response,
        rawBytes: ByteArray,
        session: E2eeCrypto.RequestSession?,
    ): ByteArray {
        val e2eeHeader = resp.header(E2eeCrypto.HEADER_E2EE)
        if (session != null && e2eeHeader.equals(E2eeCrypto.VERSION, ignoreCase = true)) {
            return session.decryptResponseBody(method, path, resp.code, rawBytes.toString(Charsets.UTF_8))
        }
        if (session != null && resp.isSuccessful) {
            throw SecurityException("Expected E2EE v1 response header on relay connection")
        }
        return rawBytes
    }

    private fun applyRelayAndE2eeHeaders(
        builder: Request.Builder,
        session: E2eeCrypto.RequestSession?,
    ) {
        if (isRelay && !roomId.isNullOrBlank()) {
            builder.header(E2eeCrypto.HEADER_RELAY_ROOM, roomId)
        }
        if (session != null) {
            builder.header(E2eeCrypto.HEADER_E2EE, E2eeCrypto.VERSION)
            builder.header(E2eeCrypto.HEADER_E2EE_EPH, session.ephPublicKeySpkiB64Url)
        }
    }

    private fun parseHttpError(statusCode: Int, rawBody: String): ApiHttpException {
        val json = runCatching { JSONObject(rawBody) }.getOrNull()
        val code = json?.optString("code").orEmpty()
            .filter { it.isLetterOrDigit() || it == '_' }
            .take(48)
        val friendly = mapFriendlyHttpError(statusCode, code)
        return ApiHttpException(statusCode = statusCode, errorCode = code, message = friendly)
    }

    private fun signedRequestBuilder(
        method: String,
        path: String,
        wireBodyBytes: ByteArray,
        session: E2eeCrypto.RequestSession?,
    ): Request.Builder {
        val ts = System.currentTimeMillis() / 1000L
        val nonce = UUID.randomUUID().toString()
        val signature = DeviceKeyManager.signRequest(method, path, ts, nonce, wireBodyBytes)
        return Request.Builder()
            .url("$normalizedBaseUrl$path")
            .header("X-Device-Id", deviceId)
            .header("X-Timestamp", ts.toString())
            .header("X-Nonce", nonce)
            .header("X-Signature", signature)
            .also { applyRelayAndE2eeHeaders(it, session) }
    }

    companion object {
        private val PHOTO_ID_REGEX = Regex("^[A-Za-z0-9_-]{1,64}$")

        fun isValidPhotoId(photoId: String): Boolean = PHOTO_ID_REGEX.matches(photoId)

        fun requireValidPhotoId(photoId: String): String {
            require(isValidPhotoId(photoId)) { "Invalid photo identifier" }
            return photoId
        }

        fun encodePathSegment(segment: String): String =
            URLEncoder.encode(segment, Charsets.UTF_8.name()).replace("+", "%20")

        fun toWssUrl(baseUrl: String): String {
            val trimmed = baseUrl.trim().trimEnd('/')
            require(trimmed.startsWith("https://", ignoreCase = true)) {
                "Only https:// URLs may upgrade to wss://."
            }
            return "wss://" + trimmed.substring("https://".length)
        }

        internal fun mapFriendlyHttpError(statusCode: Int, code: String): String = when (code) {
            "ALREADY_PAIRED" -> "This laptop is already paired with another phone."
            "PAIR_TOKEN_INVALID" -> "This pairing code is invalid or expired."
            "PAUSED" -> "Remote access is paused on your laptop."
            "CAMERA_DISABLED" -> "Camera capture is disabled on your laptop."
            "NOT_FOUND" -> "The requested item was not found on your laptop."
            "RATE_LIMITED" -> "Too many requests. Wait a moment and try again."
            "AUTH_EXPIRED", "AUTH_INVALID", "AUTH_UNKNOWN_DEVICE" -> "Device authentication failed. Re-verify or re-pair."
            else -> when (statusCode) {
                401, 403 -> "Request was rejected by your laptop (HTTP $statusCode)."
                404 -> "The requested item was not found."
                409 -> "This action conflicts with your laptop's current state."
                413 -> "The payload exceeded the allowed size limit."
                429 -> "Too many requests. Wait a moment and try again."
                in 500..599 -> "Your laptop or relay encountered an error (HTTP $statusCode)."
                else -> "Request failed (HTTP $statusCode)."
            }
        }
    }
}
