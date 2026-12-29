package com.laptopcontrol.app.ui.model

import androidx.compose.runtime.Immutable

enum class ScreenDataMode(val label: String) {
    Online("Online"),
    Loading("Loading"),
    Offline("Offline"),
    Empty("Empty"),
    Error("Error"),
}

enum class ConnectionType(val label: String) {
    Local("Local Wi-Fi"),
    Remote("Cloud relay"),
}

enum class PowerAction(
    val title: String,
    val verb: String,
    val effect: String,
    val requiresHold: Boolean,
    val unreachableWarning: Boolean,
    val isDestructive: Boolean,
) {
    Lock(
        title = "Lock",
        verb = "Lock screen",
        effect = "Locks Windows immediately. Your laptop stays reachable.",
        requiresHold = false,
        unreachableWarning = false,
        isDestructive = false,
    ),
    Sleep(
        title = "Sleep",
        verb = "Put to sleep",
        effect = "Suspends Windows to low power while keeping open apps in memory.",
        requiresHold = false,
        unreachableWarning = true,
        isDestructive = false,
    ),
    Restart(
        title = "Restart",
        verb = "Restart laptop",
        effect = "Closes all apps and reboots Windows. Unsaved work may be lost.",
        requiresHold = true,
        unreachableWarning = false,
        isDestructive = true,
    ),
    Shutdown(
        title = "Shutdown",
        verb = "Shut down laptop",
        effect = "Closes all apps and powers off the laptop completely.",
        requiresHold = true,
        unreachableWarning = true,
        isDestructive = true,
    ),
}

enum class ActionStatus {
    Idle,
    Sending,
    Done,
    Failed,
}

@Immutable
data class PowerActionFeedback(
    val status: ActionStatus = ActionStatus.Idle,
    val error: String? = null,
)

enum class HistoryRange(val label: String, val points: Int) {
    OneMin("1 min", 30),
    FiveMin("5 min", 45),
    FifteenMin("15 min", 60),
}

enum class PhotoSource(val label: String) {
    Manual("Manual"),
    WrongPassword("Wrong password"),
}

enum class PhotoFilter(val label: String) {
    All("All"),
    Manual("Manual"),
    WrongPassword("Wrong password"),
}

enum class UnlockState {
    Ready,
    Authenticating,
    Failed,
    LockedOut,
    LockedOutPermanent,
    NotEnrolled,
    Cancelled,
    Success,
}

enum class PairingStep {
    DeviceInfo,
    Scanning,
    ManualEntry,
    Fingerprint,
    Connecting,
    Success,
    Expired,
    AlreadyPaired,
    Error,
}

@Immutable
data class LaptopStatus(
    val name: String,
    val model: String,
    val isOnline: Boolean,
    val connectionType: ConnectionType,
    val lastSeenLabel: String,
    val osVersion: String,
    val uptimeLabel: String,
    val localAddress: String,
    val tailscaleAddress: String,
    val cpuPercent: Float,
    val ramPercent: Float,
    val ramUsedGb: Float,
    val ramTotalGb: Float,
    val batteryPercent: Int,
    val isCharging: Boolean,
    val temperatureCelsius: Float?,
)

@Immutable
data class TimedPowerState(
    val action: PowerAction,
    val remainingSeconds: Int,
)

@Immutable
data class MetricSeries(
    val cpu: List<Float>,
    val ram: List<Float>,
    val temperature: List<Float>,
)

@Immutable
data class CapturedPhoto(
    val id: String,
    val timestampLabel: String,
    val relativeTime: String,
    val source: PhotoSource,
    val cameraStatusNote: String,
    val sizeLabel: String,
    val createdAtUnix: Long = 0L,
    val isSaved: Boolean = false,
    val pendingDelete: Boolean = false,
)

@Immutable
data class ActivityLogEntry(
    val id: String,
    val title: String,
    val detail: String,
    val timestamp: String,
    val isAlert: Boolean = false,
)

@Immutable
data class MainUiState(
    val dataMode: ScreenDataMode = ScreenDataMode.Loading,
    val isLivePaired: Boolean = false,
    val isCachedData: Boolean = false,
    val cachedAtLabel: String? = null,
    val laptop: LaptopStatus = LaptopStatus(
        name = "Laptop",
        model = "Windows 11",
        isOnline = false,
        connectionType = ConnectionType.Local,
        lastSeenLabel = "Never",
        osVersion = "Windows 11",
        uptimeLabel = "—",
        localAddress = "",
        tailscaleAddress = "",
        cpuPercent = 0f,
        ramPercent = 0f,
        ramUsedGb = 0f,
        ramTotalGb = 0f,
        batteryPercent = 0,
        isCharging = false,
        temperatureCelsius = null,
    ),
    val liveHistory: MetricSeries? = null,
    val timedPower: TimedPowerState? = null,
    val powerFeedback: Map<PowerAction, PowerActionFeedback> = emptyMap(),
    val sensorTemperatureAvailable: Boolean = false,
    val selectedRange: HistoryRange = HistoryRange.FiveMin,
    val photoFilter: PhotoFilter = PhotoFilter.All,
    val photos: List<CapturedPhoto> = emptyList(),
    val isLoadingPhotos: Boolean = false,
    val photosError: String? = null,
    val pendingDeleteIds: Set<String> = emptySet(),
    val activityLog: List<ActivityLogEntry> = emptyList(),
    val notificationsEnabled: Boolean = true,
    val wrongPasswordAlertEnabled: Boolean = true,
    val laptopSettingsLoaded: Boolean = false,
    val photoRetentionDays: Int = 14,
    val isCapturingPhoto: Boolean = false,
    val captureProgressMessage: String? = null,
    val lastCaptureError: String? = null,
    val isPhotoSessionVerified: Boolean = false,
    val needsBiometricReauth: Boolean = false,
    val isKeyInvalidated: Boolean = false,
    val lastFeedbackMessage: String? = null,
)
