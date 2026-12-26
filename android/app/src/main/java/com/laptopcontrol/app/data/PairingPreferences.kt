package com.laptopcontrol.app.data

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.floatPreferencesKey
import androidx.datastore.preferences.core.intPreferencesKey
import androidx.datastore.preferences.core.longPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.core.stringSetPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.laptopcontrol.app.ui.theme.ThemeMode
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import java.util.UUID

private val Context.dataStore: DataStore<Preferences> by preferencesDataStore(name = "laptopcontrol_prefs")

data class CachedTelemetry(
    val cpuPercent: Float,
    val ramPercent: Float,
    val ramUsedGb: Float,
    val ramTotalGb: Float,
    val batteryPercent: Int,
    val isCharging: Boolean,
    val temperatureCelsius: Float?,
    val uptimeLabel: String,
    val cachedAtUnix: Long,
)

data class PairingConfig(
    val deviceId: String,
    val isPaired: Boolean,
    val laptopName: String,
    val certFingerprint: String,
    val localAddress: String,
    val tailscaleAddress: String,
    val themeMode: ThemeMode,
    val notificationsEnabled: Boolean,
    val wrongPasswordAlertsEnabled: Boolean,
    val photoRetentionDays: Int,
    val cachedTelemetry: CachedTelemetry?,
    val pendingDeletePhotoIds: Set<String>,
)

class PairingPreferences(private val context: Context) {
    private object Keys {
        val DEVICE_ID = stringPreferencesKey("device_id")
        val IS_PAIRED = booleanPreferencesKey("is_paired")
        val LAPTOP_NAME = stringPreferencesKey("laptop_name")
        val CERT_FINGERPRINT = stringPreferencesKey("cert_fingerprint")
        val LOCAL_ADDRESS = stringPreferencesKey("local_address")
        val TAILSCALE_ADDRESS = stringPreferencesKey("tailscale_address")
        val THEME_MODE = stringPreferencesKey("theme_mode")
        val NOTIFICATIONS_ENABLED = booleanPreferencesKey("notifications_enabled")
        val WRONG_PW_ALERTS = booleanPreferencesKey("wrong_pw_alerts")
        val PHOTO_RETENTION_DAYS = intPreferencesKey("photo_retention_days")

        val CACHED_AT_UNIX = longPreferencesKey("cached_at_unix")
        val CACHED_CPU = floatPreferencesKey("cached_cpu")
        val CACHED_RAM = floatPreferencesKey("cached_ram")
        val CACHED_RAM_USED = floatPreferencesKey("cached_ram_used")
        val CACHED_RAM_TOTAL = floatPreferencesKey("cached_ram_total")
        val CACHED_BATTERY = intPreferencesKey("cached_battery")
        val CACHED_CHARGING = booleanPreferencesKey("cached_charging")
        val CACHED_TEMP_AVAILABLE = booleanPreferencesKey("cached_temp_available")
        val CACHED_TEMP = floatPreferencesKey("cached_temp")
        val CACHED_UPTIME = stringPreferencesKey("cached_uptime")

        val PENDING_DELETE_IDS = stringSetPreferencesKey("pending_delete_photo_ids")
    }

    val configFlow: Flow<PairingConfig> = context.dataStore.data.map { prefs ->
        val deviceId = prefs[Keys.DEVICE_ID] ?: ""
        val theme = prefs[Keys.THEME_MODE]?.let {
            runCatching { ThemeMode.valueOf(it) }.getOrNull()
        } ?: ThemeMode.Light
        val cachedAt = prefs[Keys.CACHED_AT_UNIX] ?: 0L
        val cached = if (cachedAt > 0L) {
            val tempAvail = prefs[Keys.CACHED_TEMP_AVAILABLE] ?: false
            CachedTelemetry(
                cpuPercent = prefs[Keys.CACHED_CPU] ?: 0f,
                ramPercent = prefs[Keys.CACHED_RAM] ?: 0f,
                ramUsedGb = prefs[Keys.CACHED_RAM_USED] ?: 0f,
                ramTotalGb = prefs[Keys.CACHED_RAM_TOTAL] ?: 0f,
                batteryPercent = prefs[Keys.CACHED_BATTERY] ?: 0,
                isCharging = prefs[Keys.CACHED_CHARGING] ?: false,
                temperatureCelsius = if (tempAvail) prefs[Keys.CACHED_TEMP] else null,
                uptimeLabel = prefs[Keys.CACHED_UPTIME] ?: "—",
                cachedAtUnix = cachedAt,
            )
        } else {
            null
        }
        PairingConfig(
            deviceId = deviceId,
            isPaired = prefs[Keys.IS_PAIRED] ?: false,
            laptopName = prefs[Keys.LAPTOP_NAME] ?: "",
            certFingerprint = prefs[Keys.CERT_FINGERPRINT] ?: "",
            localAddress = prefs[Keys.LOCAL_ADDRESS] ?: "",
            tailscaleAddress = prefs[Keys.TAILSCALE_ADDRESS] ?: "",
            themeMode = theme,
            notificationsEnabled = prefs[Keys.NOTIFICATIONS_ENABLED] ?: true,
            wrongPasswordAlertsEnabled = prefs[Keys.WRONG_PW_ALERTS] ?: true,
            photoRetentionDays = prefs[Keys.PHOTO_RETENTION_DAYS] ?: 14,
            cachedTelemetry = cached,
            pendingDeletePhotoIds = prefs[Keys.PENDING_DELETE_IDS] ?: emptySet(),
        )
    }

    suspend fun getOrCreateDeviceId(): String {
        var id = ""
        context.dataStore.edit { prefs ->
            val existing = prefs[Keys.DEVICE_ID]
            if (existing.isNullOrBlank()) {
                id = UUID.randomUUID().toString()
                prefs[Keys.DEVICE_ID] = id
            } else {
                id = existing
            }
        }
        return id
    }

    suspend fun savePairing(
        laptopName: String,
        certFingerprint: String,
        localAddress: String,
        tailscaleAddress: String,
    ) {
        context.dataStore.edit { prefs ->
            prefs[Keys.IS_PAIRED] = true
            prefs[Keys.LAPTOP_NAME] = laptopName
            prefs[Keys.CERT_FINGERPRINT] = certFingerprint
            prefs[Keys.LOCAL_ADDRESS] = localAddress
            prefs[Keys.TAILSCALE_ADDRESS] = tailscaleAddress
        }
    }

    suspend fun saveCachedTelemetry(telemetry: CachedTelemetry) {
        context.dataStore.edit { prefs ->
            prefs[Keys.CACHED_AT_UNIX] = telemetry.cachedAtUnix
            prefs[Keys.CACHED_CPU] = telemetry.cpuPercent
            prefs[Keys.CACHED_RAM] = telemetry.ramPercent
            prefs[Keys.CACHED_RAM_USED] = telemetry.ramUsedGb
            prefs[Keys.CACHED_RAM_TOTAL] = telemetry.ramTotalGb
            prefs[Keys.CACHED_BATTERY] = telemetry.batteryPercent
            prefs[Keys.CACHED_CHARGING] = telemetry.isCharging
            prefs[Keys.CACHED_TEMP_AVAILABLE] = telemetry.temperatureCelsius != null
            if (telemetry.temperatureCelsius != null) {
                prefs[Keys.CACHED_TEMP] = telemetry.temperatureCelsius
            } else {
                prefs.remove(Keys.CACHED_TEMP)
            }
            prefs[Keys.CACHED_UPTIME] = telemetry.uptimeLabel
        }
    }

    suspend fun addPendingDeleteIds(ids: Set<String>) {
        if (ids.isEmpty()) return
        context.dataStore.edit { prefs ->
            val current = prefs[Keys.PENDING_DELETE_IDS] ?: emptySet()
            prefs[Keys.PENDING_DELETE_IDS] = current + ids
        }
    }

    suspend fun removePendingDeleteIds(ids: Set<String>) {
        if (ids.isEmpty()) return
        context.dataStore.edit { prefs ->
            val current = prefs[Keys.PENDING_DELETE_IDS] ?: emptySet()
            prefs[Keys.PENDING_DELETE_IDS] = current - ids
        }
    }

    suspend fun clearPairing() {
        context.dataStore.edit { prefs ->
            prefs[Keys.IS_PAIRED] = false
            prefs[Keys.CERT_FINGERPRINT] = ""
            prefs.remove(Keys.CACHED_AT_UNIX)
            prefs.remove(Keys.PENDING_DELETE_IDS)
        }
    }

    suspend fun setThemeMode(mode: ThemeMode) {
        context.dataStore.edit { it[Keys.THEME_MODE] = mode.name }
    }

    suspend fun setNotificationsEnabled(enabled: Boolean) {
        context.dataStore.edit { it[Keys.NOTIFICATIONS_ENABLED] = enabled }
    }

    suspend fun setWrongPasswordAlerts(enabled: Boolean) {
        context.dataStore.edit { it[Keys.WRONG_PW_ALERTS] = enabled }
    }

    suspend fun setPhotoRetentionDays(days: Int) {
        context.dataStore.edit { it[Keys.PHOTO_RETENTION_DAYS] = days }
    }

    suspend fun setTailscaleAddress(address: String) {
        context.dataStore.edit { it[Keys.TAILSCALE_ADDRESS] = address.trim() }
    }
}
