package com.laptopcontrol.app.ui.previews

import androidx.compose.runtime.Composable
import androidx.compose.ui.tooling.preview.Preview
import com.laptopcontrol.app.ui.model.MainUiState
import com.laptopcontrol.app.ui.model.MockData
import com.laptopcontrol.app.ui.model.PowerAction
import com.laptopcontrol.app.ui.model.ScreenDataMode
import com.laptopcontrol.app.ui.screens.camera.CameraScreen
import com.laptopcontrol.app.ui.screens.home.HomeScreen
import com.laptopcontrol.app.ui.screens.performance.PerformanceScreen
import com.laptopcontrol.app.ui.screens.settings.SettingsScreen
import com.laptopcontrol.app.ui.screens.unlock.UnlockScreen
import com.laptopcontrol.app.ui.screens.welcome.WelcomePairingScreen
import com.laptopcontrol.app.ui.theme.LaptopControlTheme
import com.laptopcontrol.app.ui.theme.ThemeMode

@Preview(name = "1. Welcome - Dark", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewWelcomeDark() {
    LaptopControlTheme(ThemeMode.Dark) {
        WelcomePairingScreen(onPaired = {})
    }
}

@Preview(name = "2. Unlock - Dark", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewUnlockDark() {
    LaptopControlTheme(ThemeMode.Dark) {
        UnlockScreen(laptopName = MockData.sampleLaptop.name, onUnlocked = {})
    }
}

@Preview(name = "3. Home - Dark", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewHomeDark() {
    LaptopControlTheme(ThemeMode.Dark) {
        HomeScreen(
            uiState = MainUiState(),
            onPowerActionClick = {},
            onOpenTimedPower = {},
            onCancelTimedPower = {},
            onRetryConnection = {},
            onOpenPerformance = {},
        )
    }
}

@Preview(name = "3b. Home - Light", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewHomeLight() {
    LaptopControlTheme(ThemeMode.Light) {
        HomeScreen(
            uiState = MainUiState(),
            onPowerActionClick = {},
            onOpenTimedPower = {},
            onCancelTimedPower = {},
            onRetryConnection = {},
            onOpenPerformance = {},
        )
    }
}

@Preview(name = "3c. Home - Offline", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewHomeOffline() {
    LaptopControlTheme(ThemeMode.Dark) {
        HomeScreen(
            uiState = MainUiState(
                dataMode = ScreenDataMode.Offline,
                laptop = MockData.staleLaptop,
                timedPower = null,
            ),
            onPowerActionClick = {},
            onOpenTimedPower = {},
            onCancelTimedPower = {},
            onRetryConnection = {},
            onOpenPerformance = {},
        )
    }
}

@Preview(name = "4. Performance - Dark", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewPerformanceDark() {
    LaptopControlTheme(ThemeMode.Dark) {
        PerformanceScreen(
            uiState = MainUiState(),
            onSelectRange = {},
            onRetry = {},
        )
    }
}

@Preview(name = "4b. Performance - Temp Unavailable", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewPerformanceNoTemp() {
    LaptopControlTheme(ThemeMode.Dark) {
        PerformanceScreen(
            uiState = MainUiState(sensorTemperatureAvailable = false),
            onSelectRange = {},
            onRetry = {},
        )
    }
}

@Preview(name = "5. Camera - Dark", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewCameraDark() {
    LaptopControlTheme(ThemeMode.Dark) {
        CameraScreen(
            uiState = MainUiState(),
            onSelectFilter = {},
            onTakePhoto = {},
            onSavePhoto = {},
            onDeletePhoto = {},
            onRetry = {},
        )
    }
}

@Preview(name = "6. Settings - Dark", showBackground = true, widthDp = 390, heightDp = 844)
@Composable
private fun PreviewSettingsDark() {
    LaptopControlTheme(ThemeMode.Dark) {
        SettingsScreen(
            uiState = MainUiState(),
            themeMode = ThemeMode.Dark,
            onChangeTheme = {},
            onToggleNotifications = {},
            onToggleWrongPasswordAlerts = {},
            onChangeRetention = {},
            onChangeDataMode = {},
            onToggleTempSensor = {},
            onOpenWelcomePreview = {},
            onOpenUnlockPreview = {},
            onUnpair = {},
        )
    }
}
