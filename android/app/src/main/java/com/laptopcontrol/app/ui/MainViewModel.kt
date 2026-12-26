package com.laptopcontrol.app.ui

import android.app.Application
import android.content.ContentValues
import android.graphics.BitmapFactory
import android.os.Build
import android.provider.MediaStore
import android.security.keystore.UserNotAuthenticatedException
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.laptopcontrol.app.data.PairingConfig
import com.laptopcontrol.app.data.PairingPreferences
import com.laptopcontrol.app.network.ConnectionManager
import com.laptopcontrol.app.network.LaptopApiClient
import com.laptopcontrol.app.network.MdnsDiscovery
import com.laptopcontrol.app.network.PinnedTlsClient
import com.laptopcontrol.app.network.QrPayloadParser
import com.laptopcontrol.app.security.DeviceKeyManager
import com.laptopcontrol.app.ui.model.ActivityLogEntry
import com.laptopcontrol.app.ui.model.CapturedPhoto
import com.laptopcontrol.app.ui.model.MainUiState
import com.laptopcontrol.app.ui.model.PhotoSource
import com.laptopcontrol.app.ui.model.PowerAction
import com.laptopcontrol.app.ui.model.ScreenDataMode
import com.laptopcontrol.app.ui.model.TimedPowerState
import com.laptopcontrol.app.ui.theme.ThemeMode
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import okhttp3.WebSocket
import org.json.JSONObject
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

class MainViewModel(application: Application) : AndroidViewModel(application) {
    private val prefs = PairingPreferences(application)

    private val _uiState = MutableStateFlow(MainUiState())
    val uiState: StateFlow<MainUiState> = _uiState.asStateFlow()

    private val _config = MutableStateFlow<PairingConfig?>(null)
    val config: StateFlow<PairingConfig?> = _config.asStateFlow()

    private val _photoBitmaps = MutableStateFlow<Map<String, ImageBitmap>>(emptyMap())
    val photoBitmaps: StateFlow<Map<String, ImageBitmap>> = _photoBitmaps.asStateFlow()

    private var activeClient: LaptopApiClient? = null
    private var liveSocket: WebSocket? = null
    private val timeFormat = SimpleDateFormat("h:mm a", Locale.getDefault())
    private val cpuRing = ArrayDeque<Float>()
    private val ramRing = ArrayDeque<Float>()
    private val tempRing = ArrayDeque<Float>()

    init {
        viewModelScope.launch {
            while (true) {
                kotlinx.coroutines.delay(1000)
                _uiState.update { state ->
                    val timed = state.timedPower
                    if (timed != null && timed.remainingSeconds > 0) {
                        state.copy(timedPower = timed.copy(remainingSeconds = timed.remainingSeconds - 1))
                    } else {
                        state
                    }
                }
            }
        }
        viewModelScope.launch {
            while (true) {
                kotlinx.coroutines.delay(10_000)
                if (_uiState.value.dataMode == ScreenDataMode.Online && activeClient != null) {
                    refreshPhotos()
                    refreshActivity()
                }
            }
        }
        viewModelScope.launch {
            prefs.configFlow.collect { cfg ->
                _config.value = cfg
                _uiState.update { state ->
                    state.copy(
                        notificationsEnabled = cfg.notificationsEnabled,
                        wrongPasswordAlertEnabled = cfg.wrongPasswordAlertsEnabled,
                        photoRetentionDays = cfg.photoRetentionDays,
                    )
                }
                if (cfg.isPaired && cfg.certFingerprint.isNotBlank() && activeClient == null) {
                    connectLive(cfg)
                }
            }
        }
    }

    fun connectLive(cfg: PairingConfig) {
        viewModelScope.launch {
            _uiState.update { it.copy(dataMode = ScreenDataMode.Loading) }
            val result = withContext(Dispatchers.IO) {
                val deviceId = cfg.deviceId.ifBlank { prefs.getOrCreateDeviceId() }
                val pinned = PinnedTlsClient.build(cfg.certFingerprint)
                val discoveredLocal = MdnsDiscovery.discoverFirst(
                    context = getApplication(),
                    expectedFingerprint = cfg.certFingerprint,
                )
                val endpoint = ConnectionManager.resolve(
                    localAddress = cfg.localAddress,
                    remoteUrl = cfg.tailscaleAddress,
                    pinnedClient = pinned,
                    extraLocalCandidates = listOfNotNull(discoveredLocal),
                ) ?: return@withContext null
                val api = LaptopApiClient(endpoint.baseUrl, deviceId, endpoint.client)
                Triple(api, endpoint, api.getStatus())
            }

            if (result == null) {
                activeClient = null
                _uiState.update {
                    it.copy(
                        dataMode = ScreenDataMode.Offline,
                        lastFeedbackMessage = if (cfg.tailscaleAddress.isBlank()) {
                            "No Cloudflare Worker URL saved. Add it in Settings or re-scan QR."
                        } else {
                            "Could not reach laptop locally or via ${cfg.tailscaleAddress}"
                        },
                        laptop = it.laptop.copy(
                            name = cfg.laptopName,
                            isOnline = false,
                            localAddress = cfg.localAddress,
                            tailscaleAddress = cfg.tailscaleAddress,
                        ),
                    )
                }
                return@launch
            }

            val (api, endpoint, statusResult) = result
            statusResult
                .onSuccess { json ->
                    activeClient = api
                    applyStatusJson(json, endpoint.type, cfg)
                    startLiveWebSocket(api)
                    refreshPhotos()
                    refreshActivity()
                }
                .onFailure { err ->
                    activeClient = null
                    if (isKeystoreAuthExpired(err)) {
                        _uiState.update { it.copy(needsBiometricReauth = true) }
                    } else {
                        _uiState.update {
                            it.copy(
                                dataMode = ScreenDataMode.Offline,
                                lastFeedbackMessage = err.message,
                                laptop = it.laptop.copy(
                                    name = cfg.laptopName,
                                    isOnline = false,
                                    connectionType = endpoint.type,
                                    localAddress = cfg.localAddress,
                                    tailscaleAddress = cfg.tailscaleAddress,
                                ),
                            )
                        }
                    }
                }
        }
    }

    fun pairWithQr(
        rawQr: String,
        localAddress: String,
        tailscaleAddress: String,
        onResult: (Result<String>) -> Unit,
    ) {
        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) {
                runCatching {
                    val payload = QrPayloadParser.parse(rawQr)
                        ?: error("Invalid LaptopControl pairing QR code")
                    DeviceKeyManager.ensureKeyExists()
                    val pubKey = DeviceKeyManager.publicKeySpkiBase64()
                    val deviceId = prefs.getOrCreateDeviceId()
                    val pinned = PinnedTlsClient.build(payload.fingerprintSha256)
                    val discoveredLocal = MdnsDiscovery.discoverFirst(
                        context = getApplication(),
                        expectedFingerprint = payload.fingerprintSha256,
                    )
                    val resolvedRemote = tailscaleAddress.ifBlank { payload.relayUrl.orEmpty() }
                    val endpoint = ConnectionManager.resolve(
                        localAddress = localAddress,
                        remoteUrl = resolvedRemote.ifBlank { localAddress },
                        pinnedClient = pinned,
                        extraLocalCandidates = listOfNotNull(discoveredLocal),
                    ) ?: error("Could not reach laptop at $localAddress")
                    val api = LaptopApiClient(endpoint.baseUrl, deviceId, endpoint.client)
                    api.pair(payload.token, Build.MODEL ?: "Android", pubKey).getOrThrow()
                    val resolvedLocal = discoveredLocal ?: localAddress
                    prefs.savePairing(
                        laptopName = payload.host,
                        certFingerprint = payload.fingerprintSha256,
                        localAddress = resolvedLocal,
                        tailscaleAddress = resolvedRemote,
                    )
                    activeClient = api
                    val savedCfg = PairingConfig(
                        deviceId = deviceId,
                        isPaired = true,
                        laptopName = payload.host,
                        certFingerprint = payload.fingerprintSha256,
                        localAddress = resolvedLocal,
                        tailscaleAddress = resolvedRemote,
                        themeMode = _config.value?.themeMode ?: ThemeMode.Dark,
                        notificationsEnabled = _config.value?.notificationsEnabled ?: true,
                        wrongPasswordAlertsEnabled = _config.value?.wrongPasswordAlertsEnabled ?: true,
                        photoRetentionDays = _config.value?.photoRetentionDays ?: 14,
                    )
                    api.getStatus().onSuccess { statusJson ->
                        applyStatusJson(statusJson, endpoint.type, savedCfg)
                        startLiveWebSocket(api)
                        refreshPhotos()
                        refreshActivity()
                    }
                    payload.host
                }
            }
            onResult(res)
        }
    }

    fun unpair(onDone: () -> Unit) {
        viewModelScope.launch {
            liveSocket?.close(1000, "Unpaired")
            liveSocket = null
            activeClient = null
            withContext(Dispatchers.IO) {
                runCatching { DeviceKeyManager.deleteKey() }
                prefs.clearPairing()
            }
            _uiState.value = MainUiState()
            onDone()
        }
    }

    fun sendPowerAction(action: PowerAction, delaySeconds: Int = 0, onFeedback: (String) -> Unit) {
        val api = activeClient
        if (api == null) {
            onFeedback("Laptop is offline or not paired")
            return
        }

        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) { api.postPower(action.name.lowercase(), delaySeconds) }
            res.onSuccess {
                val entry = ActivityLogEntry(
                    id = "log-${System.currentTimeMillis()}",
                    title = "${action.verb} sent",
                    detail = if (delaySeconds > 0) "Scheduled in ${delaySeconds / 60} min" else "Executed on laptop",
                    timestamp = timeFormat.format(Date()),
                )
                _uiState.update {
                    it.copy(
                        timedPower = if (delaySeconds > 0) TimedPowerState(action, delaySeconds) else it.timedPower,
                        activityLog = (listOf(entry) + it.activityLog).take(20),
                    )
                }
                if (delaySeconds > 0) {
                    onFeedback("${action.title} scheduled in ${delaySeconds / 60} min")
                } else {
                    onFeedback("${action.verb} command sent")
                }
            }.onFailure { err ->
                onFeedback("Power command failed: ${err.message}")
            }
        }
    }

    fun cancelTimedPower(onFeedback: (String) -> Unit) {
        val api = activeClient
        if (api == null) {
            onFeedback("Laptop is offline or not paired")
            return
        }

        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) { api.cancelTimedPower() }
            res.onSuccess {
                val entry = ActivityLogEntry(
                    id = "log-${System.currentTimeMillis()}",
                    title = "Timed power cancelled",
                    detail = "Cancelled from phone",
                    timestamp = timeFormat.format(Date()),
                )
                _uiState.update {
                    it.copy(
                        timedPower = null,
                        activityLog = (listOf(entry) + it.activityLog).take(20),
                    )
                }
                onFeedback("Timed power action cancelled")
            }.onFailure { err ->
                onFeedback("Cancel failed: ${err.message}")
            }
        }
    }

    fun takePhoto(onFeedback: (String) -> Unit) {
        val api = activeClient
        if (api == null) {
            onFeedback("Laptop is offline or not paired")
            return
        }
        _uiState.update { it.copy(isCapturingPhoto = true) }

        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) { api.takePhoto() }
            _uiState.update { it.copy(isCapturingPhoto = false) }
            res.onSuccess {
                val entry = ActivityLogEntry(
                    id = "log-${System.currentTimeMillis()}",
                    title = "Manual photo captured",
                    detail = "Encrypted & stored on laptop",
                    timestamp = timeFormat.format(Date()),
                )
                _uiState.update { it.copy(activityLog = (listOf(entry) + it.activityLog).take(20)) }
                refreshPhotos()
                onFeedback("Photo captured & encrypted on laptop")
            }.onFailure { err ->
                onFeedback("Camera failed: ${err.message}")
            }
        }
    }

    fun clearBiometricReauth() {
        _uiState.update { it.copy(needsBiometricReauth = false) }
    }

    fun retryAfterBiometric() {
        _uiState.update { it.copy(needsBiometricReauth = false) }
        val cfg = _config.value ?: return
        if (cfg.isPaired && cfg.certFingerprint.isNotBlank()) {
            connectLive(cfg)
        }
    }

    private fun isKeystoreAuthExpired(err: Throwable?): Boolean {
        var cur: Throwable? = err
        while (cur != null) {
            if (cur is UserNotAuthenticatedException ||
                cur.message?.contains("User not authenticated", ignoreCase = true) == true
            ) {
                return true
            }
            cur = cur.cause
        }
        return false
    }

    fun refreshPhotos() {
        val api = activeClient ?: return
        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) { api.listPhotos() }
            res.onSuccess { json ->
                val arr = JSONObject(json).optJSONArray("photos") ?: return@onSuccess
                val items = buildList {
                    for (i in 0 until arr.length()) {
                        val obj = arr.getJSONObject(i)
                        val source = if (obj.optString("source") == "wrong_password") {
                            PhotoSource.WrongPassword
                        } else {
                            PhotoSource.Manual
                        }
                        val created = obj.optLong("created_at_unix", 0L)
                        val tsLabel = if (created > 0L) timeFormat.format(Date(created * 1000L)) else "Unknown"
                        val kb = (obj.optInt("size_bytes", 0) / 1024).coerceAtLeast(1)
                        add(
                            CapturedPhoto(
                                id = obj.optString("id"),
                                timestampLabel = tsLabel,
                                relativeTime = tsLabel,
                                source = source,
                                cameraStatusNote = obj.optString("note"),
                                sizeLabel = "$kb KB",
                            ),
                        )
                    }
                }
                _uiState.update { it.copy(photos = items) }
            }
        }
    }

    fun refreshActivity() {
        val api = activeClient ?: return
        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) { api.getActivity() }
            res.onSuccess { json ->
                val arr = JSONObject(json).optJSONArray("activity") ?: return@onSuccess
                val items = buildList {
                    for (i in 0 until arr.length()) {
                        val obj = arr.getJSONObject(i)
                        val ts = obj.optLong("timestamp", 0L)
                        val tsLabel = if (ts > 0L) timeFormat.format(Date(ts * 1000L)) else "—"
                        add(
                            ActivityLogEntry(
                                id = obj.optLong("id").toString(),
                                title = obj.optString("title"),
                                detail = obj.optString("detail"),
                                timestamp = tsLabel,
                                isAlert = obj.optBoolean("is_alert", false),
                            ),
                        )
                    }
                }
                _uiState.update { it.copy(activityLog = items) }
            }
        }
    }

    fun loadPhotoBitmap(photoId: String) {
        if (_photoBitmaps.value.containsKey(photoId)) return
        val api = activeClient ?: return
        viewModelScope.launch {
            val bitmap = withContext(Dispatchers.IO) {
                api.downloadPhoto(photoId).getOrNull()?.let { bytes ->
                    BitmapFactory.decodeByteArray(bytes, 0, bytes.size)?.asImageBitmap()
                }
            }
            if (bitmap != null) {
                _photoBitmaps.update { it + (photoId to bitmap) }
            }
        }
    }

    fun savePhotoToGallery(photo: CapturedPhoto, onFeedback: (String) -> Unit) {
        val api = activeClient
        if (api == null) {
            onFeedback("Laptop is offline or not paired")
            return
        }

        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) {
                runCatching {
                    val bytes = api.downloadPhoto(photo.id).getOrThrow()
                    val resolver = getApplication<Application>().contentResolver
                    val values = ContentValues().apply {
                        put(MediaStore.Images.Media.DISPLAY_NAME, "LaptopControl_${photo.id}.jpg")
                        put(MediaStore.Images.Media.MIME_TYPE, "image/jpeg")
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                            put(MediaStore.Images.Media.RELATIVE_PATH, "Pictures/LaptopControl")
                            put(MediaStore.Images.Media.IS_PENDING, 1)
                        }
                    }
                    val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
                        ?: error("Could not create MediaStore entry")
                    resolver.openOutputStream(uri)?.use { out -> out.write(bytes) }
                        ?: error("Could not open MediaStore output stream")
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                        values.clear()
                        values.put(MediaStore.Images.Media.IS_PENDING, 0)
                        resolver.update(uri, values, null, null)
                    }
                }
            }
            res.onSuccess {
                _uiState.update { state ->
                    state.copy(photos = state.photos.map { if (it.id == photo.id) it.copy(isSaved = true) else it })
                }
                onFeedback("Saved to Pictures/LaptopControl")
            }.onFailure { err ->
                onFeedback("Save failed: ${err.message}")
            }
        }
    }

    fun deletePhoto(photo: CapturedPhoto, onFeedback: (String) -> Unit) {
        val api = activeClient
        if (api == null) {
            onFeedback("Laptop is offline or not paired")
            return
        }

        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) { api.deletePhoto(photo.id) }
            res.onSuccess {
                _photoBitmaps.update { it - photo.id }
                _uiState.update { it.copy(photos = it.photos.filterNot { p -> p.id == photo.id }) }
                onFeedback("Photo deleted")
            }.onFailure { err ->
                onFeedback("Delete failed: ${err.message}")
            }
        }
    }

    fun setThemeMode(mode: ThemeMode) {
        viewModelScope.launch { prefs.setThemeMode(mode) }
    }

    fun setNotifications(enabled: Boolean) {
        viewModelScope.launch { prefs.setNotificationsEnabled(enabled) }
    }

    fun setWrongPasswordAlerts(enabled: Boolean) {
        viewModelScope.launch { prefs.setWrongPasswordAlerts(enabled) }
    }

    fun setRetentionDays(days: Int) {
        viewModelScope.launch { prefs.setPhotoRetentionDays(days) }
    }

    fun setHistoryRange(range: com.laptopcontrol.app.ui.model.HistoryRange) {
        _uiState.update { it.copy(selectedRange = range, liveHistory = sliceHistory(range)) }
    }

    fun setPhotoFilter(filter: com.laptopcontrol.app.ui.model.PhotoFilter) {
        _uiState.update { it.copy(photoFilter = filter) }
    }

    fun setTempSensorAvailable(available: Boolean) {
        _uiState.update { it.copy(sensorTemperatureAvailable = available) }
    }

    fun updateRemoteUrl(url: String) {
        val trimmed = url.trim()
        viewModelScope.launch {
            prefs.setTailscaleAddress(trimmed)
            val updated = _config.value?.copy(tailscaleAddress = trimmed) ?: return@launch
            _config.value = updated
            if (updated.isPaired && updated.certFingerprint.isNotBlank()) {
                connectLive(updated)
            }
        }
    }

    private fun startLiveWebSocket(api: LaptopApiClient) {
        liveSocket?.close(1000, "Reconnect")
        liveSocket = api.openLiveWebSocket(
            onSampleJson = { text -> applyTelemetrySampleJson(text) },
            onClosedOrFailed = {
                if (activeClient === api) {
                    activeClient = null
                    _uiState.update {
                        it.copy(
                            dataMode = ScreenDataMode.Offline,
                            laptop = it.laptop.copy(isOnline = false),
                        )
                    }
                    viewModelScope.launch {
                        kotlinx.coroutines.delay(3000)
                        val cfg = _config.value
                        if (cfg != null && cfg.isPaired && cfg.certFingerprint.isNotBlank() && activeClient == null) {
                            connectLive(cfg)
                        }
                    }
                }
            },
        )
    }

    private fun applyStatusJson(
        rawJson: String,
        connectionType: com.laptopcontrol.app.ui.model.ConnectionType,
        cfg: PairingConfig,
    ) {
        val obj = JSONObject(rawJson)
        val stateStr = obj.optString("state", "online")
        val telemetry = obj.optJSONObject("telemetry")
        val battery = telemetry?.optJSONObject("battery")
        val temp = if (telemetry != null && !telemetry.isNull("temperature_celsius")) {
            telemetry.optDouble("temperature_celsius").toFloat()
        } else {
            null
        }
        val uptimeSec = obj.optLong("uptime_seconds", 0L)
        val uptimeLabel = formatUptime(uptimeSec)
        val scheduledObj = obj.optJSONObject("scheduled_power")
        val timed = scheduledObj?.let { s ->
            val act = runCatching {
                PowerAction.valueOf(s.optString("action").replaceFirstChar(Char::uppercase))
            }.getOrNull()
            val rem = (s.optLong("execute_at_unix", 0L) - System.currentTimeMillis() / 1000L).toInt().coerceAtLeast(0)
            act?.let { TimedPowerState(it, rem) }
        }

        _uiState.update { current ->
            current.copy(
                dataMode = ScreenDataMode.Online,
                sensorTemperatureAvailable = temp != null,
                timedPower = timed,
                laptop = current.laptop.copy(
                    name = obj.optString("laptop_name", cfg.laptopName),
                    isOnline = stateStr != "offline",
                    connectionType = connectionType,
                    lastSeenLabel = "Just now",
                    uptimeLabel = uptimeLabel,
                    localAddress = cfg.localAddress,
                    tailscaleAddress = cfg.tailscaleAddress,
                    cpuPercent = telemetry?.optDouble("cpu_percent", current.laptop.cpuPercent.toDouble())?.toFloat()
                        ?: current.laptop.cpuPercent,
                    ramPercent = telemetry?.optDouble("ram_percent", current.laptop.ramPercent.toDouble())?.toFloat()
                        ?: current.laptop.ramPercent,
                    ramUsedGb = telemetry?.optDouble("ram_used_gb", current.laptop.ramUsedGb.toDouble())?.toFloat()
                        ?: current.laptop.ramUsedGb,
                    ramTotalGb = telemetry?.optDouble("ram_total_gb", current.laptop.ramTotalGb.toDouble())?.toFloat()
                        ?: current.laptop.ramTotalGb,
                    batteryPercent = battery?.optInt("percent", current.laptop.batteryPercent)
                        ?: current.laptop.batteryPercent,
                    isCharging = battery?.optBoolean("is_charging", current.laptop.isCharging)
                        ?: current.laptop.isCharging,
                    temperatureCelsius = temp,
                ),
            )
        }
    }

    private fun applyTelemetrySampleJson(rawJson: String) {
        val telemetry = runCatching { JSONObject(rawJson) }.getOrNull() ?: return
        val battery = telemetry.optJSONObject("battery")
        val temp = if (!telemetry.isNull("temperature_celsius")) {
            telemetry.optDouble("temperature_celsius").toFloat()
        } else {
            null
        }
        val uptimeLabel = formatUptime(telemetry.optLong("uptime_seconds", 0L))
        val cpu = telemetry.optDouble("cpu_percent").toFloat()
        val ram = telemetry.optDouble("ram_percent").toFloat()
        synchronized(cpuRing) {
            appendCapped(cpuRing, cpu, MAX_HISTORY_SAMPLES)
            appendCapped(ramRing, ram, MAX_HISTORY_SAMPLES)
            if (temp != null) {
                appendCapped(tempRing, temp, MAX_HISTORY_SAMPLES)
            }
        }
        _uiState.update { current ->
            current.copy(
                dataMode = ScreenDataMode.Online,
                isLivePaired = true,
                liveHistory = sliceHistory(current.selectedRange),
                sensorTemperatureAvailable = temp != null,
                laptop = current.laptop.copy(
                    isOnline = true,
                    lastSeenLabel = "Just now",
                    uptimeLabel = uptimeLabel,
                    cpuPercent = cpu,
                    ramPercent = ram,
                    ramUsedGb = telemetry.optDouble("ram_used_gb").toFloat(),
                    ramTotalGb = telemetry.optDouble("ram_total_gb").toFloat(),
                    batteryPercent = battery?.optInt("percent") ?: current.laptop.batteryPercent,
                    isCharging = battery?.optBoolean("is_charging") ?: current.laptop.isCharging,
                    temperatureCelsius = temp,
                ),
            )
        }
    }

    private fun appendCapped(ring: ArrayDeque<Float>, value: Float, max: Int) {
        ring.addLast(value)
        while (ring.size > max) {
            ring.removeFirst()
        }
    }

    private fun sliceHistory(range: com.laptopcontrol.app.ui.model.HistoryRange): com.laptopcontrol.app.ui.model.MetricSeries? {
        val sampleCount = when (range) {
            com.laptopcontrol.app.ui.model.HistoryRange.OneMin -> 30
            com.laptopcontrol.app.ui.model.HistoryRange.FiveMin -> 150
            com.laptopcontrol.app.ui.model.HistoryRange.FifteenMin -> MAX_HISTORY_SAMPLES
        }
        return synchronized(cpuRing) {
            if (cpuRing.size < 2) return@synchronized null
            com.laptopcontrol.app.ui.model.MetricSeries(
                cpu = cpuRing.takeLast(sampleCount),
                ram = ramRing.takeLast(sampleCount),
                temperature = tempRing.takeLast(sampleCount),
            )
        }
    }

    private companion object {
        const val MAX_HISTORY_SAMPLES = 450 // 15 min @ 2s interval
    }

    private fun formatUptime(seconds: Long): String {
        val days = seconds / 86_400
        val hours = (seconds % 86_400) / 3_600
        val mins = (seconds % 3_600) / 60
        return if (days > 0) "${days}d ${hours}h ${mins}m" else "${hours}h ${mins}m"
    }

    override fun onCleared() {
        liveSocket?.close(1000, "Cleared")
        super.onCleared()
    }
}
