package com.laptopcontrol.app.ui.previews

import androidx.compose.runtime.Composable
import androidx.compose.ui.tooling.preview.Preview
import com.laptopcontrol.app.ui.model.MainUiState
import com.laptopcontrol.app.ui.screens.camera.CameraScreen
import com.laptopcontrol.app.ui.screens.home.HomeScreen
import com.laptopcontrol.app.ui.screens.performance.PerformanceScreen
import com.laptopcontrol.app.ui.screens.settings.SettingsScreen
import com.laptopcontrol.app.ui.screens.unlock.UnlockScreen
import com.laptopcontrol.app.ui.screens.welcome.WelcomePairingScreen
import com.laptopcontrol.app.ui.theme.LaptopControlTheme
import com.laptopcontrol.app.ui.theme.ThemeMode

@Preview(name = "1. Onboarding", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewWelcome() {
    LaptopControlTheme(ThemeMode.Light) {
        WelcomePairingScreen(onPaired = {})
    }
}

@Preview(name = "2. Fingerprint Unlock", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewUnlock() {
    LaptopControlTheme(ThemeMode.Light) {
        UnlockScreen(onUnlocked = {})
    }
}

@Preview(name = "3. Dashboard", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewDashboard() {
    LaptopControlTheme(ThemeMode.Light) {
        HomeScreen(
            uiState = MainUiState(),
            onPowerActionClick = {},
            onRetryPowerAction = {},
            onOpenTimedPower = {},
            onCancelTimedPower = {},
            onRetryConnection = {},
            onOpenPerformance = {},
        )
    }
}

@Preview(name = "4. Performance", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewPerformance() {
    LaptopControlTheme(ThemeMode.Light) {
        PerformanceScreen(
            uiState = MainUiState(),
            onSelectRange = {},
            onRetry = {},
        )
    }
}

@Preview(name = "5. Camera", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewCamera() {
    LaptopControlTheme(ThemeMode.Light) {
        CameraScreen(
            uiState = MainUiState(),
            onSelectFilter = {},
            onTakePhoto = {},
            onSavePhoto = {},
            onDeletePhotos = {},
            onRetry = {},
        )
    }
}

@Preview(name = "6. Settings", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewSettings() {
    LaptopControlTheme(ThemeMode.Light) {
        SettingsScreen(
            uiState = MainUiState(),
            onToggleNotifications = {},
            onToggleWrongPasswordAlerts = {},
            onChangeRetention = {},
        )
    }
}
