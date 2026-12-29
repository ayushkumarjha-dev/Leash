package com.laptopcontrol.app

import android.graphics.Color
import android.os.Bundle
import android.os.SystemClock
import android.view.WindowManager
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.mutableStateOf
import androidx.fragment.app.FragmentActivity
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.lifecycleScope
import com.laptopcontrol.app.data.PairingPreferences
import com.laptopcontrol.app.security.BiometricHelper
import com.laptopcontrol.app.security.BiometricResult
import com.laptopcontrol.app.ui.MainViewModel
import com.laptopcontrol.app.ui.model.UnlockState
import com.laptopcontrol.app.ui.navigation.LaptopControlRoot
import com.laptopcontrol.app.ui.navigation.Routes
import com.laptopcontrol.app.ui.theme.LaptopControlTheme
import kotlinx.coroutines.launch

/**
 * Extends FragmentActivity so AndroidX BiometricPrompt works cleanly.
 * - Sets FLAG_SECURE to block Recents thumbnails, screenshots, and screen recordings (`SEC-36`).
 * - Gates `start_screen` extra strictly on BuildConfig.DEBUG + route allowlist (`SEC-12`).
 * - Uses monotonic SystemClock.elapsedRealtime() persisted in both savedInstanceState and
 *   DataStore so process death, clock rollback, or reboot forces re-lock (`SEC-13`).
 * - Fails closed when no screen lock / biometric is enrolled (`SEC-14`).
 */
class MainActivity : FragmentActivity() {
    private var lastStoppedElapsedMs: Long = 0L
    private val needsRelock = mutableStateOf(false)
    private lateinit var prefs: PairingPreferences
    private lateinit var viewModel: MainViewModel

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.setFlags(
            WindowManager.LayoutParams.FLAG_SECURE,
            WindowManager.LayoutParams.FLAG_SECURE,
        )
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT),
        )

        prefs = PairingPreferences(applicationContext)
        viewModel = ViewModelProvider(this)[MainViewModel::class.java]
        lastStoppedElapsedMs = savedInstanceState?.getLong(KEY_LAST_STOPPED_ELAPSED, 0L) ?: 0L

        val startScreen = resolveDebugStartScreen(intent?.getStringExtra("start_screen"))

        setContent {
            LaptopControlTheme {
                LaptopControlRoot(
                    explicitStartScreen = startScreen,
                    needsRelock = needsRelock.value,
                    onRelockHandled = { needsRelock.value = false },
                    onOpenSecuritySettings = {
                        runCatching { startActivity(BiometricHelper.securitySettingsIntent()) }
                    },
                    onMinimizeApp = { moveTaskToBack(true) },
                    onRequestSystemBiometric = { actionTitle, onResult ->
                        if (BiometricHelper.canAuthenticate(this@MainActivity)) {
                            BiometricHelper.authenticate(
                                activity = this@MainActivity,
                                title = actionTitle,
                                subtitle = getString(R.string.unlock_subtitle),
                            ) { result ->
                                val mapped = when (result) {
                                    BiometricResult.Success -> UnlockState.Success
                                    BiometricResult.Cancelled -> UnlockState.Cancelled
                                    is BiometricResult.TemporaryLockout -> UnlockState.LockedOut
                                    is BiometricResult.PermanentLockout -> UnlockState.LockedOutPermanent
                                    BiometricResult.NotEnrolled -> UnlockState.NotEnrolled
                                    is BiometricResult.Failed -> UnlockState.Failed
                                }
                                onResult(mapped)
                            }
                        } else {
                            // Fail closed when no screen lock / biometric is enrolled.
                            onResult(UnlockState.NotEnrolled)
                        }
                    },
                    vm = viewModel,
                )
            }
        }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        if (lastStoppedElapsedMs > 0L) {
            outState.putLong(KEY_LAST_STOPPED_ELAPSED, lastStoppedElapsedMs)
        }
    }

    override fun onStop() {
        super.onStop()
        val nowElapsed = SystemClock.elapsedRealtime()
        lastStoppedElapsedMs = nowElapsed
        viewModel.onAppBackgrounded()
        lifecycleScope.launch {
            prefs.saveLastStoppedElapsedMs(nowElapsed)
        }
    }

    override fun onStart() {
        super.onStart()
        viewModel.onAppForegrounded()
        val nowElapsed = SystemClock.elapsedRealtime()
        val inMemoryStopped = lastStoppedElapsedMs
        lifecycleScope.launch {
            val persistedStopped = prefs.getLastStoppedElapsedMs()
            val stoppedAt = maxOf(inMemoryStopped, persistedStopped)
            if (shouldRelock(stoppedAt, nowElapsed, RELOCK_TIMEOUT_MS)) {
                needsRelock.value = true
                viewModel.lockSession()
            }
            if (stoppedAt > 0L) {
                prefs.clearLastStoppedElapsedMs()
            }
        }
    }

    companion object {
        const val RELOCK_TIMEOUT_MS = 60_000L
        private const val KEY_LAST_STOPPED_ELAPSED = "last_stopped_elapsed_ms"
        private val ALLOWED_DEBUG_ROUTES = setOf(
            Routes.Splash,
            Routes.Welcome,
            Routes.Unlock,
            "home",
            "performance",
            "camera",
            "settings",
        )

        internal fun resolveDebugStartScreen(extra: String?, isDebug: Boolean = BuildConfig.DEBUG): String? {
            if (!isDebug || extra.isNullOrBlank()) return null
            return extra.takeIf { it in ALLOWED_DEBUG_ROUTES }
        }

        internal fun shouldRelock(stoppedElapsedMs: Long, nowElapsedMs: Long, timeoutMs: Long): Boolean {
            if (stoppedElapsedMs <= 0L) return false
            // If monotonic clock moved backwards, the device rebooted — force re-lock.
            if (nowElapsedMs < stoppedElapsedMs) return true
            return (nowElapsedMs - stoppedElapsedMs) >= timeoutMs
        }
    }
}
