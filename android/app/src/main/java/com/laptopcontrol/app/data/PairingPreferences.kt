package com.laptopcontrol.app.data

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.intPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.laptopcontrol.app.ui.theme.ThemeMode
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import java.util.UUID

private val Context.dataStore: DataStore<Preferences> by preferencesDataStore(name = "laptopcontrol_prefs")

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
    }

    val configFlow: Flow<PairingConfig> = context.dataStore.data.map { prefs ->
        val deviceId = prefs[Keys.DEVICE_ID] ?: ""
        val theme = prefs[Keys.THEME_MODE]?.let {
            runCatching { ThemeMode.valueOf(it) }.getOrNull()
        } ?: ThemeMode.Dark
        PairingConfig(
            deviceId = deviceId,
            isPaired = prefs[Keys.IS_PAIRED] ?: false,
            laptopName = prefs[Keys.LAPTOP_NAME] ?: "StudioBook-16",
            certFingerprint = prefs[Keys.CERT_FINGERPRINT] ?: "",
            localAddress = prefs[Keys.LOCAL_ADDRESS] ?: "192.168.1.42:8443",
            tailscaleAddress = prefs[Keys.TAILSCALE_ADDRESS] ?: "",
            themeMode = theme,
            notificationsEnabled = prefs[Keys.NOTIFICATIONS_ENABLED] ?: true,
            wrongPasswordAlertsEnabled = prefs[Keys.WRONG_PW_ALERTS] ?: true,
            photoRetentionDays = prefs[Keys.PHOTO_RETENTION_DAYS] ?: 14,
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

    suspend fun clearPairing() {
        context.dataStore.edit { prefs ->
            prefs[Keys.IS_PAIRED] = false
            prefs[Keys.CERT_FINGERPRINT] = ""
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
