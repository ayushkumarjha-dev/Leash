package com.laptopcontrol.app.network

import com.laptopcontrol.app.security.DeviceKeyManager
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import org.json.JSONObject
import java.util.UUID

class ApiHttpException(
    val statusCode: Int,
    val errorCode: String,
    override val message: String,
) : Exception(message)

/**
 * Signed HTTPS & WebSocket client matching the Leash agent-service contract.
 */
class LaptopApiClient(
    private val baseUrl: String,
    private val deviceId: String,
    private val client: OkHttpClient,
) {
    private val jsonMediaType = "application/json; charset=utf-8".toMediaType()

    fun pair(
        token: String,
        deviceName: String,
        deviceModel: String,
        publicKeySpkiB64: String,
    ): Result<String> = runCatching {
        val body = JSONObject()
            .put("token", token)
            .put("device_id", deviceId)
            .put("device_name", deviceName)
            .put("device_model", deviceModel)
            .put("public_key_spki_b64", publicKeySpkiB64)
            .toString()
        val req = Request.Builder()
            .url("${baseUrl.trimEnd('/')}/pair")
            .post(body.toRequestBody(jsonMediaType))
            .build()
        client.newCall(req).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) throw parseHttpError(resp.code, text)
            text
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

    fun deletePhoto(photoId: String): Result<String> = executeSigned("DELETE", "/photos/$photoId", null)

    fun downloadPhoto(photoId: String): Result<ByteArray> = runCatching {
        val path = "/photos/$photoId"
        val req = signedRequestBuilder("GET", path, ByteArray(0)).get().build()
        client.newCall(req).execute().use { resp ->
            if (!resp.isSuccessful) {
                throw parseHttpError(resp.code, resp.body?.string().orEmpty())
            }
            resp.body?.bytes() ?: error("Empty photo payload")
        }
    }

    fun openLiveWebSocket(
        onSampleJson: (String) -> Unit,
        onClosedOrFailed: (String) -> Unit,
    ): WebSocket {
        val wsUrl = baseUrl.trimEnd('/')
            .replaceFirst("https://", "wss://")
            .replaceFirst("http://", "ws://") + "/live"
        val req = signedRequestBuilder("GET", "/live", ByteArray(0))
            .url(wsUrl)
            .get()
            .build()
        return client.newWebSocket(
            req,
            object : WebSocketListener() {
                override fun onMessage(webSocket: WebSocket, text: String) {
                    onSampleJson(text)
                }

                override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                    onClosedOrFailed(reason.ifBlank { "Closed ($code)" })
                }

                override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                    onClosedOrFailed(t.message ?: "WebSocket disconnected")
                }
            },
        )
    }

    private fun executeSigned(method: String, path: String, jsonBody: String?): Result<String> = runCatching {
        val bodyBytes = jsonBody?.toByteArray(Charsets.UTF_8) ?: ByteArray(0)
        val builder = signedRequestBuilder(method, path, bodyBytes)
        when (method) {
            "GET" -> builder.get()
            "DELETE" -> builder.delete(bodyBytes.takeIf { it.isNotEmpty() }?.toRequestBody(jsonMediaType))
            else -> builder.method(method, bodyBytes.toRequestBody(jsonMediaType))
        }

        client.newCall(builder.build()).execute().use { resp ->
            val text = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) throw parseHttpError(resp.code, text)
            text
        }
    }

    private fun parseHttpError(statusCode: Int, rawBody: String): ApiHttpException {
        val json = runCatching { JSONObject(rawBody) }.getOrNull()
        val code = json?.optString("code").orEmpty()
        val msg = json?.optString("message").orEmpty().ifBlank {
            rawBody.ifBlank { "HTTP $statusCode" }
        }
        return ApiHttpException(statusCode = statusCode, errorCode = code, message = msg)
    }

    private fun signedRequestBuilder(method: String, path: String, bodyBytes: ByteArray): Request.Builder {
        val ts = System.currentTimeMillis() / 1000L
        val nonce = UUID.randomUUID().toString()
        val signature = DeviceKeyManager.signRequest(method, path, ts, nonce, bodyBytes)
        return Request.Builder()
            .url("${baseUrl.trimEnd('/')}$path")
            .header("X-Device-Id", deviceId)
            .header("X-Timestamp", ts.toString())
            .header("X-Nonce", nonce)
            .header("X-Signature", signature)
    }
}
