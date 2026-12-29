package com.laptopcontrol.app.security

import android.app.KeyguardManager
import android.content.Context
import android.content.Intent
import android.os.Build
import android.provider.Settings
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricManager.Authenticators.BIOMETRIC_STRONG
import androidx.biometric.BiometricManager.Authenticators.BIOMETRIC_WEAK
import androidx.biometric.BiometricManager.Authenticators.DEVICE_CREDENTIAL
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity

sealed class BiometricResult {
    data object Success : BiometricResult()
    data object Cancelled : BiometricResult()
    data class TemporaryLockout(val message: String) : BiometricResult()
    data class PermanentLockout(val message: String) : BiometricResult()
    data object NotEnrolled : BiometricResult()
    data class Failed(val message: String) : BiometricResult()
}

/**
 * Pure helper mapping BiometricPrompt error codes so lockout handling is unit-testable on JVM.
 */
object BiometricErrorClassifier {
    // Values match androidx.biometric.BiometricPrompt constants.
    const val ERR_HW_UNAVAILABLE = 1
    const val ERR_UNABLE_TO_PROCESS = 2
    const val ERR_TIMEOUT = 3
    const val ERR_NO_SPACE = 4
    const val ERR_CANCELED = 5
    const val ERR_LOCKOUT = 7
    const val ERR_VENDOR = 8
    const val ERR_LOCKOUT_PERMANENT = 9
    const val ERR_USER_CANCELED = 10
    const val ERR_NO_BIOMETRICS = 11
    const val ERR_HW_NOT_PRESENT = 12
    const val ERR_NEGATIVE_BUTTON = 13
    const val ERR_NO_DEVICE_CREDENTIAL = 14

    fun classify(errorCode: Int, errString: String): BiometricResult = when (errorCode) {
        ERR_USER_CANCELED,
        ERR_NEGATIVE_BUTTON,
        ERR_CANCELED,
        -> BiometricResult.Cancelled

        ERR_LOCKOUT -> BiometricResult.TemporaryLockout(
            errString.ifBlank { "Too many attempts. Wait 30 seconds and try again." },
        )

        ERR_LOCKOUT_PERMANENT -> BiometricResult.PermanentLockout(
            errString.ifBlank { "Biometric unlock is locked. Unlock your device with your screen lock first." },
        )

        ERR_NO_BIOMETRICS,
        ERR_NO_DEVICE_CREDENTIAL,
        -> BiometricResult.NotEnrolled

        else -> BiometricResult.Failed(errString.ifBlank { "Authentication failed." })
    }
}

/**
 * Wraps AndroidX BiometricPrompt with device screen lock (PIN/pattern/password) fallback.
 * Fails closed whenever no screen lock or strong biometric is available.
 * Never transmits biometric data — unlocks the local Keystore signing key instead.
 */
object BiometricHelper {
    private fun allowedAuthenticators(): Int =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            BIOMETRIC_STRONG or DEVICE_CREDENTIAL
        } else {
            // AndroidX Biometric 1.1.0 does not support BIOMETRIC_STRONG | DEVICE_CREDENTIAL on API 28-29.
            BIOMETRIC_WEAK or DEVICE_CREDENTIAL
        }

    fun canAuthenticate(activity: FragmentActivity): Boolean = runCatching {
        val manager = BiometricManager.from(activity)
        val status = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            manager.canAuthenticate(allowedAuthenticators())
        } else {
            val kg = activity.getSystemService(Context.KEYGUARD_SERVICE) as? KeyguardManager
            if (kg?.isDeviceSecure == true) {
                BiometricManager.BIOMETRIC_SUCCESS
            } else {
                manager.canAuthenticate(BIOMETRIC_STRONG)
            }
        }
        status == BiometricManager.BIOMETRIC_SUCCESS
    }.getOrDefault(false)

    fun securitySettingsIntent(): Intent =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Intent(Settings.ACTION_BIOMETRIC_ENROLL).apply {
                putExtra(Settings.EXTRA_BIOMETRIC_AUTHENTICATORS_ALLOWED, BIOMETRIC_STRONG or DEVICE_CREDENTIAL)
            }
        } else {
            Intent(Settings.ACTION_SECURITY_SETTINGS)
        }

    fun authenticate(
        activity: FragmentActivity,
        title: String,
        subtitle: String,
        onResult: (BiometricResult) -> Unit,
    ) {
        if (!canAuthenticate(activity)) {
            onResult(BiometricResult.NotEnrolled)
            return
        }

        val executor = ContextCompat.getMainExecutor(activity)
        val prompt = BiometricPrompt(
            activity,
            executor,
            object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    onResult(BiometricResult.Success)
                }

                override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                    onResult(BiometricErrorClassifier.classify(errorCode, errString.toString()))
                }

                override fun onAuthenticationFailed() {
                    onResult(BiometricResult.Failed("Fingerprint not recognized. Try again."))
                }
            },
        )

        val infoBuilder = BiometricPrompt.PromptInfo.Builder()
            .setTitle(title)
            .setSubtitle(subtitle)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            infoBuilder.setAllowedAuthenticators(BIOMETRIC_STRONG or DEVICE_CREDENTIAL)
        } else {
            @Suppress("DEPRECATION")
            infoBuilder.setDeviceCredentialAllowed(true)
        }

        runCatching {
            prompt.authenticate(infoBuilder.build())
        }.onFailure {
            onResult(BiometricResult.Failed("Could not open system unlock prompt."))
        }
    }
}
