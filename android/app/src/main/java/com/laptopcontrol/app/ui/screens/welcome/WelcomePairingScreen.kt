package com.laptopcontrol.app.ui.screens.welcome

import android.Manifest
import android.content.pm.PackageManager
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
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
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
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.Fingerprint
import androidx.compose.material.icons.outlined.LaptopWindows
import androidx.compose.material.icons.outlined.PhotoCamera
import androidx.compose.material.icons.outlined.QrCodeScanner
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material.icons.outlined.Wifi
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.laptopcontrol.app.ui.components.LaptopLogo
import com.laptopcontrol.app.ui.model.PairingStep
import com.laptopcontrol.app.ui.theme.LaptopTheme
import com.laptopcontrol.app.ui.theme.Motion
import com.laptopcontrol.app.ui.theme.Spacing

private data class IntroSlide(
    val icon: ImageVector,
    val title: String,
    val body: String,
)

private val IntroSlides = listOf(
    IntroSlide(
        icon = Icons.Outlined.LaptopWindows,
        title = "Control your Windows 11 laptop",
        body = "Lock, sleep, restart, or shut down your laptop in seconds—plus view live CPU, RAM, battery, and temperature.",
    ),
    IntroSlide(
        icon = Icons.Outlined.Shield,
        title = "Private & hardware-protected",
        body = "Pair once with a short-lived QR code. Every command is signed with your Android Keystore and unlocked by your fingerprint.",
    ),
    IntroSlide(
        icon = Icons.Outlined.Wifi,
        title = "Works offline or anywhere",
        body = "Connect directly on local Wi-Fi or your phone hotspot without internet, and switch seamlessly to Cloudflare Worker relay when away.",
    ),
)

@Composable
fun WelcomePairingScreen(
    onPaired: () -> Unit,
    onSubmitPairing: ((rawQr: String, localAddr: String, tailscaleAddr: String, onDone: (Result<String>) -> Unit) -> Unit)? = null,
    initialStep: PairingStep = PairingStep.Intro,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    var step by remember { mutableStateOf(initialStep) }
    var slideIndex by remember { mutableIntStateOf(0) }
    var pairedHost by remember { mutableStateOf("StudioBook-16") }
    var pairingError by remember { mutableStateOf("Make sure your laptop and phone are on the same Wi-Fi (or Cloudflare Worker relay is active), refresh the QR code in the tray window, and try again.") }
    var hasCameraPermission by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED,
        )
    }
    var isRealPairing by remember { mutableStateOf(false) }
    var localAddr by remember { mutableStateOf("127.0.0.1:8443") }
    var tailscaleAddr by remember { mutableStateOf("") }
    var manualQr by remember { mutableStateOf("") }

    val permissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { granted ->
        hasCameraPermission = granted
        step = PairingStep.Scanning
    }

    fun submitQr(raw: String) {
        val submit = onSubmitPairing
        if (submit == null) {
            isRealPairing = false
            step = PairingStep.Connecting
            return
        }
        isRealPairing = true
        step = PairingStep.Connecting
        submit(raw, localAddr.trim(), tailscaleAddr.trim()) { result ->
            result.onSuccess { host ->
                pairedHost = host
                step = PairingStep.Success
            }.onFailure { err ->
                pairingError = err.message ?: "Pairing failed. Check the laptop address and QR token."
                step = PairingStep.Error
            }
        }
    }

    val ext = LaptopTheme.colors

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(Color.Transparent)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = Spacing.screenPadding, vertical = 24.dp),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                LaptopLogo(size = 36.dp)
                Spacer(modifier = Modifier.width(10.dp))
                Text(
                    text = "LaptopControl",
                    style = MaterialTheme.typography.titleMedium,
                    color = ext.textPrimary,
                )
            }
            if (step == PairingStep.Intro) {
                TextButton(
                    onClick = { step = PairingStep.Permission },
                    modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                ) {
                    Text("Skip")
                }
            }
        }

        Spacer(modifier = Modifier.height(24.dp))

        AnimatedContent(
            targetState = step,
            transitionSpec = { fadeIn(tween(Motion.STANDARD_MS)) togetherWith fadeOut(tween(Motion.FAST_MS)) },
            label = "pairing_step",
            modifier = Modifier.weight(1f, fill = false),
        ) { currentStep ->
            when (currentStep) {
                PairingStep.Intro -> IntroStepContent(
                    slide = IntroSlides[slideIndex],
                    slideIndex = slideIndex,
                    slideCount = IntroSlides.size,
                    onNext = {
                        if (slideIndex < IntroSlides.lastIndex) {
                            slideIndex++
                        } else {
                            step = PairingStep.Permission
                        }
                    },
                    onBack = if (slideIndex > 0) ({ slideIndex-- }) else null,
                )
                PairingStep.Permission -> PermissionStepContent(
                    onGrant = {
                        if (hasCameraPermission || onSubmitPairing == null) {
                            step = PairingStep.Scanning
                        } else {
                            permissionLauncher.launch(Manifest.permission.CAMERA)
                        }
                    },
                    onBack = { step = PairingStep.Intro },
                )
                PairingStep.Scanning -> QrScannerStepContent(
                    useLiveCamera = hasCameraPermission && onSubmitPairing != null,
                    localAddress = localAddr,
                    tailscaleAddress = tailscaleAddr,
                    manualQr = manualQr,
                    onLocalAddressChange = { localAddr = it },
                    onTailscaleAddressChange = { tailscaleAddr = it },
                    onManualQrChange = { manualQr = it },
                    onQrScanned = { raw -> submitQr(raw) },
                    onSimulateSuccess = {
                        if (manualQr.isNotBlank() && onSubmitPairing != null) {
                            submitQr(manualQr)
                        } else {
                            isRealPairing = false
                            step = PairingStep.Connecting
                        }
                    },
                    onSimulateError = {
                        isRealPairing = false
                        step = PairingStep.Error
                    },
                    onCancel = { step = PairingStep.Permission },
                )
                PairingStep.Connecting -> PairingProgressContent(
                    isRealPairing = isRealPairing,
                    onComplete = { step = PairingStep.Success },
                    onFail = { step = PairingStep.Error },
                )
                PairingStep.Success -> PairingSuccessContent(
                    hostName = pairedHost,
                    onContinue = onPaired,
                )
                PairingStep.Error -> PairingErrorContent(
                    message = pairingError,
                    onRetry = { step = PairingStep.Scanning },
                    onBack = { step = PairingStep.Intro },
                )
            }
        }

        Spacer(modifier = Modifier.height(16.dp))
    }
}

@Composable
private fun IntroStepContent(
    slide: IntroSlide,
    slideIndex: Int,
    slideCount: Int,
    onNext: () -> Unit,
    onBack: (() -> Unit)?,
) {
    val ext = LaptopTheme.colors
    Column(
        modifier = Modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(24.dp),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(240.dp)
                .clip(RoundedCornerShape(Spacing.cardCorner))
                .background(ext.glassFill)
                .border(1.dp, ext.outlineSubtle, RoundedCornerShape(Spacing.cardCorner)),
            contentAlignment = Alignment.Center,
        ) {
            Box(
                modifier = Modifier
                    .size(96.dp)
                    .clip(CircleShape)
                    .background(MaterialTheme.colorScheme.primaryContainer),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = slide.icon,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.size(48.dp),
                )
            }
        }

        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = slide.title,
                style = MaterialTheme.typography.headlineSmall,
                color = ext.textPrimary,
                textAlign = TextAlign.Center,
            )
            Text(
                text = slide.body,
                style = MaterialTheme.typography.bodyLarge,
                color = ext.textSecondary,
                textAlign = TextAlign.Center,
            )
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            repeat(slideCount) { index ->
                val active = index == slideIndex
                Box(
                    modifier = Modifier
                        .height(8.dp)
                        .width(if (active) 24.dp else 8.dp)
                        .clip(CircleShape)
                        .background(
                            if (active) MaterialTheme.colorScheme.primary else ext.outlineSubtle,
                        ),
                )
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (onBack != null) {
                OutlinedButton(
                    onClick = onBack,
                    modifier = Modifier
                        .weight(1f)
                        .height(52.dp),
                    shape = RoundedCornerShape(Spacing.buttonCorner),
                ) {
                    Text("Back")
                }
            }
            Button(
                onClick = onNext,
                modifier = Modifier
                    .weight(1f)
                    .height(52.dp),
                shape = RoundedCornerShape(Spacing.buttonCorner),
            ) {
                Text(if (slideIndex == slideCount - 1) "Scan laptop QR" else "Continue")
            }
        }
    }
}

@Composable
private fun PermissionStepContent(
    onGrant: () -> Unit,
    onBack: () -> Unit,
) {
    val ext = LaptopTheme.colors
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Spacing.cardCorner))
            .background(ext.glassFill)
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Box(
            modifier = Modifier
                .size(64.dp)
                .clip(CircleShape)
                .background(MaterialTheme.colorScheme.primaryContainer),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.Outlined.PhotoCamera,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.primary,
                modifier = Modifier.size(32.dp),
            )
        }
        Text(
            text = "Camera permission needed",
            style = MaterialTheme.typography.headlineSmall,
            color = ext.textPrimary,
            textAlign = TextAlign.Center,
        )
        Text(
            text = "LaptopControl uses your camera only to scan the one-time pairing QR code shown on your Windows laptop. No video is recorded or uploaded.",
            style = MaterialTheme.typography.bodyMedium,
            color = ext.textSecondary,
            textAlign = TextAlign.Center,
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(14.dp))
                .background(ext.raisedSurface)
                .padding(12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Icon(
                imageVector = Icons.Outlined.Fingerprint,
                contentDescription = null,
                tint = ext.success,
                modifier = Modifier.size(20.dp),
            )
            Text(
                text = "You will also verify with your fingerprint before pairing keys are stored.",
                style = MaterialTheme.typography.bodySmall,
                color = ext.textSecondary,
            )
        }
        Spacer(modifier = Modifier.height(4.dp))
        Button(
            onClick = onGrant,
            modifier = Modifier
                .fillMaxWidth()
                .height(52.dp),
            shape = RoundedCornerShape(Spacing.buttonCorner),
        ) {
            Text("Allow camera & scan QR")
        }
        TextButton(
            onClick = onBack,
            modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
        ) {
            Text("Back to intro")
        }
    }
}

@Composable
private fun QrScannerStepContent(
    useLiveCamera: Boolean,
    localAddress: String,
    tailscaleAddress: String,
    manualQr: String,
    onLocalAddressChange: (String) -> Unit,
    onTailscaleAddressChange: (String) -> Unit,
    onManualQrChange: (String) -> Unit,
    onQrScanned: (String) -> Unit,
    onSimulateSuccess: () -> Unit,
    onSimulateError: () -> Unit,
    onCancel: () -> Unit,
) {
    val ext = LaptopTheme.colors
    val primary = MaterialTheme.colorScheme.primary

    Column(
        modifier = Modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = "Scan pairing QR code",
            style = MaterialTheme.typography.headlineSmall,
            color = ext.textPrimary,
        )
        Text(
            text = "Open LaptopControl on your Windows 11 laptop and align the QR code inside the frame.",
            style = MaterialTheme.typography.bodyMedium,
            color = ext.textSecondary,
            textAlign = TextAlign.Center,
        )

        Box(
            modifier = Modifier
                .fillMaxWidth(0.66f)
                .aspectRatio(1f)
                .clip(RoundedCornerShape(24.dp))
                .background(ext.raisedSurface)
                .border(1.dp, ext.outlineSubtle, RoundedCornerShape(24.dp)),
            contentAlignment = Alignment.Center,
        ) {
            if (useLiveCamera) {
                QrCameraView(
                    onQrScanned = onQrScanned,
                    modifier = Modifier.fillMaxSize(),
                )
            } else {
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = Icons.Outlined.QrCodeScanner,
                        contentDescription = "QR viewfinder",
                        tint = primary.copy(alpha = 0.7f),
                        modifier = Modifier.size(64.dp),
                    )
                    Text(
                        text = "Camera preview unavailable",
                        style = MaterialTheme.typography.bodySmall,
                        color = ext.textSecondary,
                    )
                }
            }
            Canvas(modifier = Modifier.fillMaxSize().padding(24.dp)) {
                val w = size.width
                val h = size.height
                val len = w * 0.18f
                val stroke = 4.dp.toPx()

                drawLine(primary, Offset(0f, 0f), Offset(len, 0f), stroke, StrokeCap.Round)
                drawLine(primary, Offset(0f, 0f), Offset(0f, len), stroke, StrokeCap.Round)
                drawLine(primary, Offset(w, 0f), Offset(w - len, 0f), stroke, StrokeCap.Round)
                drawLine(primary, Offset(w, 0f), Offset(w, len), stroke, StrokeCap.Round)
                drawLine(primary, Offset(0f, h), Offset(len, h), stroke, StrokeCap.Round)
                drawLine(primary, Offset(0f, h), Offset(0f, h - len), stroke, StrokeCap.Round)
                drawLine(primary, Offset(w, h), Offset(w - len, h), stroke, StrokeCap.Round)
                drawLine(primary, Offset(w, h), Offset(w, h - len), stroke, StrokeCap.Round)
            }
        }

        OutlinedTextField(
            value = localAddress,
            onValueChange = onLocalAddressChange,
            label = { Text("Laptop local IP:port") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = tailscaleAddress,
            onValueChange = onTailscaleAddressChange,
            label = { Text("Cloudflare Worker URL (optional)") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = manualQr,
            onValueChange = onManualQrChange,
            label = { Text("Or paste lc://pair?… token") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )

        if (manualQr.isNotBlank()) {
            Button(
                onClick = onSimulateSuccess,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(50.dp),
                shape = RoundedCornerShape(Spacing.buttonCorner),
            ) {
                Text("Pair now")
            }
        }
        TextButton(
            onClick = onCancel,
            modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
        ) {
            Text("Cancel")
        }
    }
}

@Composable
private fun PairingProgressContent(
    isRealPairing: Boolean,
    onComplete: () -> Unit,
    onFail: () -> Unit,
) {
    val ext = LaptopTheme.colors
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Spacing.cardCorner))
            .background(ext.glassFill)
            .padding(28.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        CircularProgressIndicator(
            color = MaterialTheme.colorScheme.primary,
            strokeWidth = 3.5.dp,
            modifier = Modifier.size(44.dp),
        )
        Text(
            text = "Pinning laptop certificate…",
            style = MaterialTheme.typography.titleMedium,
            color = ext.textPrimary,
        )
        Text(
            text = "Verifying the one-time token and generating your phone's Keystore signing key.",
            style = MaterialTheme.typography.bodyMedium,
            color = ext.textSecondary,
            textAlign = TextAlign.Center,
        )
        if (!isRealPairing) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                OutlinedButton(
                    onClick = onFail,
                    modifier = Modifier.weight(1f).height(48.dp),
                    shape = RoundedCornerShape(Spacing.buttonCorner),
                ) { Text("Test error") }
                Button(
                    onClick = onComplete,
                    modifier = Modifier.weight(1f).height(48.dp),
                    shape = RoundedCornerShape(Spacing.buttonCorner),
                ) { Text("Finish") }
            }
        }
    }
}

@Composable
private fun PairingSuccessContent(
    hostName: String,
    onContinue: () -> Unit,
) {
    val ext = LaptopTheme.colors
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Spacing.cardCorner))
            .background(ext.glassFill)
            .padding(28.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Box(
            modifier = Modifier
                .size(68.dp)
                .clip(CircleShape)
                .background(ext.successContainer),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.Outlined.CheckCircle,
                contentDescription = "Paired",
                tint = ext.success,
                modifier = Modifier.size(38.dp),
            )
        }
        Text(
            text = "Paired with $hostName",
            style = MaterialTheme.typography.headlineSmall,
            color = ext.textPrimary,
            textAlign = TextAlign.Center,
        )
        Text(
            text = "Certificate pinned and signing key protected by your fingerprint. Next time you open the app, it will unlock automatically.",
            style = MaterialTheme.typography.bodyMedium,
            color = ext.textSecondary,
            textAlign = TextAlign.Center,
        )
        Spacer(modifier = Modifier.height(4.dp))
        Button(
            onClick = onContinue,
            modifier = Modifier.fillMaxWidth().height(52.dp),
            shape = RoundedCornerShape(Spacing.buttonCorner),
        ) {
            Text("Continue to app")
        }
    }
}

@Composable
private fun PairingErrorContent(
    message: String,
    onRetry: () -> Unit,
    onBack: () -> Unit,
) {
    val ext = LaptopTheme.colors
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Spacing.cardCorner))
            .background(ext.glassFill)
            .padding(28.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Box(
            modifier = Modifier
                .size(68.dp)
                .clip(CircleShape)
                .background(ext.dangerContainer),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = Icons.Outlined.ErrorOutline,
                contentDescription = "Pairing failed",
                tint = ext.danger,
                modifier = Modifier.size(38.dp),
            )
        }
        Text(
            text = "Pairing failed",
            style = MaterialTheme.typography.headlineSmall,
            color = ext.textPrimary,
            textAlign = TextAlign.Center,
        )
        Text(
            text = message,
            style = MaterialTheme.typography.bodyMedium,
            color = ext.textSecondary,
            textAlign = TextAlign.Center,
        )
        Button(
            onClick = onRetry,
            modifier = Modifier.fillMaxWidth().height(52.dp),
            shape = RoundedCornerShape(Spacing.buttonCorner),
        ) {
            Text("Scan again")
        }
        TextButton(
            onClick = onBack,
            modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
        ) {
            Text("Back to start")
        }
    }
}
