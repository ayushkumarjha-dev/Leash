package com.laptopcontrol.app.data

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.longPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.laptopcontrol.app.security.PrefsCrypto
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map
import org.json.JSONObject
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
    val roomId: String,
    val laptopE2eePubKey: String,
    val telemetryKey: String,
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
        val ROOM_ID = stringPreferencesKey("room_id")
        val LAPTOP_E2EE_PUB_KEY = stringPreferencesKey("laptop_e2ee_pub_key")
        val TELEMETRY_KEY = stringPreferencesKey("telemetry_key")
        val NOTIFICATIONS_ENABLED = booleanPreferencesKey("notifications_enabled")
        val CACHED_TELEMETRY_ENC = stringPreferencesKey("cached_telemetry_enc")
        val PENDING_DELETE_IDS_ENC = stringPreferencesKey("pending_delete_ids_enc")
        val LAST_STOPPED_ELAPSED_MS = longPreferencesKey("last_stopped_elapsed_ms")
    }

    val configFlow: Flow<PairingConfig> = context.dataStore.data.map { prefs ->
        val deviceId = dec(prefs, Keys.DEVICE_ID)
        val cachedJson = dec(prefs, Keys.CACHED_TELEMETRY_ENC)
        val cached = decodeCachedTelemetry(cachedJson)
        val pendingJoined = dec(prefs, Keys.PENDING_DELETE_IDS_ENC)
        val pendingIds = if (pendingJoined.isBlank()) {
            emptySet()
        } else {
            pendingJoined.split(',').filter { it.isNotBlank() }.toSet()
        }

        PairingConfig(
            deviceId = deviceId,
            isPaired = prefs[Keys.IS_PAIRED] ?: false,
            laptopName = dec(prefs, Keys.LAPTOP_NAME),
            certFingerprint = dec(prefs, Keys.CERT_FINGERPRINT),
            localAddress = dec(prefs, Keys.LOCAL_ADDRESS),
            tailscaleAddress = dec(prefs, Keys.TAILSCALE_ADDRESS),
            roomId = dec(prefs, Keys.ROOM_ID),
            laptopE2eePubKey = dec(prefs, Keys.LAPTOP_E2EE_PUB_KEY),
            telemetryKey = dec(prefs, Keys.TELEMETRY_KEY),
            notificationsEnabled = prefs[Keys.NOTIFICATIONS_ENABLED] ?: true,
            wrongPasswordAlertsEnabled = true,
            photoRetentionDays = 14,
            cachedTelemetry = cached,
            pendingDeletePhotoIds = pendingIds,
        )
    }

    suspend fun getOrCreateDeviceId(): String {
        var id = ""
        context.dataStore.edit { prefs ->
            val existing = dec(prefs, Keys.DEVICE_ID)
            if (existing.isBlank()) {
                id = UUID.randomUUID().toString()
                enc(prefs, Keys.DEVICE_ID, id)
            } else {
                id = existing
                if (!PrefsCrypto.isEncrypted(prefs[Keys.DEVICE_ID].orEmpty())) {
                    enc(prefs, Keys.DEVICE_ID, existing)
                }
            }
        }
        return id
    }

    suspend fun savePairing(
        laptopName: String,
        certFingerprint: String,
        localAddress: String,
        tailscaleAddress: String,
        roomId: String = "",
        laptopE2eePubKey: String = "",
        telemetryKey: String = "",
    ) {
        context.dataStore.edit { prefs ->
            prefs[Keys.IS_PAIRED] = true
            enc(prefs, Keys.LAPTOP_NAME, laptopName)
            enc(prefs, Keys.CERT_FINGERPRINT, certFingerprint)
            enc(prefs, Keys.LOCAL_ADDRESS, localAddress)
            enc(prefs, Keys.TAILSCALE_ADDRESS, tailscaleAddress)
            enc(prefs, Keys.ROOM_ID, roomId)
            enc(prefs, Keys.LAPTOP_E2EE_PUB_KEY, laptopE2eePubKey)
            enc(prefs, Keys.TELEMETRY_KEY, telemetryKey)
        }
    }

    suspend fun saveTelemetryKey(telemetryKey: String) {
        if (telemetryKey.isBlank()) return
        context.dataStore.edit { prefs ->
            enc(prefs, Keys.TELEMETRY_KEY, telemetryKey)
        }
    }

    suspend fun saveCachedTelemetry(telemetry: CachedTelemetry) {
        val encoded = encodeCachedTelemetry(telemetry)
        context.dataStore.edit { prefs ->
            enc(prefs, Keys.CACHED_TELEMETRY_ENC, encoded)
        }
    }

    suspend fun addPendingDeleteIds(ids: Set<String>) {
        if (ids.isEmpty()) return
        context.dataStore.edit { prefs ->
            val existing = dec(prefs, Keys.PENDING_DELETE_IDS_ENC)
                .split(',')
                .filter { it.isNotBlank() }
                .toSet()
            enc(prefs, Keys.PENDING_DELETE_IDS_ENC, (existing + ids).joinToString(","))
        }
    }

    suspend fun removePendingDeleteIds(ids: Set<String>) {
        if (ids.isEmpty()) return
        context.dataStore.edit { prefs ->
            val existing = dec(prefs, Keys.PENDING_DELETE_IDS_ENC)
                .split(',')
                .filter { it.isNotBlank() }
                .toSet()
            val updated = existing - ids
            if (updated.isEmpty()) {
                prefs.remove(Keys.PENDING_DELETE_IDS_ENC)
            } else {
                enc(prefs, Keys.PENDING_DELETE_IDS_ENC, updated.joinToString(","))
            }
        }
    }

    suspend fun saveLastStoppedElapsedMs(elapsedMs: Long) {
        context.dataStore.edit { prefs ->
            prefs[Keys.LAST_STOPPED_ELAPSED_MS] = elapsedMs
        }
    }

    suspend fun getLastStoppedElapsedMs(): Long {
        var value = 0L
        context.dataStore.edit { prefs ->
            value = prefs[Keys.LAST_STOPPED_ELAPSED_MS] ?: 0L
        }
        return value
    }

    suspend fun clearLastStoppedElapsedMs() {
        context.dataStore.edit { prefs ->
            prefs.remove(Keys.LAST_STOPPED_ELAPSED_MS)
        }
    }

    suspend fun clearPairing() {
        context.dataStore.edit { prefs ->
            prefs.clear()
            prefs[Keys.IS_PAIRED] = false
        }
    }

    suspend fun setNotificationsEnabled(enabled: Boolean) {
        context.dataStore.edit { it[Keys.NOTIFICATIONS_ENABLED] = enabled }
    }

    private fun dec(prefs: Preferences, key: Preferences.Key<String>): String =
        PrefsCrypto.decrypt(key.name, prefs[key].orEmpty())

    private fun enc(
        prefs: androidx.datastore.preferences.core.MutablePreferences,
        key: Preferences.Key<String>,
        value: String,
    ) {
        if (value.isEmpty()) {
            prefs.remove(key)
        } else {
            prefs[key] = PrefsCrypto.encrypt(key.name, value)
        }
    }

    private fun encodeCachedTelemetry(t: CachedTelemetry): String =
        JSONObject()
            .put("cpu", t.cpuPercent.toDouble())
            .put("ram", t.ramPercent.toDouble())
            .put("ramUsed", t.ramUsedGb.toDouble())
            .put("ramTotal", t.ramTotalGb.toDouble())
            .put("bat", t.batteryPercent)
            .put("chg", t.isCharging)
            .put("tempAvail", t.temperatureCelsius != null)
            .put("temp", t.temperatureCelsius?.toDouble() ?: 0.0)
            .put("uptime", t.uptimeLabel)
            .put("at", t.cachedAtUnix)
            .toString()

    private fun decodeCachedTelemetry(raw: String): CachedTelemetry? {
        if (raw.isBlank()) return null
        return runCatching {
            val obj = JSONObject(raw)
            val at = obj.optLong("at", 0L)
            if (at <= 0L) return@runCatching null
            val tempAvail = obj.optBoolean("tempAvail", false)
            CachedTelemetry(
                cpuPercent = obj.optDouble("cpu", 0.0).toFloat(),
                ramPercent = obj.optDouble("ram", 0.0).toFloat(),
                ramUsedGb = obj.optDouble("ramUsed", 0.0).toFloat(),
                ramTotalGb = obj.optDouble("ramTotal", 0.0).toFloat(),
                batteryPercent = obj.optInt("bat", 0),
                isCharging = obj.optBoolean("chg", false),
                temperatureCelsius = if (tempAvail) obj.optDouble("temp", 0.0).toFloat() else null,
                uptimeLabel = obj.optString("uptime", "—"),
                cachedAtUnix = at,
            )
        }.getOrNull()
    }
}
