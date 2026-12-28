package com.laptopcontrol.app.ui

import android.app.Application
import android.content.ContentValues
import android.graphics.BitmapFactory
import android.os.Build
import android.provider.MediaStore
import android.security.keystore.UserNotAuthenticatedException
import android.util.Log
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.laptopcontrol.app.data.CachedTelemetry
import com.laptopcontrol.app.data.PairingConfig
import com.laptopcontrol.app.data.PairingPreferences
import com.laptopcontrol.app.network.ConnectionManager
import com.laptopcontrol.app.network.LaptopApiClient
import com.laptopcontrol.app.network.MdnsDiscovery
import com.laptopcontrol.app.network.PinnedTlsClient
import com.laptopcontrol.app.network.QrPayloadParser
import com.laptopcontrol.app.security.DeviceKeyManager
import com.laptopcontrol.app.ui.model.ActionStatus
import com.laptopcontrol.app.ui.model.ActivityLogEntry
import com.laptopcontrol.app.ui.model.CapturedPhoto
import com.laptopcontrol.app.ui.model.ConnectionType
import com.laptopcontrol.app.ui.model.HistoryRange
import com.laptopcontrol.app.ui.model.MainUiState
import com.laptopcontrol.app.ui.model.MetricSeries
import com.laptopcontrol.app.ui.model.PhotoFilter
import com.laptopcontrol.app.ui.model.PhotoSource
import com.laptopcontrol.app.ui.model.PowerAction
import com.laptopcontrol.app.ui.model.PowerActionFeedback
import com.laptopcontrol.app.ui.model.ScreenDataMode
import com.laptopcontrol.app.ui.model.TimedPowerState
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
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
    private var prewarmedEndpoint: com.laptopcontrol.app.network.ResolvedEndpoint? = null
    private var prewarmInFlight: kotlinx.coroutines.Job? = null
    private var unlockedAtMs: Long = 0L
    private var authStartedAtMs: Long = 0L
    private var lastCachePersistMs: Long = 0L
    private var hydratedCacheOnce = false

    private val timeFormat = SimpleDateFormat("h:mm a", Locale.getDefault())
    private val dateTimeFormat = SimpleDateFormat("MMM d, h:mm a", Locale.getDefault())
    private val cpuRing = ArrayDeque<Float>()
    private val ramRing = ArrayDeque<Float>()
    private val tempRing = ArrayDeque<Float>()

    init {
        viewModelScope.launch {
            while (true) {
                delay(1000)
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
                delay(10_000)
                if (_uiState.value.dataMode == ScreenDataMode.Online && activeClient != null) {
                    flushPendingDeletes()
                    refreshPhotos(silent = true)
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
                        pendingDeleteIds = cfg.pendingDeletePhotoIds,
                        photos = state.photos.map { it.copy(pendingDelete = it.id in cfg.pendingDeletePhotoIds) },
                    )
                }
                if (!hydratedCacheOnce && cfg.isPaired) {
                    hydratedCacheOnce = true
                    hydrateCachedTelemetry(cfg)
                }
            }
        }
    }

    fun hydrateCachedTelemetry(cfg: PairingConfig) {
        val cached = cfg.cachedTelemetry
        val cachedLabel = cached?.let { formatCachedLabel(it.cachedAtUnix) }
        _uiState.update { current ->
            current.copy(
                isCachedData = cached != null && current.dataMode != ScreenDataMode.Online,
                cachedAtLabel = cachedLabel,
                sensorTemperatureAvailable = cached?.temperatureCelsius != null,
                laptop = current.laptop.copy(
                    name = cfg.laptopName.ifBlank { current.laptop.name },
                    localAddress = cfg.localAddress,
                    tailscaleAddress = cfg.tailscaleAddress,
                    cpuPercent = cached?.cpuPercent ?: current.laptop.cpuPercent,
                    ramPercent = cached?.ramPercent ?: current.laptop.ramPercent,
                    ramUsedGb = cached?.ramUsedGb ?: current.laptop.ramUsedGb,
                    ramTotalGb = cached?.ramTotalGb ?: current.laptop.ramTotalGb,
                    batteryPercent = cached?.batteryPercent ?: current.laptop.batteryPercent,
                    isCharging = cached?.isCharging ?: current.laptop.isCharging,
                    temperatureCelsius = cached?.temperatureCelsius,
                    uptimeLabel = cached?.uptimeLabel ?: current.laptop.uptimeLabel,
                    lastSeenLabel = cachedLabel ?: current.laptop.lastSeenLabel,
                ),
            )
        }
    }

    fun markBiometricStarted() {
        authStartedAtMs = System.currentTimeMillis()
    }

    /**
     * Unauthenticated pre-connect race started immediately on launch (while the
     * fingerprint prompt is visible). Sends ZERO signed requests, commands, or
     * protected data before unlock succeeds.
     */
    fun prewarmConnection(cfg: PairingConfig) {
        if (!cfg.isPaired || cfg.certFingerprint.isBlank()) return
        if (activeClient != null || prewarmedEndpoint != null || prewarmInFlight?.isActive == true) return
        prewarmInFlight = viewModelScope.launch {
            val t0 = System.currentTimeMillis()
            val pinned = PinnedTlsClient.build(cfg.certFingerprint)
            val resolved = ConnectionManager.raceResolve(
                localAddress = cfg.localAddress,
                remoteUrl = cfg.tailscaleAddress,
                pinnedClient = pinned,
                discoverLocal = {
                    MdnsDiscovery.discoverFirst(
                        context = getApplication(),
                        expectedFingerprint = cfg.certFingerprint,
                    )
                },
                upgradeScope = viewModelScope,
                onLocalUpgrade = { localEp ->
                    handleLocalUpgrade(localEp, cfg)
                },
            )
            prewarmedEndpoint = resolved
            Log.i(
                "LeashTiming",
                "prewarm_done found=${resolved != null} type=${resolved?.type?.name ?: "none"} ms=${System.currentTimeMillis() - t0}",
            )
        }
    }

    fun connectLive(cfg: PairingConfig, fromUnlock: Boolean = false) {
        if (!cfg.isPaired || cfg.certFingerprint.isBlank()) return
        if (fromUnlock) {
            unlockedAtMs = System.currentTimeMillis()
            if (authStartedAtMs > 0L) {
                Log.i("LeashTiming", "auth_ms=${unlockedAtMs - authStartedAtMs}")
            }
        }
        viewModelScope.launch {
            val hadCached = cfg.cachedTelemetry != null
            _uiState.update {
                it.copy(
                    dataMode = if (it.dataMode == ScreenDataMode.Online) ScreenDataMode.Online else ScreenDataMode.Loading,
                    isCachedData = hadCached && it.dataMode != ScreenDataMode.Online,
                )
            }

            // Await any in-flight prewarm race started while the fingerprint prompt was visible.
            val resolveStart = System.currentTimeMillis()
            prewarmInFlight?.join()
            val endpoint = prewarmedEndpoint?.also { prewarmedEndpoint = null } ?: run {
                val pinned = PinnedTlsClient.build(cfg.certFingerprint)
                ConnectionManager.raceResolve(
                    localAddress = cfg.localAddress,
                    remoteUrl = cfg.tailscaleAddress,
                    pinnedClient = pinned,
                    discoverLocal = {
                        MdnsDiscovery.discoverFirst(
                            context = getApplication(),
                            expectedFingerprint = cfg.certFingerprint,
                        )
                    },
                    upgradeScope = viewModelScope,
                    onLocalUpgrade = { localEp ->
                        handleLocalUpgrade(localEp, cfg)
                    },
                )
            }
            Log.i(
                "LeashTiming",
                "endpoint_ready type=${endpoint?.type?.name ?: "none"} wait_ms=${System.currentTimeMillis() - resolveStart}",
            )

            if (endpoint == null) {
                activeClient = null
                _uiState.update {
                    it.copy(
                        dataMode = ScreenDataMode.Offline,
                        isCachedData = cfg.cachedTelemetry != null,
                        cachedAtLabel = cfg.cachedTelemetry?.let { c -> formatCachedLabel(c.cachedAtUnix) },
                        lastFeedbackMessage = "Laptop offline",
                        laptop = it.laptop.copy(
                            name = cfg.laptopName.ifBlank { "Laptop" },
                            isOnline = false,
                            localAddress = cfg.localAddress,
                            tailscaleAddress = cfg.tailscaleAddress,
                        ),
                    )
                }
                scheduleAutoReconnect(cfg)
                return@launch
            }

            val result = withContext(Dispatchers.IO) {
                val deviceId = cfg.deviceId.ifBlank { prefs.getOrCreateDeviceId() }
                val api = LaptopApiClient(endpoint.baseUrl, deviceId, endpoint.client)
                val s0 = System.currentTimeMillis()
                val statusRes = api.getStatus()
                Log.i("LeashTiming", "status_fetch_ms=${System.currentTimeMillis() - s0} type=${endpoint.type.name}")
                Triple(api, endpoint, statusRes)
            }

            val (api, resolvedEp, statusResult) = result
            statusResult
                .onSuccess { json ->
                    activeClient = api
                    applyStatusJson(json, resolvedEp.type, cfg)
                    if (unlockedAtMs > 0L) {
                        Log.i(
                            "LeashTiming",
                            "first_data_after_unlock_ms=${System.currentTimeMillis() - unlockedAtMs} via=${resolvedEp.type.name}",
                        )
                        unlockedAtMs = 0L
                    }
                    startLiveWebSocket(api)
                    flushPendingDeletes()
                    refreshPhotos(silent = true)
                    refreshActivity()
                }
                .onFailure { err ->
                    Log.w("LeashTiming", "status_fetch_err=${err.javaClass.simpleName}:${err.message}")
                    activeClient = null
                    if (isKeystoreAuthExpired(err)) {
                        _uiState.update { it.copy(needsBiometricReauth = true) }
                    } else {
                        _uiState.update {
                            it.copy(
                                dataMode = ScreenDataMode.Offline,
                                isCachedData = cfg.cachedTelemetry != null,
                                lastFeedbackMessage = err.message,
                                laptop = it.laptop.copy(
                                    name = cfg.laptopName.ifBlank { "Laptop" },
                                    isOnline = false,
                                    connectionType = resolvedEp.type,
                                    localAddress = cfg.localAddress,
                                    tailscaleAddress = cfg.tailscaleAddress,
                                ),
                            )
                        }
                        scheduleAutoReconnect(cfg)
                    }
                }
        }
    }

    private fun handleLocalUpgrade(
        localEp: com.laptopcontrol.app.network.ResolvedEndpoint,
        cfg: PairingConfig,
    ) {
        if (_uiState.value.laptop.connectionType == ConnectionType.Local && activeClient != null) {
            return
        }
        viewModelScope.launch {
            val deviceId = withContext(Dispatchers.IO) { cfg.deviceId.ifBlank { prefs.getOrCreateDeviceId() } }
            val localApi = LaptopApiClient(localEp.baseUrl, deviceId, localEp.client)
            val statusRes = withContext(Dispatchers.IO) { localApi.getStatus() }
            statusRes.onSuccess { json ->
                liveSocket?.close(1000, "Upgraded to Local Wi-Fi")
                activeClient = localApi
                applyStatusJson(json, ConnectionType.Local, cfg)
                startLiveWebSocket(localApi)
                Log.i("LeashTiming", "upgraded_to_local url=${localEp.baseUrl}")
            }
        }
    }

    private var reconnectJob: kotlinx.coroutines.Job? = null
    private fun scheduleAutoReconnect(cfg: PairingConfig) {
        if (reconnectJob?.isActive == true) return
        reconnectJob = viewModelScope.launch {
            val delays = longArrayOf(1_000L, 2_000L, 5_000L, 10_000L)
            var attempt = 0
            while (activeClient == null && _config.value?.isPaired == true) {
                val d = delays[attempt.coerceAtMost(delays.lastIndex)]
                attempt++
                delay(d)
                if (activeClient != null || _config.value?.isPaired != true) return@launch
                val pinned = PinnedTlsClient.build(cfg.certFingerprint)
                val found = ConnectionManager.raceResolve(
                    localAddress = cfg.localAddress,
                    remoteUrl = cfg.tailscaleAddress,
                    pinnedClient = pinned,
                    discoverLocal = {
                        MdnsDiscovery.discoverFirst(
                            context = getApplication(),
                            expectedFingerprint = cfg.certFingerprint,
                        )
                    },
                )
                if (found != null) {
                    prewarmedEndpoint = found
                    connectLive(cfg, fromUnlock = false)
                    return@launch
                }
            }
        }
    }

    fun pairWithQr(
        rawQr: String,
        onResult: (Result<String>) -> Unit,
    ) {
        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) {
                runCatching {
                    val payload = QrPayloadParser.parse(rawQr)
                        ?: error("Invalid Leash pairing QR code")
                    DeviceKeyManager.ensureKeyExists()
                    val pubKey = DeviceKeyManager.publicKeySpkiBase64()
                    val deviceId = prefs.getOrCreateDeviceId()
                    val pinned = PinnedTlsClient.build(payload.fingerprintSha256)
                    val relayUrl = payload.relayUrl.orEmpty()
                    val endpoint = ConnectionManager.resolveForPairing(
                        localAddress = "",
                        remoteUrl = relayUrl,
                        pinnedClient = pinned,
                        discoverLocal = {
                            MdnsDiscovery.discoverFirst(
                                context = getApplication(),
                                expectedFingerprint = payload.fingerprintSha256,
                            )
                        },
                    ) ?: error("Could not reach your laptop on Wi-Fi or Cloudflare relay.")
                    val discoveredLocal = if (endpoint.type == ConnectionType.Local) {
                        endpoint.baseUrl.removePrefix("https://").trimEnd('/')
                    } else {
                        null
                    }

                    val manufacturer = Build.MANUFACTURER.orEmpty().replaceFirstChar {
                        if (it.isLowerCase()) it.titlecase(Locale.getDefault()) else it.toString()
                    }
                    val modelRaw = Build.MODEL.orEmpty().ifBlank { "Android" }
                    val deviceModel = if (modelRaw.startsWith(manufacturer, ignoreCase = true)) {
                        modelRaw
                    } else {
                        "$manufacturer $modelRaw".trim()
                    }

                    val api = LaptopApiClient(endpoint.baseUrl, deviceId, endpoint.client)
                    api.pair(
                        token = payload.token,
                        deviceName = modelRaw,
                        deviceModel = deviceModel,
                        publicKeySpkiB64 = pubKey,
                    ).getOrThrow()

                    val resolvedLocal = discoveredLocal.orEmpty()
                    prefs.savePairing(
                        laptopName = payload.host,
                        certFingerprint = payload.fingerprintSha256,
                        localAddress = resolvedLocal,
                        tailscaleAddress = relayUrl,
                    )
                    activeClient = api
                    val savedCfg = PairingConfig(
                        deviceId = deviceId,
                        isPaired = true,
                        laptopName = payload.host,
                        certFingerprint = payload.fingerprintSha256,
                        localAddress = resolvedLocal,
                        tailscaleAddress = relayUrl,
                        notificationsEnabled = _config.value?.notificationsEnabled ?: true,
                        wrongPasswordAlertsEnabled = _config.value?.wrongPasswordAlertsEnabled ?: true,
                        photoRetentionDays = _config.value?.photoRetentionDays ?: 14,
                        cachedTelemetry = null,
                        pendingDeletePhotoIds = emptySet(),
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

    fun sendPowerAction(action: PowerAction, delaySeconds: Int = 0, onFeedback: (String) -> Unit) {
        val api = activeClient
        if (api == null) {
            setPowerFeedback(action, ActionStatus.Failed, "Laptop is offline")
            onFeedback("Laptop is offline")
            return
        }
        // Prevent double submission while already sending.
        if (_uiState.value.powerFeedback[action]?.status == ActionStatus.Sending) return

        setPowerFeedback(action, ActionStatus.Sending, null)
        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) { api.postPower(action.name.lowercase(), delaySeconds) }
            res.onSuccess {
                setPowerFeedback(action, ActionStatus.Done, null)
                val entry = ActivityLogEntry(
                    id = "log-${System.currentTimeMillis()}",
                    title = "${action.verb} sent",
                    detail = if (delaySeconds > 0) "Scheduled in ${delaySeconds / 60} min" else "Sent to laptop",
                    timestamp = timeFormat.format(Date()),
                )
                _uiState.update {
                    it.copy(
                        timedPower = if (delaySeconds > 0) TimedPowerState(action, delaySeconds) else it.timedPower,
                        activityLog = (listOf(entry) + it.activityLog).take(20),
                    )
                }
                onFeedback(
                    if (delaySeconds > 0) "${action.title} scheduled in ${delaySeconds / 60} min"
                    else "${action.verb} sent",
                )
                viewModelScope.launch {
                    delay(3000)
                    if (_uiState.value.powerFeedback[action]?.status == ActionStatus.Done) {
                        setPowerFeedback(action, ActionStatus.Idle, null)
                    }
                }
            }.onFailure { err ->
                setPowerFeedback(action, ActionStatus.Failed, err.message ?: "Command failed")
                onFeedback("Power command failed: ${err.message}")
            }
        }
    }

    private fun setPowerFeedback(action: PowerAction, status: ActionStatus, error: String?) {
        _uiState.update { state ->
            state.copy(
                powerFeedback = state.powerFeedback + (action to PowerActionFeedback(status, error)),
            )
        }
    }

    fun cancelTimedPower(onFeedback: (String) -> Unit) {
        val api = activeClient
        if (api == null) {
            onFeedback("Laptop is offline")
            return
        }
        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) { api.cancelTimedPower() }
            res.onSuccess {
                _uiState.update { it.copy(timedPower = null) }
                onFeedback("Timed power action cancelled")
            }.onFailure { err ->
                onFeedback("Cancel failed: ${err.message}")
            }
        }
    }

    fun takePhoto(onFeedback: (String) -> Unit) {
        val api = activeClient
        if (api == null) {
            _uiState.update { it.copy(lastCaptureError = "Laptop is offline. Reconnect to take a photo.") }
            onFeedback("Laptop is offline")
            return
        }
        if (_uiState.value.isCapturingPhoto) return

        _uiState.update {
            it.copy(
                isCapturingPhoto = true,
                captureProgressMessage = "Capturing photo on laptop (notice shown)…",
                lastCaptureError = null,
            )
        }
        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) { api.takePhoto() }
            _uiState.update { it.copy(isCapturingPhoto = false, captureProgressMessage = null) }
            res.onSuccess {
                refreshPhotos()
                onFeedback("Photo captured and encrypted on laptop")
            }.onFailure { err ->
                val msg = err.message ?: "Camera capture failed"
                _uiState.update { it.copy(lastCaptureError = msg) }
                onFeedback(msg)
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

    fun refreshPhotos(silent: Boolean = false) {
        val api = activeClient ?: return
        if (!silent) {
            _uiState.update { it.copy(isLoadingPhotos = true, photosError = null) }
        }
        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) { api.listPhotos() }
            res.onSuccess { json ->
                val pending = _uiState.value.pendingDeleteIds
                val arr = JSONObject(json).optJSONArray("photos")
                val items = buildList {
                    if (arr != null) {
                        for (i in 0 until arr.length()) {
                            val obj = arr.getJSONObject(i)
                            val id = obj.optString("id")
                            val source = if (obj.optString("source") == "wrong_password") {
                                PhotoSource.WrongPassword
                            } else {
                                PhotoSource.Manual
                            }
                            val created = obj.optLong("created_at_unix", 0L)
                            val tsLabel = if (created > 0L) dateTimeFormat.format(Date(created * 1000L)) else "Unknown"
                            val rel = if (created > 0L) timeFormat.format(Date(created * 1000L)) else "Unknown"
                            val kb = (obj.optInt("size_bytes", 0) / 1024).coerceAtLeast(1)
                            add(
                                CapturedPhoto(
                                    id = id,
                                    timestampLabel = tsLabel,
                                    relativeTime = rel,
                                    source = source,
                                    cameraStatusNote = obj.optString("note"),
                                    sizeLabel = "$kb KB",
                                    createdAtUnix = created,
                                    pendingDelete = id in pending,
                                ),
                            )
                        }
                    }
                }
                _uiState.update {
                    it.copy(
                        photos = items,
                        isLoadingPhotos = false,
                        photosError = null,
                    )
                }
            }.onFailure { err ->
                if (!silent) {
                    _uiState.update {
                        it.copy(
                            isLoadingPhotos = false,
                            photosError = err.message ?: "Could not load photos",
                        )
                    }
                }
            }
        }
    }

    fun deletePhotos(ids: List<String>, onFeedback: (String) -> Unit) {
        if (ids.isEmpty()) return
        val api = activeClient
        if (api == null) {
            val idSet = ids.toSet()
            viewModelScope.launch {
                prefs.addPendingDeleteIds(idSet)
                _uiState.update { state ->
                    val merged = state.pendingDeleteIds + idSet
                    state.copy(
                        pendingDeleteIds = merged,
                        photos = state.photos.map { if (it.id in idSet) it.copy(pendingDelete = true) else it },
                    )
                }
                onFeedback(
                    if (ids.size == 1) "Offline — marked as Pending delete"
                    else "Offline — ${ids.size} photos marked Pending delete",
                )
            }
            return
        }

        viewModelScope.launch {
            val deleted = mutableSetOf<String>()
            val pending = mutableSetOf<String>()
            withContext(Dispatchers.IO) {
                for (id in ids) {
                    val ok = api.deletePhoto(id).isSuccess
                    if (ok) deleted.add(id) else pending.add(id)
                }
            }
            if (pending.isNotEmpty()) {
                prefs.addPendingDeleteIds(pending)
            }
            if (deleted.isNotEmpty()) {
                prefs.removePendingDeleteIds(deleted)
            }
            _photoBitmaps.update { it - deleted }
            _uiState.update { state ->
                val updatedPending = (state.pendingDeleteIds - deleted) + pending
                state.copy(
                    pendingDeleteIds = updatedPending,
                    photos = state.photos
                        .filterNot { it.id in deleted }
                        .map { if (it.id in pending) it.copy(pendingDelete = true) else it },
                )
            }
            when {
                pending.isEmpty() -> onFeedback(
                    if (deleted.size == 1) "Photo permanently deleted"
                    else "${deleted.size} photos permanently deleted",
                )
                deleted.isEmpty() -> onFeedback("Offline or unreachable — marked as Pending delete")
                else -> onFeedback("Deleted ${deleted.size}; ${pending.size} pending delete")
            }
        }
    }

    private fun flushPendingDeletes() {
        val api = activeClient ?: return
        val ids = _uiState.value.pendingDeleteIds.toList()
        if (ids.isEmpty()) return
        viewModelScope.launch {
            val removed = mutableSetOf<String>()
            withContext(Dispatchers.IO) {
                for (id in ids) {
                    if (api.deletePhoto(id).isSuccess) {
                        removed.add(id)
                    }
                }
            }
            if (removed.isNotEmpty()) {
                prefs.removePendingDeleteIds(removed)
                _photoBitmaps.update { it - removed }
                _uiState.update { state ->
                    state.copy(
                        pendingDeleteIds = state.pendingDeleteIds - removed,
                        photos = state.photos.filterNot { it.id in removed },
                    )
                }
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
            onFeedback("Laptop is offline")
            return
        }
        viewModelScope.launch {
            val res = withContext(Dispatchers.IO) {
                runCatching {
                    val bytes = api.downloadPhoto(photo.id).getOrThrow()
                    val resolver = getApplication<Application>().contentResolver
                    val values = ContentValues().apply {
                        put(MediaStore.Images.Media.DISPLAY_NAME, "Leash_${photo.id}.jpg")
                        put(MediaStore.Images.Media.MIME_TYPE, "image/jpeg")
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                            put(MediaStore.Images.Media.RELATIVE_PATH, "Pictures/Leash")
                            put(MediaStore.Images.Media.IS_PENDING, 1)
                        }
                    }
                    val uri = resolver.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, values)
                        ?: error("Could not create gallery entry")
                    resolver.openOutputStream(uri)?.use { out -> out.write(bytes) }
                        ?: error("Could not save image bytes")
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
                onFeedback("Saved to Pictures/Leash")
            }.onFailure { err ->
                onFeedback("Save failed: ${err.message}")
            }
        }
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

    fun setHistoryRange(range: HistoryRange) {
        _uiState.update { it.copy(selectedRange = range, liveHistory = sliceHistory(range)) }
    }

    fun setPhotoFilter(filter: PhotoFilter) {
        _uiState.update { it.copy(photoFilter = filter) }
    }

    private fun startLiveWebSocket(api: LaptopApiClient) {
        liveSocket?.close(1000, "Reconnect")
        liveSocket = api.openLiveWebSocket(
            onSampleJson = { text -> applyTelemetrySampleJson(text) },
            onClosedOrFailed = { reason ->
                Log.w("LeashTiming", "ws_closed reason=$reason")
                if (activeClient === api) {
                    // Verify whether signed HTTP still works before flipping the dashboard Offline.
                    viewModelScope.launch {
                        val cfg = _config.value
                        val alive = withContext(Dispatchers.IO) { api.getStatus() }
                        if (activeClient !== api) return@launch
                        alive.onSuccess { json ->
                            if (cfg != null) {
                                applyStatusJson(json, _uiState.value.laptop.connectionType, cfg)
                            }
                            delay(2_000)
                            if (activeClient === api) {
                                startLiveWebSocket(api)
                            }
                        }.onFailure { err ->
                            Log.w("LeashTiming", "ws_verify_failed=${err.javaClass.simpleName}:${err.message}")
                            activeClient = null
                            _uiState.update {
                                it.copy(
                                    dataMode = ScreenDataMode.Offline,
                                    isCachedData = cfg?.cachedTelemetry != null,
                                    cachedAtLabel = cfg?.cachedTelemetry?.let { c -> formatCachedLabel(c.cachedAtUnix) },
                                    laptop = it.laptop.copy(isOnline = false),
                                )
                            }
                            if (cfg != null && cfg.isPaired && cfg.certFingerprint.isNotBlank()) {
                                scheduleAutoReconnect(cfg)
                            }
                        }
                    }
                }
            },
        )
    }

    private fun persistTelemetryDebounced(
        cpu: Float,
        ram: Float,
        ramUsed: Float,
        ramTotal: Float,
        battery: Int,
        charging: Boolean,
        temp: Float?,
        uptime: String,
    ) {
        val nowMs = System.currentTimeMillis()
        if (nowMs - lastCachePersistMs < 5_000L) return
        lastCachePersistMs = nowMs
        val sample = CachedTelemetry(
            cpuPercent = cpu,
            ramPercent = ram,
            ramUsedGb = ramUsed,
            ramTotalGb = ramTotal,
            batteryPercent = battery,
            isCharging = charging,
            temperatureCelsius = temp,
            uptimeLabel = uptime,
            cachedAtUnix = nowMs / 1000L,
        )
        viewModelScope.launch { prefs.saveCachedTelemetry(sample) }
    }

    private fun applyStatusJson(
        rawJson: String,
        connectionType: ConnectionType,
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
        val uptimeLabel = formatUptime(obj.optLong("uptime_seconds", 0L))
        val scheduledObj = obj.optJSONObject("scheduled_power")
        val timed = scheduledObj?.let { s ->
            val act = runCatching {
                PowerAction.valueOf(s.optString("action").replaceFirstChar(Char::uppercase))
            }.getOrNull()
            val rem = (s.optLong("execute_at_unix", 0L) - System.currentTimeMillis() / 1000L).toInt().coerceAtLeast(0)
            act?.let { TimedPowerState(it, rem) }
        }
        val cpu = telemetry?.optDouble("cpu_percent", 0.0)?.toFloat() ?: 0f
        val ram = telemetry?.optDouble("ram_percent", 0.0)?.toFloat() ?: 0f
        val ramUsed = telemetry?.optDouble("ram_used_gb", 0.0)?.toFloat() ?: 0f
        val ramTotal = telemetry?.optDouble("ram_total_gb", 0.0)?.toFloat() ?: 0f
        val batPct = battery?.optInt("percent", 0) ?: 0
        val charging = battery?.optBoolean("is_charging", false) ?: false

        persistTelemetryDebounced(cpu, ram, ramUsed, ramTotal, batPct, charging, temp, uptimeLabel)

        _uiState.update { current ->
            current.copy(
                dataMode = ScreenDataMode.Online,
                isLivePaired = true,
                isCachedData = false,
                cachedAtLabel = null,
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
                    cpuPercent = cpu,
                    ramPercent = ram,
                    ramUsedGb = ramUsed,
                    ramTotalGb = ramTotal,
                    batteryPercent = batPct,
                    isCharging = charging,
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
        val ramUsed = telemetry.optDouble("ram_used_gb").toFloat()
        val ramTotal = telemetry.optDouble("ram_total_gb").toFloat()
        val batPct = battery?.optInt("percent") ?: _uiState.value.laptop.batteryPercent
        val charging = battery?.optBoolean("is_charging") ?: _uiState.value.laptop.isCharging

        synchronized(cpuRing) {
            appendCapped(cpuRing, cpu, MAX_HISTORY_SAMPLES)
            appendCapped(ramRing, ram, MAX_HISTORY_SAMPLES)
            if (temp != null) {
                appendCapped(tempRing, temp, MAX_HISTORY_SAMPLES)
            }
        }
        persistTelemetryDebounced(cpu, ram, ramUsed, ramTotal, batPct, charging, temp, uptimeLabel)

        _uiState.update { current ->
            current.copy(
                dataMode = ScreenDataMode.Online,
                isLivePaired = true,
                isCachedData = false,
                cachedAtLabel = null,
                liveHistory = sliceHistory(current.selectedRange),
                sensorTemperatureAvailable = temp != null,
                laptop = current.laptop.copy(
                    isOnline = true,
                    lastSeenLabel = "Just now",
                    uptimeLabel = uptimeLabel,
                    cpuPercent = cpu,
                    ramPercent = ram,
                    ramUsedGb = ramUsed,
                    ramTotalGb = ramTotal,
                    batteryPercent = batPct,
                    isCharging = charging,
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

    private fun sliceHistory(range: HistoryRange): MetricSeries? {
        val sampleCount = when (range) {
            HistoryRange.OneMin -> 30
            HistoryRange.FiveMin -> 150
            HistoryRange.FifteenMin -> MAX_HISTORY_SAMPLES
        }
        return synchronized(cpuRing) {
            if (cpuRing.size < 2) return@synchronized null
            MetricSeries(
                cpu = cpuRing.takeLast(sampleCount),
                ram = ramRing.takeLast(sampleCount),
                temperature = tempRing.takeLast(sampleCount),
            )
        }
    }

    private fun formatCachedLabel(epochSeconds: Long): String {
        return "Cached · ${dateTimeFormat.format(Date(epochSeconds * 1000L))}"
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
