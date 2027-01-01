package com.laptopcontrol.app.ui.screens.welcome

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.Fingerprint
import androidx.compose.material.icons.outlined.FlashOff
import androidx.compose.material.icons.outlined.FlashOn
import androidx.compose.material.icons.outlined.LaptopWindows
import androidx.compose.material.icons.outlined.LinkOff
import androidx.compose.material.icons.outlined.PhoneAndroid
import androidx.compose.material.icons.outlined.PhotoCamera
import androidx.compose.material.icons.outlined.QrCodeScanner
import androidx.compose.material.icons.outlined.TimerOff
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.laptopcontrol.app.R
import com.laptopcontrol.app.network.ApiHttpException
import com.laptopcontrol.app.network.QrPayloadParser
import com.laptopcontrol.app.ui.components.LeashEditorialHeading
import com.laptopcontrol.app.ui.model.PairingStep
import com.laptopcontrol.app.ui.model.UnlockState
import com.laptopcontrol.app.ui.theme.LeashCanvas
import com.laptopcontrol.app.ui.theme.LeashCardOat
import com.laptopcontrol.app.ui.theme.LeashControlBorder
import com.laptopcontrol.app.ui.theme.LeashInk
import com.laptopcontrol.app.ui.theme.LeashMuted
import com.laptopcontrol.app.ui.theme.LeashStrongSurface
import com.laptopcontrol.app.ui.theme.Spacing
import com.laptopcontrol.app.ui.theme.StatusGreen
import com.laptopcontrol.app.ui.theme.StatusRed
import com.laptopcontrol.app.ui.theme.rememberReducedMotion
import java.util.Locale

/**
 * First-launch onboarding flow:
 * 1. Device info & confirmation checkbox
 * 2. Full-screen QR scanner (waits for permission callback!) OR manual pairing URI fallback
 * 3. System fingerprint / screen-lock prompt (completes POST /pair ONLY after auth succeeds)
 */
@Composable
fun WelcomePairingScreen(
    onPaired: () -> Unit,
    onRequestBiometricForPairing: ((onResult: (UnlockState) -> Unit) -> Unit)? = null,
    onCompletePairingAfterAuth: ((rawQr: String, onDone: (Result<String>) -> Unit) -> Unit)? = null,
    onOpenSecuritySettings: () -> Unit = {},
    initialStep: PairingStep = PairingStep.DeviceInfo,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    val haptics = LocalHapticFeedback.current
    val reducedMotion = rememberReducedMotion()
    var step by remember { mutableStateOf(initialStep) }
    var deviceInfoConfirmed by remember { mutableStateOf(false) }
    var pendingRawQr by remember { mutableStateOf<String?>(null) }
    var manualInput by remember { mutableStateOf("") }
    var manualError by remember { mutableStateOf<String?>(null) }
    var scannerNotice by remember { mutableStateOf<String?>(null) }
    var cameraError by remember { mutableStateOf<String?>(null) }
    var torchEnabled by remember { mutableStateOf(false) }
    var scanKey by remember { mutableIntStateOf(0) }
    var pairedHost by remember { mutableStateOf("") }
    var errorMessage by remember { mutableStateOf("") }
    var authCancelled by remember { mutableStateOf(false) }
    var authNotEnrolled by remember { mutableStateOf(false) }
    var pendingEnterScanner by remember { mutableStateOf(false) }

    var hasCameraPermission by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED,
        )
    }

    val permissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { granted ->
        hasCameraPermission = granted
        if (pendingEnterScanner) {
            pendingEnterScanner = false
            step = PairingStep.Scanning
        }
    }

    fun openAppSettings() {
        val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS).apply {
            data = Uri.fromParts("package", context.packageName, null)
        }
        runCatching { context.startActivity(intent) }
    }

    val manufacturer = remember {
        Build.MANUFACTURER.orEmpty().replaceFirstChar {
            if (it.isLowerCase()) it.titlecase(Locale.getDefault()) else it.toString()
        }
    }
    val model = remember { Build.MODEL.orEmpty().ifBlank { "Android device" } }
    val phoneDisplayName = remember(manufacturer, model) {
        if (model.startsWith(manufacturer, ignoreCase = true)) model else "$manufacturer $model".trim()
    }

    fun finishPairingWithQr(rawQr: String) {
        val complete = onCompletePairingAfterAuth
        if (complete == null) {
            errorMessage = "Pairing service is not ready."
            step = PairingStep.Error
            return
        }
        step = PairingStep.Connecting
        complete(rawQr) { result ->
            result.onSuccess { host ->
                pairedHost = host
                step = PairingStep.Success
            }.onFailure { err ->
                val apiErr = err as? ApiHttpException
                when {
                    apiErr?.statusCode == 409 || apiErr?.errorCode == "ALREADY_PAIRED" -> {
                        errorMessage = apiErr.message.ifBlank {
                            "This laptop is already paired with another phone. Uninstall or reset Leash on Windows to change phones."
                        }
                        step = PairingStep.AlreadyPaired
                    }
                    apiErr?.statusCode == 401 || apiErr?.errorCode == "PAIR_TOKEN_INVALID" -> {
                        errorMessage = "This QR code has expired or was already used. Scan the newest code shown on your laptop."
                        step = PairingStep.Expired
                    }
                    else -> {
                        errorMessage = err.message ?: "Could not finish pairing with your laptop."
                        step = PairingStep.Error
                    }
                }
            }
        }
    }

    fun triggerFingerprint() {
        val raw = pendingRawQr ?: run {
            step = PairingStep.Scanning
            return
        }
        authCancelled = false
        authNotEnrolled = false
        val bio = onRequestBiometricForPairing
        if (bio == null) {
            authNotEnrolled = true
            return
        }
        bio { result ->
            when (result) {
                UnlockState.Success -> finishPairingWithQr(raw)
                UnlockState.NotEnrolled -> authNotEnrolled = true
                UnlockState.Cancelled, UnlockState.Failed, UnlockState.LockedOut, UnlockState.LockedOutPermanent -> {
                    authCancelled = true
                }
                else -> {}
            }
        }
    }

    fun retryScanning() {
        torchEnabled = false
        pendingRawQr = null
        authCancelled = false
        authNotEnrolled = false
        scannerNotice = null
        cameraError = null
        scanKey++
        step = PairingStep.Scanning
    }

    BackHandler(enabled = step != PairingStep.DeviceInfo && step != PairingStep.Connecting && step != PairingStep.Success) {
        torchEnabled = false
        scannerNotice = null
        cameraError = null
        step = when (step) {
            PairingStep.Fingerprint -> PairingStep.DeviceInfo
            else -> PairingStep.DeviceInfo
        }
    }

    if (step == PairingStep.Scanning) {
        FullScreenScannerStep(
            hasCameraPermission = hasCameraPermission,
            torchEnabled = torchEnabled,
            scanKey = scanKey,
            scannerNotice = scannerNotice,
            cameraError = cameraError,
            onToggleTorch = { torchEnabled = !torchEnabled },
            onRequestPermission = { permissionLauncher.launch(Manifest.permission.CAMERA) },
            onOpenAppSettings = ::openAppSettings,
            onManualEntry = {
                torchEnabled = false
                manualError = null
                step = PairingStep.ManualEntry
            },
            onBack = {
                torchEnabled = false
                scannerNotice = null
                cameraError = null
                step = PairingStep.DeviceInfo
            },
            onInvalidQr = {
                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                scannerNotice = context.getString(R.string.qr_invalid_feedback)
            },
            onCameraError = { msg ->
                cameraError = msg
            },
            onQrScanned = { raw ->
                torchEnabled = false
                scannerNotice = null
                cameraError = null
                pendingRawQr = raw
                step = PairingStep.Fingerprint
            },
            modifier = modifier,
        )
        return
    }

    Box(
        modifier = modifier
            .fillMaxSize()
            .background(LeashCanvas),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp, vertical = 24.dp),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(32.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(LeashInk)
                        .clearAndSetSemantics {},
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "L",
                        style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                        color = LeashCanvas,
                    )
                }
                Text(
                    text = stringResource(R.string.app_name),
                    style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                    color = LeashInk,
                )
            }

            Spacer(modifier = Modifier.height(24.dp))

            AnimatedContent(
                targetState = step,
                transitionSpec = {
                    if (reducedMotion) {
                        fadeIn(tween(0)) togetherWith fadeOut(tween(0))
                    } else {
                        fadeIn(tween(240)) togetherWith fadeOut(tween(180))
                    }
                },
                label = "onboarding_step",
                modifier = Modifier.weight(1f, fill = false),
            ) { current ->
                when (current) {
                    PairingStep.DeviceInfo -> DeviceInfoStep(
                        phoneName = phoneDisplayName,
                        model = model,
                        androidVersion = "Android ${Build.VERSION.RELEASE}",
                        confirmed = deviceInfoConfirmed,
                        onConfirmedChange = { deviceInfoConfirmed = it },
                        onContinue = {
                            if (hasCameraPermission) {
                                step = PairingStep.Scanning
                            } else {
                                // Wait for permission callback before switching to scanner (`A11Y-AND-04`).
                                pendingEnterScanner = true
                                permissionLauncher.launch(Manifest.permission.CAMERA)
                            }
                        },
                        onManualEntry = {
                            manualError = null
                            step = PairingStep.ManualEntry
                        },
                    )

                    PairingStep.ManualEntry -> ManualPairingEntryStep(
                        value = manualInput,
                        error = manualError,
                        onValueChange = {
                            manualInput = it
                            manualError = null
                        },
                        onSubmit = {
                            val trimmed = manualInput.trim()
                            val parsed = QrPayloadParser.parse(trimmed)
                            if (parsed == null) {
                                haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                                manualError = "That pairing code is invalid. Paste the full laptopcontrol://pair? link from your laptop (including full 32-byte fingerprint and valid HTTPS relay URL if present)."
                            } else {
                                pendingRawQr = trimmed
                                manualError = null
                                step = PairingStep.Fingerprint
                            }
                        },
                        onBack = { step = PairingStep.DeviceInfo },
                    )

                    PairingStep.Fingerprint -> {
                        LaunchedEffect(pendingRawQr) {
                            if (pendingRawQr != null && !authCancelled && !authNotEnrolled) {
                                triggerFingerprint()
                            }
                        }
                        FingerprintPairingStep(
                            phoneName = phoneDisplayName,
                            authCancelled = authCancelled,
                            authNotEnrolled = authNotEnrolled,
                            onVerify = { triggerFingerprint() },
                            onOpenSecuritySettings = onOpenSecuritySettings,
                            onBackToScan = { retryScanning() },
                        )
                    }

                    PairingStep.Connecting -> PairingConnectingStep()

                    PairingStep.Success -> PairingDoneStep(
                        hostName = pairedHost.ifBlank { "your laptop" },
                        onContinue = onPaired,
                    )

                    PairingStep.Expired -> PairingProblemStep(
                        icon = Icons.Outlined.TimerOff,
                        title = "QR code expired.",
                        subtitle = "Codes refresh every 60 seconds.",
                        body = errorMessage,
                        primaryLabel = "Scan new code",
                        onPrimary = { retryScanning() },
                        onManualEntry = { step = PairingStep.ManualEntry },
                    )

                    PairingStep.AlreadyPaired -> PairingProblemStep(
                        icon = Icons.Outlined.LinkOff,
                        title = "Laptop already paired.",
                        subtitle = "Only one phone is allowed.",
                        body = errorMessage,
                        primaryLabel = "Back to scanner",
                        onPrimary = { retryScanning() },
                        onManualEntry = { step = PairingStep.ManualEntry },
                    )

                    else -> PairingProblemStep(
                        icon = Icons.Outlined.ErrorOutline,
                        title = "Pairing failed.",
                        subtitle = "We could not finish connecting.",
                        body = errorMessage.ifBlank { "Check your internet or Wi-Fi connection and scan again." },
                        primaryLabel = stringResource(R.string.retry),
                        onPrimary = { retryScanning() },
                        onManualEntry = { step = PairingStep.ManualEntry },
                    )
                }
            }

            Spacer(modifier = Modifier.height(16.dp))
        }
    }
}

@Composable
private fun DeviceInfoStep(
    phoneName: String,
    model: String,
    androidVersion: String,
    confirmed: Boolean,
    onConfirmedChange: (Boolean) -> Unit,
    onContinue: () -> Unit,
    onManualEntry: () -> Unit,
) {
    val confirmHint = "Check the confirmation box above to continue to pairing."
    Column(
        modifier = Modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        LeashEditorialHeading(
            leadBold = "Before you pair.",
            statementSerif = "Review what Leash can do with this phone.",
        )

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(LeashCardOat)
                .border(1.dp, LeashControlBorder.copy(alpha = 0.55f), RoundedCornerShape(16.dp))
                .padding(18.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(44.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(LeashStrongSurface),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(Icons.Outlined.PhoneAndroid, contentDescription = null, tint = LeashInk)
                }
                Column {
                    Text(
                        text = phoneName,
                        style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                        color = LeashInk,
                    )
                    Text(
                        text = "$model · $androidVersion",
                        style = MaterialTheme.typography.bodySmall,
                        color = LeashMuted,
                    )
                }
            }

            HorizontalDivider(color = LeashControlBorder.copy(alpha = 0.45f))

            CapabilityRow(
                icon = Icons.Outlined.LaptopWindows,
                title = "Power control",
                desc = "Lock, sleep, restart, shut down, or schedule timed actions on your laptop.",
            )
            CapabilityRow(
                icon = Icons.Outlined.PhotoCamera,
                title = "Camera & alerts",
                desc = "Request photos on tap and view failed Windows sign-in photos. Your laptop shows a notice for each capture.",
            )
            CapabilityRow(
                icon = Icons.Outlined.Fingerprint,
                title = "Keystore & one-phone limit",
                desc = "Creates a signing key protected by your fingerprint or screen lock. Your laptop accepts only one paired phone.",
            )
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = Spacing.minTouchTarget)
                .clip(RoundedCornerShape(12.dp))
                .background(LeashCardOat)
                .border(1.dp, LeashControlBorder, RoundedCornerShape(12.dp))
                .toggleable(
                    value = confirmed,
                    role = Role.Checkbox,
                    onValueChange = onConfirmedChange,
                )
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Checkbox(
                checked = confirmed,
                onCheckedChange = null,
                colors = CheckboxDefaults.colors(
                    checkedColor = LeashInk,
                    checkmarkColor = LeashCanvas,
                    uncheckedColor = LeashControlBorder,
                ),
            )
            Text(
                text = "I have read this and want to use this phone",
                style = MaterialTheme.typography.bodyMedium,
                color = LeashInk,
                modifier = Modifier.padding(start = 10.dp, end = 4.dp),
            )
        }

        Button(
            onClick = onContinue,
            enabled = confirmed,
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 50.dp)
                .semantics { if (!confirmed) stateDescription = confirmHint },
            shape = RoundedCornerShape(10.dp),
            colors = ButtonDefaults.buttonColors(
                containerColor = LeashInk,
                contentColor = LeashCanvas,
                disabledContainerColor = LeashInk.copy(alpha = 0.25f),
                disabledContentColor = LeashCanvas,
            ),
        ) {
            Text("Continue")
        }

        OutlinedButton(
            onClick = onManualEntry,
            enabled = confirmed,
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = Spacing.minTouchTarget)
                .semantics { if (!confirmed) stateDescription = confirmHint },
            shape = RoundedCornerShape(10.dp),
            border = BorderStroke(1.dp, LeashControlBorder),
        ) {
            Text(stringResource(R.string.manual_pairing_button), color = if (confirmed) LeashInk else LeashMuted)
        }

        if (!confirmed) {
            Text(
                text = confirmHint,
                style = MaterialTheme.typography.bodySmall,
                color = LeashMuted,
            )
        }
    }
}

@Composable
private fun ManualPairingEntryStep(
    value: String,
    error: String?,
    onValueChange: (String) -> Unit,
    onSubmit: () -> Unit,
    onBack: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(LeashCardOat)
            .border(1.dp, LeashControlBorder, RoundedCornerShape(16.dp))
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Text(
            text = "Enter pairing code",
            style = MaterialTheme.typography.headlineSmall,
            color = LeashInk,
            modifier = Modifier.semantics { heading() },
        )
        Text(
            text = "Paste the one-time pairing link shown on your Windows 11 laptop. Works without a camera or with screen readers.",
            style = MaterialTheme.typography.bodySmall,
            color = LeashMuted,
        )
        OutlinedTextField(
            value = value,
            onValueChange = onValueChange,
            label = { Text("Pairing URI") },
            placeholder = { Text(stringResource(R.string.manual_pairing_hint)) },
            isError = error != null,
            maxLines = 4,
            colors = OutlinedTextFieldDefaults.colors(
                focusedBorderColor = LeashInk,
                unfocusedBorderColor = LeashControlBorder,
                focusedTextColor = LeashInk,
                unfocusedTextColor = LeashInk,
            ),
            modifier = Modifier.fillMaxWidth(),
        )
        if (error != null) {
            Text(
                text = error,
                style = MaterialTheme.typography.bodySmall,
                color = StatusRed,
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            )
        }
        Button(
            onClick = onSubmit,
            enabled = value.isNotBlank(),
            modifier = Modifier.fillMaxWidth().heightIn(min = 50.dp),
            shape = RoundedCornerShape(10.dp),
            colors = ButtonDefaults.buttonColors(containerColor = LeashInk, contentColor = LeashCanvas),
        ) {
            Text("Continue to verification")
        }
        TextButton(
            onClick = onBack,
            modifier = Modifier.fillMaxWidth().heightIn(min = Spacing.minTouchTarget),
        ) {
            Text("Back", color = LeashInk)
        }
    }
}

@Composable
private fun CapabilityRow(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    title: String,
    desc: String,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Icon(icon, contentDescription = null, tint = LeashInk, modifier = Modifier.padding(top = 2.dp).size(18.dp))
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                color = LeashInk,
            )
            Text(
                text = desc,
                style = MaterialTheme.typography.bodySmall,
                color = LeashMuted,
            )
        }
    }
}

@Composable
private fun FullScreenScannerStep(
    hasCameraPermission: Boolean,
    torchEnabled: Boolean,
    scanKey: Int,
    scannerNotice: String?,
    cameraError: String?,
    onToggleTorch: () -> Unit,
    onRequestPermission: () -> Unit,
    onOpenAppSettings: () -> Unit,
    onManualEntry: () -> Unit,
    onBack: () -> Unit,
    onInvalidQr: () -> Unit,
    onCameraError: (String) -> Unit,
    onQrScanned: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .fillMaxSize()
            .background(Color.Black),
    ) {
        if (hasCameraPermission && cameraError == null) {
            QrCameraView(
                torchEnabled = torchEnabled,
                scanKey = scanKey,
                onQrScanned = onQrScanned,
                onInvalidQr = onInvalidQr,
                onCameraError = onCameraError,
                modifier = Modifier.fillMaxSize(),
            )

            // Dark scrim outside the QR cutout + high-contrast white corner brackets (`A11Y-AND-02`)
            Canvas(modifier = Modifier.fillMaxSize()) {
                val targetSize = size.minDimension * 0.66f
                val left = (size.width - targetSize) / 2f
                val top = (size.height - targetSize) / 2f - size.height * 0.04f
                val len = targetSize * 0.16f
                val stroke = 4.dp.toPx()

                val scrimPath = Path().apply {
                    fillType = PathFillType.EvenOdd
                    addRect(Rect(0f, 0f, size.width, size.height))
                    addRect(Rect(left, top, left + targetSize, top + targetSize))
                }
                drawPath(scrimPath, color = Color.Black.copy(alpha = 0.45f))

                drawLine(Color.White, Offset(left, top), Offset(left + len, top), stroke, StrokeCap.Round)
                drawLine(Color.White, Offset(left, top), Offset(left, top + len), stroke, StrokeCap.Round)
                drawLine(Color.White, Offset(left + targetSize, top), Offset(left + targetSize - len, top), stroke, StrokeCap.Round)
                drawLine(Color.White, Offset(left + targetSize, top), Offset(left + targetSize, top + len), stroke, StrokeCap.Round)
                drawLine(Color.White, Offset(left, top + targetSize), Offset(left + len, top + targetSize), stroke, StrokeCap.Round)
                drawLine(Color.White, Offset(left, top + targetSize), Offset(left, top + targetSize - len), stroke, StrokeCap.Round)
                drawLine(Color.White, Offset(left + targetSize, top + targetSize), Offset(left + targetSize - len, top + targetSize), stroke, StrokeCap.Round)
                drawLine(Color.White, Offset(left + targetSize, top + targetSize), Offset(left + targetSize, top + targetSize - len), stroke, StrokeCap.Round)
            }
        } else {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .background(LeashCanvas)
                    .verticalScroll(rememberScrollState())
                    .padding(24.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.Center,
            ) {
                Box(
                    modifier = Modifier
                        .size(64.dp)
                        .clip(CircleShape)
                        .background(LeashStrongSurface),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(Icons.Outlined.PhotoCamera, contentDescription = null, tint = LeashInk, modifier = Modifier.size(30.dp))
                }
                Spacer(modifier = Modifier.height(16.dp))
                Text(
                    text = if (cameraError != null) "Camera unavailable" else "Camera permission needed",
                    style = MaterialTheme.typography.headlineSmall,
                    color = LeashInk,
                    textAlign = TextAlign.Center,
                    modifier = Modifier.semantics { heading() },
                )
                Spacer(modifier = Modifier.height(8.dp))
                Text(
                    text = cameraError ?: "Leash needs your camera only to scan the one-time pairing QR code shown on your Windows laptop. You can also paste the pairing code manually.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = LeashMuted,
                    textAlign = TextAlign.Center,
                )
                Spacer(modifier = Modifier.height(24.dp))
                if (cameraError == null) {
                    Button(
                        onClick = onRequestPermission,
                        modifier = Modifier.fillMaxWidth().heightIn(min = 50.dp),
                        shape = RoundedCornerShape(10.dp),
                        colors = ButtonDefaults.buttonColors(containerColor = LeashInk, contentColor = LeashCanvas),
                    ) {
                        Text("Allow camera")
                    }
                    Spacer(modifier = Modifier.height(10.dp))
                    OutlinedButton(
                        onClick = onOpenAppSettings,
                        modifier = Modifier.fillMaxWidth().heightIn(min = Spacing.minTouchTarget),
                        shape = RoundedCornerShape(10.dp),
                        border = BorderStroke(1.dp, LeashControlBorder),
                    ) {
                        Text(stringResource(R.string.open_app_settings), color = LeashInk)
                    }
                    Spacer(modifier = Modifier.height(10.dp))
                }
                OutlinedButton(
                    onClick = onManualEntry,
                    modifier = Modifier.fillMaxWidth().heightIn(min = Spacing.minTouchTarget),
                    shape = RoundedCornerShape(10.dp),
                    border = BorderStroke(1.dp, LeashControlBorder),
                ) {
                    Text(stringResource(R.string.manual_pairing_button), color = LeashInk)
                }
            }
        }

        // Top controls
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 20.dp)
                .align(Alignment.TopCenter),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            IconButton(
                onClick = onBack,
                modifier = Modifier
                    .size(Spacing.minTouchTarget)
                    .clip(CircleShape)
                    .background(if (hasCameraPermission && cameraError == null) Color.Black.copy(alpha = 0.6f) else LeashCardOat),
            ) {
                Icon(
                    imageVector = Icons.AutoMirrored.Outlined.ArrowBack,
                    contentDescription = "Back",
                    tint = if (hasCameraPermission && cameraError == null) Color.White else LeashInk,
                )
            }

            if (hasCameraPermission && cameraError == null) {
                IconButton(
                    onClick = onToggleTorch,
                    modifier = Modifier
                        .size(Spacing.minTouchTarget)
                        .clip(CircleShape)
                        .background(if (torchEnabled) LeashCanvas else Color.Black.copy(alpha = 0.6f)),
                ) {
                    Icon(
                        imageVector = if (torchEnabled) Icons.Outlined.FlashOn else Icons.Outlined.FlashOff,
                        contentDescription = if (torchEnabled) "Turn off torch" else "Turn on torch",
                        tint = if (torchEnabled) LeashInk else Color.White,
                    )
                }
            }
        }

        if (hasCameraPermission && cameraError == null) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .align(Alignment.BottomCenter)
                    .padding(horizontal = 24.dp, vertical = 28.dp)
                    .clip(RoundedCornerShape(16.dp))
                    .background(Color.Black.copy(alpha = 0.72f))
                    .padding(16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(Icons.Outlined.QrCodeScanner, contentDescription = null, tint = Color.White, modifier = Modifier.size(18.dp))
                    Text(
                        text = "Scan laptop QR code",
                        style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                        color = Color.White,
                    )
                }
                Text(
                    text = scannerNotice ?: "Point at the QR code shown on your Windows 11 laptop. Codes rotate every 60 seconds.",
                    style = MaterialTheme.typography.bodySmall,
                    color = if (scannerNotice != null) Color(0xFFF6C868) else Color.White.copy(alpha = 0.9f),
                    textAlign = TextAlign.Center,
                    modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                )
                TextButton(
                    onClick = onManualEntry,
                    modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                ) {
                    Text(stringResource(R.string.manual_pairing_button), color = Color.White)
                }
            }
        }
    }
}

@Composable
private fun FingerprintPairingStep(
    phoneName: String,
    authCancelled: Boolean,
    authNotEnrolled: Boolean,
    onVerify: () -> Unit,
    onOpenSecuritySettings: () -> Unit,
    onBackToScan: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(LeashCardOat)
            .border(1.dp, LeashControlBorder, RoundedCornerShape(16.dp))
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Box(
            modifier = Modifier
                .size(68.dp)
                .clip(CircleShape)
                .background(LeashStrongSurface),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.Outlined.Fingerprint,
                contentDescription = null,
                tint = LeashInk,
                modifier = Modifier.size(36.dp),
            )
        }
        Text(
            text = if (authNotEnrolled) stringResource(R.string.screen_lock_required_title) else "Confirm with fingerprint",
            style = MaterialTheme.typography.headlineSmall,
            color = LeashInk,
            textAlign = TextAlign.Center,
            modifier = Modifier.semantics { heading() },
        )
        Text(
            text = when {
                authNotEnrolled -> stringResource(R.string.screen_lock_required_body)
                authCancelled -> "Verification was cancelled. Pairing will finish only after you confirm with your fingerprint or screen lock."
                else -> "Confirm it's you on $phoneName (or use your phone screen lock) to finish pairing securely."
            },
            style = MaterialTheme.typography.bodyMedium,
            color = LeashMuted,
            textAlign = TextAlign.Center,
            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        )
        if (authNotEnrolled) {
            Button(
                onClick = onOpenSecuritySettings,
                modifier = Modifier.fillMaxWidth().heightIn(min = 50.dp),
                shape = RoundedCornerShape(10.dp),
                colors = ButtonDefaults.buttonColors(containerColor = LeashInk, contentColor = LeashCanvas),
            ) {
                Text(stringResource(R.string.open_security_settings))
            }
        } else {
            Button(
                onClick = onVerify,
                modifier = Modifier.fillMaxWidth().heightIn(min = 50.dp),
                shape = RoundedCornerShape(10.dp),
                colors = ButtonDefaults.buttonColors(containerColor = LeashInk, contentColor = LeashCanvas),
            ) {
                Text(if (authCancelled) "Try again" else "Verify fingerprint")
            }
        }
        OutlinedButton(
            onClick = onBackToScan,
            modifier = Modifier.fillMaxWidth().heightIn(min = Spacing.minTouchTarget),
            shape = RoundedCornerShape(10.dp),
            border = BorderStroke(1.dp, LeashControlBorder),
        ) {
            Text("Scan a different code", color = LeashInk)
        }
    }
}

@Composable
private fun PairingConnectingStep() {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(LeashCardOat)
            .border(1.dp, LeashControlBorder, RoundedCornerShape(16.dp))
            .padding(28.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        CircularProgressIndicator(color = LeashInk, strokeWidth = 3.dp, modifier = Modifier.size(40.dp))
        Text(
            text = "Finishing pairing…",
            style = MaterialTheme.typography.titleLarge,
            color = LeashInk,
            modifier = Modifier.semantics { heading() },
        )
        Text(
            text = "Verifying your one-time QR code and registering this phone's Keystore key.",
            style = MaterialTheme.typography.bodyMedium,
            color = LeashMuted,
            textAlign = TextAlign.Center,
        )
    }
}

@Composable
private fun PairingDoneStep(
    hostName: String,
    onContinue: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(LeashCardOat)
            .border(1.dp, LeashControlBorder, RoundedCornerShape(16.dp))
            .padding(28.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Box(
            modifier = Modifier
                .size(64.dp)
                .clip(CircleShape)
                .background(LeashStrongSurface),
            contentAlignment = Alignment.Center,
        ) {
            Icon(Icons.Outlined.CheckCircle, contentDescription = null, tint = StatusGreen, modifier = Modifier.size(34.dp))
        }
        Text(
            text = "Paired with $hostName",
            style = MaterialTheme.typography.headlineSmall,
            color = LeashInk,
            textAlign = TextAlign.Center,
            modifier = Modifier.semantics { heading() },
        )
        Text(
            text = "Your laptop is now locked to this phone. On future launches, just unlock with your fingerprint.",
            style = MaterialTheme.typography.bodyMedium,
            color = LeashMuted,
            textAlign = TextAlign.Center,
        )
        Button(
            onClick = onContinue,
            modifier = Modifier.fillMaxWidth().heightIn(min = 50.dp),
            shape = RoundedCornerShape(10.dp),
            colors = ButtonDefaults.buttonColors(containerColor = LeashInk, contentColor = LeashCanvas),
        ) {
            Text("Open Dashboard")
        }
    }
}

@Composable
private fun PairingProblemStep(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    title: String,
    subtitle: String,
    body: String,
    primaryLabel: String,
    onPrimary: () -> Unit,
    onManualEntry: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(LeashCardOat)
            .border(1.dp, LeashControlBorder, RoundedCornerShape(16.dp))
            .padding(24.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Box(
            modifier = Modifier
                .size(64.dp)
                .clip(CircleShape)
                .background(LeashStrongSurface),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, contentDescription = null, tint = StatusRed, modifier = Modifier.size(32.dp))
        }
        LeashEditorialHeading(leadBold = title, statementSerif = subtitle)
        Text(
            text = body,
            style = MaterialTheme.typography.bodyMedium,
            color = LeashMuted,
            textAlign = TextAlign.Center,
        )
        Button(
            onClick = onPrimary,
            modifier = Modifier.fillMaxWidth().heightIn(min = 50.dp),
            shape = RoundedCornerShape(10.dp),
            colors = ButtonDefaults.buttonColors(containerColor = LeashInk, contentColor = LeashCanvas),
        ) {
            Text(primaryLabel)
        }
        OutlinedButton(
            onClick = onManualEntry,
            modifier = Modifier.fillMaxWidth().heightIn(min = Spacing.minTouchTarget),
            shape = RoundedCornerShape(10.dp),
            border = BorderStroke(1.dp, LeashControlBorder),
        ) {
            Text(stringResource(R.string.manual_pairing_button), color = LeashInk)
        }
    }
}
