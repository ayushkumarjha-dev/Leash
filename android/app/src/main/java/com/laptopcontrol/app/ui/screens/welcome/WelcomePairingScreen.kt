package com.laptopcontrol.app.ui.screens.welcome

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.material3.Text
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.laptopcontrol.app.network.ApiHttpException
import com.laptopcontrol.app.ui.components.LeashEditorialHeading
import com.laptopcontrol.app.ui.model.PairingStep
import com.laptopcontrol.app.ui.model.UnlockState
import com.laptopcontrol.app.ui.theme.LeashCanvas
import com.laptopcontrol.app.ui.theme.LeashCardOat
import com.laptopcontrol.app.ui.theme.LeashHairline
import com.laptopcontrol.app.ui.theme.LeashInk
import com.laptopcontrol.app.ui.theme.LeashMuted
import com.laptopcontrol.app.ui.theme.LeashStrongHairline
import com.laptopcontrol.app.ui.theme.LeashStrongSurface
import com.laptopcontrol.app.ui.theme.StatusGreen
import com.laptopcontrol.app.ui.theme.StatusRed
import java.util.Locale

/**
 * First-launch onboarding flow:
 * 1. Device info & confirmation checkbox
 * 2. Full-screen QR scanner with torch toggle & explicit error states
 * 3. System fingerprint / screen-lock prompt (completes POST /pair ONLY after auth succeeds)
 */
@Composable
fun WelcomePairingScreen(
    onPaired: () -> Unit,
    onRequestBiometricForPairing: ((onResult: (UnlockState) -> Unit) -> Unit)? = null,
    onCompletePairingAfterAuth: ((rawQr: String, onDone: (Result<String>) -> Unit) -> Unit)? = null,
    initialStep: PairingStep = PairingStep.DeviceInfo,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    var step by remember { mutableStateOf(initialStep) }
    var deviceInfoConfirmed by remember { mutableStateOf(false) }
    var pendingRawQr by remember { mutableStateOf<String?>(null) }
    var torchEnabled by remember { mutableStateOf(false) }
    var scanKey by remember { mutableIntStateOf(0) }
    var pairedHost by remember { mutableStateOf("") }
    var errorMessage by remember { mutableStateOf("") }
    var authCancelled by remember { mutableStateOf(false) }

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
                            "This laptop is already paired with another phone. Uninstall and reinstall Leash on Windows to change phones."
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
        val bio = onRequestBiometricForPairing
        if (bio == null) {
            finishPairingWithQr(raw)
            return
        }
        bio { result ->
            when (result) {
                UnlockState.Success -> finishPairingWithQr(raw)
                UnlockState.Cancelled, UnlockState.Failed, UnlockState.LockedOut -> {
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
        scanKey++
        step = PairingStep.Scanning
    }

    if (step == PairingStep.Scanning) {
        FullScreenScannerStep(
            hasCameraPermission = hasCameraPermission,
            torchEnabled = torchEnabled,
            scanKey = scanKey,
            onToggleTorch = { torchEnabled = !torchEnabled },
            onRequestPermission = { permissionLauncher.launch(Manifest.permission.CAMERA) },
            onBack = {
                torchEnabled = false
                step = PairingStep.DeviceInfo
            },
            onQrScanned = { raw ->
                torchEnabled = false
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
            // Brand row
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(32.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(LeashInk),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = "L",
                        style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                        color = LeashCanvas,
                    )
                }
                Text(
                    text = "Leash",
                    style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
                    color = LeashInk,
                )
            }

            Spacer(modifier = Modifier.height(24.dp))

            AnimatedContent(
                targetState = step,
                transitionSpec = { fadeIn(tween(240)) togetherWith fadeOut(tween(180)) },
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
                            if (!hasCameraPermission) {
                                permissionLauncher.launch(Manifest.permission.CAMERA)
                            }
                            step = PairingStep.Scanning
                        },
                    )

                    PairingStep.Fingerprint -> {
                        LaunchedEffect(pendingRawQr) {
                            if (pendingRawQr != null && !authCancelled) {
                                triggerFingerprint()
                            }
                        }
                        FingerprintPairingStep(
                            phoneName = phoneDisplayName,
                            authCancelled = authCancelled,
                            onVerify = { triggerFingerprint() },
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
                    )

                    PairingStep.AlreadyPaired -> PairingProblemStep(
                        icon = Icons.Outlined.LinkOff,
                        title = "Laptop already paired.",
                        subtitle = "Only one phone is allowed.",
                        body = errorMessage,
                        primaryLabel = "Back to scanner",
                        onPrimary = { retryScanning() },
                    )

                    else -> PairingProblemStep(
                        icon = Icons.Outlined.ErrorOutline,
                        title = "Pairing failed.",
                        subtitle = "We could not finish connecting.",
                        body = errorMessage.ifBlank { "Check your internet or Wi-Fi connection and scan again." },
                        primaryLabel = "Retry",
                        onPrimary = { retryScanning() },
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
) {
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
                .border(1.dp, LeashHairline, RoundedCornerShape(16.dp))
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

            HorizontalDivider(color = LeashHairline)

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
                desc = "Creates a signing key protected by your fingerprint. Your laptop accepts only one paired phone.",
            )
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(12.dp))
                .background(LeashCardOat)
                .clickable { onConfirmedChange(!confirmed) }
                .padding(horizontal = 8.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Checkbox(
                checked = confirmed,
                onCheckedChange = onConfirmedChange,
                colors = CheckboxDefaults.colors(checkedColor = LeashInk, checkmarkColor = LeashCanvas),
            )
            Text(
                text = "I have read this and want to use this phone",
                style = MaterialTheme.typography.bodyMedium,
                color = LeashInk,
                modifier = Modifier.padding(end = 8.dp),
            )
        }

        Button(
            onClick = onContinue,
            enabled = confirmed,
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 50.dp),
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

        if (!confirmed) {
            Text(
                text = "Check the confirmation box above to continue to the QR scanner.",
                style = MaterialTheme.typography.bodySmall,
                color = LeashMuted,
            )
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
    onToggleTorch: () -> Unit,
    onRequestPermission: () -> Unit,
    onBack: () -> Unit,
    onQrScanned: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .fillMaxSize()
            .background(Color.Black),
    ) {
        if (hasCameraPermission) {
            QrCameraView(
                torchEnabled = torchEnabled,
                scanKey = scanKey,
                onQrScanned = onQrScanned,
                modifier = Modifier.fillMaxSize(),
            )

            // Dark translucent scrim + framed center target
            Canvas(modifier = Modifier.fillMaxSize()) {
                val targetSize = size.minDimension * 0.66f
                val left = (size.width - targetSize) / 2f
                val top = (size.height - targetSize) / 2f - size.height * 0.04f
                val len = targetSize * 0.16f
                val stroke = 4.dp.toPx()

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
                    text = "Camera permission denied",
                    style = MaterialTheme.typography.headlineSmall,
                    color = LeashInk,
                    textAlign = TextAlign.Center,
                )
                Spacer(modifier = Modifier.height(8.dp))
                Text(
                    text = "Leash needs your camera only to scan the one-time pairing QR code shown on your Windows laptop.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = LeashMuted,
                    textAlign = TextAlign.Center,
                )
                Spacer(modifier = Modifier.height(24.dp))
                Button(
                    onClick = onRequestPermission,
                    modifier = Modifier.fillMaxWidth().heightIn(min = 50.dp),
                    shape = RoundedCornerShape(10.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = LeashInk, contentColor = LeashCanvas),
                ) {
                    Text("Allow camera")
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
                    .size(48.dp)
                    .clip(CircleShape)
                    .background(if (hasCameraPermission) Color.Black.copy(alpha = 0.55f) else LeashCardOat),
            ) {
                Icon(
                    imageVector = Icons.AutoMirrored.Outlined.ArrowBack,
                    contentDescription = "Back",
                    tint = if (hasCameraPermission) Color.White else LeashInk,
                )
            }

            if (hasCameraPermission) {
                IconButton(
                    onClick = onToggleTorch,
                    modifier = Modifier
                        .size(48.dp)
                        .clip(CircleShape)
                        .background(if (torchEnabled) LeashCanvas else Color.Black.copy(alpha = 0.55f)),
                ) {
                    Icon(
                        imageVector = if (torchEnabled) Icons.Outlined.FlashOn else Icons.Outlined.FlashOff,
                        contentDescription = if (torchEnabled) "Turn off torch" else "Turn on torch",
                        tint = if (torchEnabled) LeashInk else Color.White,
                    )
                }
            }
        }

        if (hasCameraPermission) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .align(Alignment.BottomCenter)
                    .padding(horizontal = 24.dp, vertical = 32.dp)
                    .clip(RoundedCornerShape(16.dp))
                    .background(Color.Black.copy(alpha = 0.65f))
                    .padding(16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(4.dp),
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
                    text = "Point at the QR code shown on your Windows 11 laptop. Codes rotate every 60 seconds.",
                    style = MaterialTheme.typography.bodySmall,
                    color = Color.White.copy(alpha = 0.85f),
                    textAlign = TextAlign.Center,
                )
            }
        }
    }
}

@Composable
private fun FingerprintPairingStep(
    phoneName: String,
    authCancelled: Boolean,
    onVerify: () -> Unit,
    onBackToScan: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(LeashCardOat)
            .border(1.dp, LeashHairline, RoundedCornerShape(16.dp))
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
            text = "Confirm with fingerprint",
            style = MaterialTheme.typography.headlineSmall,
            color = LeashInk,
            textAlign = TextAlign.Center,
        )
        Text(
            text = if (authCancelled) {
                "Verification was cancelled. Pairing will finish only after you confirm with your fingerprint or screen lock."
            } else {
                "Confirm it's you on $phoneName (or use your phone screen lock) to finish pairing securely."
            },
            style = MaterialTheme.typography.bodyMedium,
            color = LeashMuted,
            textAlign = TextAlign.Center,
        )
        Button(
            onClick = onVerify,
            modifier = Modifier.fillMaxWidth().heightIn(min = 50.dp),
            shape = RoundedCornerShape(10.dp),
            colors = ButtonDefaults.buttonColors(containerColor = LeashInk, contentColor = LeashCanvas),
        ) {
            Text(if (authCancelled) "Try again" else "Verify fingerprint")
        }
        OutlinedButton(
            onClick = onBackToScan,
            modifier = Modifier.fillMaxWidth().heightIn(min = 46.dp),
            shape = RoundedCornerShape(10.dp),
            border = androidx.compose.foundation.BorderStroke(1.dp, LeashStrongHairline),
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
            .border(1.dp, LeashHairline, RoundedCornerShape(16.dp))
            .padding(28.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        CircularProgressIndicator(color = LeashInk, strokeWidth = 3.dp, modifier = Modifier.size(40.dp))
        Text(
            text = "Finishing pairing…",
            style = MaterialTheme.typography.titleLarge,
            color = LeashInk,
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
            .border(1.dp, LeashHairline, RoundedCornerShape(16.dp))
            .padding(28.dp),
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
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(LeashCardOat)
            .border(1.dp, LeashHairline, RoundedCornerShape(16.dp))
            .padding(24.dp),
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
    }
}
