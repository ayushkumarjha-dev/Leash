package com.laptopcontrol.app.ui.navigation

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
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
import androidx.compose.ui.unit.dp
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import com.laptopcontrol.app.ui.MainViewModel
import com.laptopcontrol.app.ui.components.LaptopBottomNavBar
import androidx.compose.ui.graphics.Color
import com.laptopcontrol.app.ui.components.LaptopLogo
import com.laptopcontrol.app.ui.components.LeashGlassBackground
import com.laptopcontrol.app.ui.screens.splash.SplashScreen
import com.laptopcontrol.app.ui.components.MainTab
import com.laptopcontrol.app.ui.model.PowerAction
import com.laptopcontrol.app.ui.model.UnlockState
import com.laptopcontrol.app.ui.screens.camera.CameraScreen
import com.laptopcontrol.app.ui.screens.home.HomeScreen
import com.laptopcontrol.app.ui.screens.home.PowerConfirmBottomSheet
import com.laptopcontrol.app.ui.screens.home.TimedPowerBottomSheet
import com.laptopcontrol.app.ui.screens.performance.PerformanceScreen
import com.laptopcontrol.app.ui.screens.settings.SettingsScreen
import com.laptopcontrol.app.ui.screens.unlock.UnlockScreen
import com.laptopcontrol.app.ui.screens.welcome.WelcomePairingScreen
import com.laptopcontrol.app.ui.theme.ThemeMode
import kotlinx.coroutines.launch

object Routes {
    const val Splash = "splash"
    const val Welcome = "welcome"
    const val Unlock = "unlock"
}

@Composable
fun LaptopControlRoot(
    themeMode: ThemeMode,
    onChangeTheme: (ThemeMode) -> Unit,
    syncThemeFromStore: Boolean = true,
    explicitStartScreen: String? = null,
    needsRelock: Boolean = false,
    onRelockHandled: () -> Unit = {},
    onRequestSystemBiometric: ((actionTitle: String, onResult: (UnlockState) -> Unit) -> Unit)? = null,
    vm: MainViewModel = viewModel(),
) {
    val uiState by vm.uiState.collectAsState()
    val config by vm.config.collectAsState()
    val photoBitmaps by vm.photoBitmaps.collectAsState()

    // Sync persisted DataStore theme back to root when loaded (unless overridden by launch intent).
    LaunchedEffect(config?.themeMode, syncThemeFromStore) {
        val saved = config?.themeMode
        if (syncThemeFromStore && saved != null && saved != themeMode) {
            onChangeTheme(saved)
        }
    }

    val loadedConfig = config
    if (loadedConfig == null) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(MaterialTheme.colorScheme.background),
            contentAlignment = Alignment.Center,
        ) {
            LaptopLogo(size = 72.dp)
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

    // Re-lock navigation after returning from >1 minute in background.
    LaunchedEffect(needsRelock) {
        if (needsRelock && currentRoute != Routes.Unlock && currentRoute != Routes.Welcome) {
            navController.navigate(Routes.Unlock) {
                launchSingleTop = true
            }
            onRelockHandled()
        }
    }

    // Prompt biometric automatically if Android Keystore's 30-second signing window expired.
    LaunchedEffect(uiState.needsBiometricReauth) {
        if (uiState.needsBiometricReauth) {
            val trigger = onRequestSystemBiometric
            if (trigger != null) {
                trigger("Refresh secure laptop session") { result ->
                    if (result == UnlockState.Success) {
                        vm.retryAfterBiometric()
                    } else {
                        vm.clearBiometricReauth()
                        showMessage("Fingerprint required to communicate with laptop")
                    }
                }
            } else {
                vm.clearBiometricReauth()
            }
        }
    }

    LeashGlassBackground {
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
                    onSubmitPairing = { rawQr, localAddr, tailscaleAddr, onDone ->
                        val trigger = onRequestSystemBiometric
                        if (trigger != null) {
                            trigger("Pair laptop") { bioResult ->
                                if (bioResult == UnlockState.Success) {
                                    vm.pairWithQr(rawQr, localAddr, tailscaleAddr, onDone)
                                } else {
                                    onDone(Result.failure(Exception("Fingerprint verification cancelled")))
                                }
                            }
                        } else {
                            vm.pairWithQr(rawQr, localAddr, tailscaleAddr, onDone)
                        }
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
                    laptopName = uiState.laptop.name,
                    onRequestSystemBiometric = onRequestSystemBiometric?.let { handler ->
                        { callback -> handler("Unlock LaptopControl", callback) }
                    },
                    onUnlocked = {
                        if (loadedConfig.isPaired && loadedConfig.certFingerprint.isNotBlank()) {
                            vm.connectLive(loadedConfig)
                        }
                        navController.navigate(MainTab.Home.route) {
                            popUpTo(Routes.Unlock) { inclusive = true }
                        }
                    },
                    onBackToWelcome = { navController.navigate(Routes.Welcome) },
                )
            }
            composable(MainTab.Home.route) {
                HomeScreen(
                    uiState = uiState,
                    onPowerActionClick = { pendingPowerAction = it },
                    onOpenTimedPower = { showTimedPowerSheet = true },
                    onCancelTimedPower = {
                        vm.cancelTimedPower(::showMessage)
                    },
                    onRetryConnection = {
                        if (loadedConfig.isPaired && loadedConfig.certFingerprint.isNotBlank()) {
                            vm.connectLive(loadedConfig)
                        } else {
                            navController.navigate(Routes.Welcome)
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
                        } else {
                            navController.navigate(Routes.Welcome)
                        }
                    },
                )
            }
            composable(MainTab.Camera.route) {
                androidx.compose.runtime.LaunchedEffect(Unit) {
                    vm.refreshPhotos()
                }
                CameraScreen(
                    uiState = uiState,
                    photoBitmaps = photoBitmaps,
                    onRequestPhotoLoad = vm::loadPhotoBitmap,
                    onRefresh = vm::refreshPhotos,
                    onSelectFilter = vm::setPhotoFilter,
                    onVerifyBeforeView = { photo, onAllowed ->
                        val trigger = onRequestSystemBiometric
                        if (trigger != null) {
                            trigger("View photo (${photo.source.label})") { result ->
                                if (result == UnlockState.Success) {
                                    onAllowed()
                                } else {
                                    showMessage("Cancelled — verification required to view photo")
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
                                    showMessage("Photo cancelled — verification required")
                                }
                            }
                        } else {
                            vm.takePhoto(::showMessage)
                        }
                    },
                    onSavePhoto = { photo -> vm.savePhotoToGallery(photo, ::showMessage) },
                    onDeletePhoto = { photo ->
                        val trigger = onRequestSystemBiometric
                        if (trigger != null) {
                            trigger("Delete photo") { result ->
                                if (result == UnlockState.Success) {
                                    vm.deletePhoto(photo, ::showMessage)
                                } else {
                                    showMessage("Delete cancelled")
                                }
                            }
                        } else {
                            vm.deletePhoto(photo, ::showMessage)
                        }
                    },
                    onRetry = {
                        if (loadedConfig.isPaired && loadedConfig.certFingerprint.isNotBlank()) {
                            vm.connectLive(loadedConfig)
                        } else {
                            navController.navigate(Routes.Welcome)
                        }
                    },
                )
            }
            composable(MainTab.Settings.route) {
                SettingsScreen(
                    uiState = uiState,
                    themeMode = themeMode,
                    onChangeTheme = { mode ->
                        onChangeTheme(mode)
                        vm.setThemeMode(mode)
                    },
                    onToggleNotifications = vm::setNotifications,
                    onToggleWrongPasswordAlerts = vm::setWrongPasswordAlerts,
                    onChangeRetention = vm::setRetentionDays,
                    onChangeDataMode = {},
                    onToggleTempSensor = vm::setTempSensorAvailable,
                    onOpenWelcomePreview = { navController.navigate(Routes.Welcome) },
                    onOpenUnlockPreview = { navController.navigate(Routes.Unlock) },
                    onUpdateRemoteUrl = { url ->
                        vm.updateRemoteUrl(url)
                        showMessage("Cloudflare Worker URL updated")
                    },
                    onUnpair = {
                        val trigger = onRequestSystemBiometric
                        if (trigger != null) {
                            trigger("Unpair ${uiState.laptop.name}") { result ->
                                if (result == UnlockState.Success) {
                                    vm.unpair {
                                        showMessage("Laptop unpaired")
                                        navController.navigate(Routes.Welcome) {
                                            popUpTo(0) { inclusive = true }
                                        }
                                    }
                                } else {
                                    showMessage("Unpair cancelled")
                                }
                            }
                        } else {
                            vm.unpair {
                                showMessage("Laptop unpaired")
                                navController.navigate(Routes.Welcome) {
                                    popUpTo(0) { inclusive = true }
                                }
                            }
                        }
                    },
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
                val trigger = onRequestSystemBiometric
                if (trigger != null && confirmed != PowerAction.Lock) {
                    trigger("${confirmed.verb} on ${uiState.laptop.name}") { result ->
                        if (result == UnlockState.Success) {
                            vm.sendPowerAction(confirmed, 0, ::showMessage)
                        } else {
                            showMessage("Cancelled — no command sent")
                        }
                    }
                } else {
                    vm.sendPowerAction(confirmed, 0, ::showMessage)
                }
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
