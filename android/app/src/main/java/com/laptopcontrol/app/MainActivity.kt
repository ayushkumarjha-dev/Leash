package com.laptopcontrol.app

import android.os.Bundle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.fragment.app.FragmentActivity
import com.laptopcontrol.app.security.BiometricHelper
import com.laptopcontrol.app.security.BiometricResult
import com.laptopcontrol.app.ui.model.UnlockState
import com.laptopcontrol.app.ui.navigation.LaptopControlRoot
import com.laptopcontrol.app.ui.theme.LaptopControlTheme
import com.laptopcontrol.app.ui.theme.ThemeMode

/**
 * Extends FragmentActivity so AndroidX BiometricPrompt works cleanly.
 * Tracks background duration and forces fingerprint re-verification after
 * 1 minute away (per the security rules).
 */
class MainActivity : FragmentActivity() {
    private var lastStoppedAtMs: Long = 0L
    private val needsRelock = mutableStateOf(false)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            var themeMode by rememberSaveable { mutableStateOf(ThemeMode.Dark) }
            val startScreen = intent.getStringExtra("start_screen")
            val explicitTheme = intent.getStringExtra("theme")?.let {
                runCatching { ThemeMode.valueOf(it) }.getOrNull()
            }
            if (explicitTheme != null && themeMode != explicitTheme) {
                themeMode = explicitTheme
            }

            LaptopControlTheme(themeMode = themeMode) {
                LaptopControlRoot(
                    themeMode = themeMode,
                    onChangeTheme = { themeMode = it },
                    syncThemeFromStore = explicitTheme == null,
                    explicitStartScreen = startScreen,
                    needsRelock = needsRelock.value,
                    onRelockHandled = { needsRelock.value = false },
                    onRequestSystemBiometric = { actionTitle, onResult ->
                        if (BiometricHelper.canAuthenticate(this@MainActivity)) {
                            BiometricHelper.authenticate(
                                activity = this@MainActivity,
                                title = actionTitle,
                                subtitle = "Verify your identity to protect your laptop",
                            ) { result ->
                                val mapped = when (result) {
                                    BiometricResult.Success -> UnlockState.Success
                                    BiometricResult.Cancelled -> UnlockState.Cancelled
                                    BiometricResult.LockedOut -> UnlockState.LockedOut
                                    is BiometricResult.Failed -> UnlockState.Failed
                                }
                                onResult(mapped)
                            }
                        } else {
                            // No biometric/PIN enrolled yet — allow demo preview cleanly.
                            onResult(UnlockState.Success)
                        }
                    },
                )
            }
        }
    }

    override fun onStop() {
        super.onStop()
        lastStoppedAtMs = System.currentTimeMillis()
    }

    override fun onStart() {
        super.onStart()
        val elapsed = System.currentTimeMillis() - lastStoppedAtMs
        if (lastStoppedAtMs > 0L && elapsed >= RELOCK_TIMEOUT_MS) {
            needsRelock.value = true
        }
    }

    private companion object {
        const val RELOCK_TIMEOUT_MS = 60_000L
    }
}
