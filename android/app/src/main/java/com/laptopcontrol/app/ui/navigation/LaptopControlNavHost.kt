package com.laptopcontrol.app.ui.navigation

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import com.laptopcontrol.app.ui.MainViewModel
import com.laptopcontrol.app.ui.components.LaptopBottomNavBar
import com.laptopcontrol.app.ui.components.LeashBackground
import com.laptopcontrol.app.ui.components.MainTab
import com.laptopcontrol.app.ui.model.PowerAction
import com.laptopcontrol.app.ui.model.UnlockState
import com.laptopcontrol.app.ui.screens.camera.CameraScreen
import com.laptopcontrol.app.ui.screens.home.HomeScreen
import com.laptopcontrol.app.ui.screens.home.PowerConfirmBottomSheet
import com.laptopcontrol.app.ui.screens.home.TimedPowerBottomSheet
import com.laptopcontrol.app.ui.screens.performance.PerformanceScreen
import com.laptopcontrol.app.ui.screens.settings.SettingsScreen
import com.laptopcontrol.app.ui.screens.splash.SplashScreen
import com.laptopcontrol.app.ui.screens.unlock.UnlockScreen
import com.laptopcontrol.app.ui.screens.welcome.WelcomePairingScreen
import com.laptopcontrol.app.ui.theme.LeashCanvas
import com.laptopcontrol.app.ui.theme.LeashInk
import kotlinx.coroutines.launch

object Routes {
    const val Splash = "splash"
    const val Welcome = "welcome"
    const val Unlock = "unlock"
}

@Composable
fun LaptopControlRoot(
    explicitStartScreen: String? = null,
    needsRelock: Boolean = false,
    onRelockHandled: () -> Unit = {},
    onRequestSystemBiometric: ((actionTitle: String, onResult: (UnlockState) -> Unit) -> Unit)? = null,
    vm: MainViewModel = viewModel(),
) {
    val uiState by vm.uiState.collectAsState()
    val config by vm.config.collectAsState()
    val photoBitmaps by vm.photoBitmaps.collectAsState()

    val loadedConfig = config
    if (loadedConfig == null) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(LeashCanvas),
            contentAlignment = Alignment.Center,
        ) {
            Box(
                modifier = Modifier
                    .size(72.dp)
                    .clip(RoundedCornerShape(16.dp))
                    .background(LeashInk),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "L",
                    style = MaterialTheme.typography.headlineLarge.copy(fontWeight = FontWeight.Bold),
                    color = LeashCanvas,
                )
            }
        }
        return
    }

    val startDestination = explicitStartScreen ?: Routes.Splash
    val navController = rememberNavController()
    val backStackEntry by navController.currentBackStackEntryAsState()
    val currentRoute = backStackEntry?.destination?.route
    val showBottomBar = MainTab.entries.any { it.route == currentRoute }

    val snackbarHostState = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()

    var pendingPowerAction by remember { mutableStateOf<PowerAction?>(null) }
    var showTimedPowerSheet by remember { mutableStateOf(false) }

    fun showMessage(msg: String) {
        scope.launch { snackbarHostState.showSnackbar(msg) }
    }

    fun executePowerWithBiometric(action: PowerAction) {
        val trigger = onRequestSystemBiometric
        if (trigger != null && action != PowerAction.Lock) {
            trigger("${action.verb} on ${uiState.laptop.name}") { result ->
                if (result == UnlockState.Success) {
                    vm.sendPowerAction(action, 0, ::showMessage)
                } else {
                    showMessage("Cancelled — no command sent")
                }
            }
        } else {
            vm.sendPowerAction(action, 0, ::showMessage)
        }
    }

    // Pre-connect unauthenticated endpoint race immediately on app launch
    // (zero protected data or signed requests before fingerprint succeeds).
    LaunchedEffect(loadedConfig.isPaired, loadedConfig.certFingerprint) {
        if (loadedConfig.isPaired && loadedConfig.certFingerprint.isNotBlank()) {
            vm.prewarmConnection(loadedConfig)
        }
    }

    // Re-lock after returning from background.
    LaunchedEffect(needsRelock) {
        if (needsRelock && currentRoute != Routes.Unlock && currentRoute != Routes.Welcome) {
            navController.navigate(Routes.Unlock) { launchSingleTop = true }
            onRelockHandled()
        }
    }

    // Re-prompt biometric when Keystore signing window expires.
    LaunchedEffect(uiState.needsBiometricReauth) {
        if (uiState.needsBiometricReauth) {
            val trigger = onRequestSystemBiometric
            if (trigger != null) {
                trigger("Refresh secure session") { result ->
                    if (result == UnlockState.Success) {
                        vm.retryAfterBiometric()
                    } else {
                        vm.clearBiometricReauth()
                        showMessage("Fingerprint required to reach laptop")
                    }
                }
            } else {
                vm.clearBiometricReauth()
            }
        }
    }

    LeashBackground {
        Scaffold(
            containerColor = Color.Transparent,
            snackbarHost = { SnackbarHost(snackbarHostState) },
            bottomBar = {
                if (showBottomBar) {
                    LaptopBottomNavBar(
                        currentRoute = currentRoute,
                        onSelectTab = { tab ->
                            navController.navigate(tab.route) {
                                popUpTo(MainTab.Home.route) { saveState = true }
                                launchSingleTop = true
                                restoreState = true
                            }
                        },
                    )
                }
            },
        ) { innerPadding ->
            NavHost(
                navController = navController,
                startDestination = startDestination,
                modifier = Modifier.padding(innerPadding),
            ) {
                composable(Routes.Splash) {
                    SplashScreen(
                        isPaired = loadedConfig.isPaired,
                        onContinueToWelcome = {
                            navController.navigate(Routes.Welcome) {
                                popUpTo(Routes.Splash) { inclusive = true }
                            }
                        },
                        onContinueToUnlock = {
                            navController.navigate(Routes.Unlock) {
                                popUpTo(Routes.Splash) { inclusive = true }
                            }
                        },
                    )
                }
                composable(Routes.Welcome) {
                    WelcomePairingScreen(
                        onRequestBiometricForPairing = onRequestSystemBiometric?.let { handler ->
                            { callback -> handler("Confirm pairing with Leash", callback) }
                        },
                        onCompletePairingAfterAuth = { rawQr, onDone ->
                            vm.pairWithQr(rawQr, onDone)
                        },
                        onPaired = {
                            navController.navigate(MainTab.Home.route) {
                                popUpTo(Routes.Welcome) { inclusive = true }
                            }
                        },
                    )
                }
                composable(Routes.Unlock) {
                    UnlockScreen(
                        onRequestSystemBiometric = onRequestSystemBiometric?.let { handler ->
                            { callback ->
                                vm.markBiometricStarted()
                                handler("Unlock Leash", callback)
                            }
                        },
                        onUnlocked = {
                            if (loadedConfig.isPaired && loadedConfig.certFingerprint.isNotBlank()) {
                                vm.hydrateCachedTelemetry(loadedConfig)
                                vm.connectLive(loadedConfig, fromUnlock = true)
                            }
                            navController.navigate(MainTab.Home.route) {
                                popUpTo(Routes.Unlock) { inclusive = true }
                            }
                        },
                    )
                }
                composable(MainTab.Home.route) {
                    HomeScreen(
                        uiState = uiState,
                        onPowerActionClick = { pendingPowerAction = it },
                        onRetryPowerAction = { action -> executePowerWithBiometric(action) },
                        onOpenTimedPower = { showTimedPowerSheet = true },
                        onCancelTimedPower = { vm.cancelTimedPower(::showMessage) },
                        onRetryConnection = {
                            if (loadedConfig.isPaired && loadedConfig.certFingerprint.isNotBlank()) {
                                vm.connectLive(loadedConfig)
                            }
                        },
                        onOpenPerformance = {
                            navController.navigate(MainTab.Performance.route) {
                                popUpTo(MainTab.Home.route) { saveState = true }
                                launchSingleTop = true
                                restoreState = true
                            }
                        },
                    )
                }
                composable(MainTab.Performance.route) {
                    PerformanceScreen(
                        uiState = uiState,
                        onSelectRange = vm::setHistoryRange,
                        onRetry = {
                            if (loadedConfig.isPaired && loadedConfig.certFingerprint.isNotBlank()) {
                                vm.connectLive(loadedConfig)
                            }
                        },
                    )
                }
                composable(MainTab.Camera.route) {
                    LaunchedEffect(Unit) { vm.refreshPhotos(silent = true) }
                    CameraScreen(
                        uiState = uiState,
                        photoBitmaps = photoBitmaps,
                        onRequestPhotoLoad = vm::loadPhotoBitmap,
                        onRefresh = { vm.refreshPhotos(silent = false) },
                        onSelectFilter = vm::setPhotoFilter,
                        onVerifyBeforeView = { photo, onAllowed ->
                            val trigger = onRequestSystemBiometric
                            if (trigger != null) {
                                trigger("View photo (${photo.source.label})") { result ->
                                    if (result == UnlockState.Success) {
                                        onAllowed()
                                    } else {
                                        showMessage("Cancelled — verification required")
                                    }
                                }
                            } else {
                                onAllowed()
                            }
                        },
                        onTakePhoto = {
                            val trigger = onRequestSystemBiometric
                            if (trigger != null) {
                                trigger("Take a photo on ${uiState.laptop.name}") { result ->
                                    if (result == UnlockState.Success) {
                                        vm.takePhoto(::showMessage)
                                    } else {
                                        showMessage("Cancelled — verification required")
                                    }
                                }
                            } else {
                                vm.takePhoto(::showMessage)
                            }
                        },
                        onSavePhoto = { photo -> vm.savePhotoToGallery(photo, ::showMessage) },
                        onDeletePhotos = { ids ->
                            val trigger = onRequestSystemBiometric
                            if (trigger != null) {
                                trigger("Delete ${if (ids.size == 1) "photo" else "${ids.size} photos"}") { result ->
                                    if (result == UnlockState.Success) {
                                        vm.deletePhotos(ids, ::showMessage)
                                    } else {
                                        showMessage("Delete cancelled")
                                    }
                                }
                            } else {
                                vm.deletePhotos(ids, ::showMessage)
                            }
                        },
                        onRetry = {
                            if (loadedConfig.isPaired && loadedConfig.certFingerprint.isNotBlank()) {
                                vm.connectLive(loadedConfig)
                            } else {
                                vm.refreshPhotos(silent = false)
                            }
                        },
                    )
                }
                composable(MainTab.Settings.route) {
                    SettingsScreen(
                        uiState = uiState,
                        onToggleNotifications = vm::setNotifications,
                        onToggleWrongPasswordAlerts = vm::setWrongPasswordAlerts,
                        onChangeRetention = vm::setRetentionDays,
                    )
                }
            }
        }
    }

    pendingPowerAction?.let { action ->
        PowerConfirmBottomSheet(
            action = action,
            laptopName = uiState.laptop.name,
            onDismiss = { pendingPowerAction = null },
            onConfirm = { confirmed ->
                pendingPowerAction = null
                executePowerWithBiometric(confirmed)
            },
        )
    }

    if (showTimedPowerSheet) {
        TimedPowerBottomSheet(
            onDismiss = { showTimedPowerSheet = false },
            onSchedule = { action, minutes ->
                showTimedPowerSheet = false
                val trigger = onRequestSystemBiometric
                if (trigger != null) {
                    trigger("Schedule ${action.title.lowercase()} in $minutes min") { result ->
                        if (result == UnlockState.Success) {
                            vm.sendPowerAction(action, minutes * 60, ::showMessage)
                        } else {
                            showMessage("Cancelled — no timer scheduled")
                        }
                    }
                } else {
                    vm.sendPowerAction(action, minutes * 60, ::showMessage)
                }
            },
        )
    }
}
