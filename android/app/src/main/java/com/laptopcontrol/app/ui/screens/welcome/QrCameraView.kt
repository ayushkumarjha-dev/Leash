package com.laptopcontrol.app.ui.screens.welcome

import android.os.SystemClock
import android.util.Size
import android.view.View
import androidx.annotation.OptIn
import androidx.camera.core.Camera
import androidx.camera.core.CameraSelector
import androidx.camera.core.ExperimentalGetImage
import androidx.camera.core.ImageAnalysis
import androidx.camera.core.Preview
import androidx.camera.core.resolutionselector.ResolutionSelector
import androidx.camera.core.resolutionselector.ResolutionStrategy
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.google.mlkit.vision.barcode.BarcodeScannerOptions
import com.google.mlkit.vision.barcode.BarcodeScanning
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.common.InputImage
import com.laptopcontrol.app.R
import com.laptopcontrol.app.network.QrPayloadParser
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong

/**
 * Live CameraX preview + ML Kit QR scanner with safe parsing, error reporting,
 * accessible PreviewView label, torch control, and clean reset on retry.
 */
@OptIn(ExperimentalGetImage::class)
@Composable
fun QrCameraView(
    torchEnabled: Boolean,
    scanKey: Int = 0,
    onQrScanned: (String) -> Unit,
    onInvalidQr: () -> Unit = {},
    onCameraError: (String) -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val lifecycleOwner = LocalLifecycleOwner.current
    val emitted = remember { AtomicBoolean(false) }
    val lastInvalidNoticeMs = remember { AtomicLong(0L) }
    var cameraRef by remember { mutableStateOf<Camera?>(null) }
    val executor = remember { Executors.newSingleThreadExecutor() }
    val scanner = remember {
        val options = BarcodeScannerOptions.Builder()
            .setBarcodeFormats(Barcode.FORMAT_QR_CODE)
            .build()
        BarcodeScanning.getClient(options)
    }

    LaunchedEffect(scanKey) {
        emitted.set(false)
    }

    LaunchedEffect(torchEnabled, cameraRef) {
        runCatching { cameraRef?.cameraControl?.enableTorch(torchEnabled) }
    }

    DisposableEffect(Unit) {
        onDispose {
            runCatching { cameraRef?.cameraControl?.enableTorch(false) }
            runCatching { scanner.close() }
            executor.shutdown()
        }
    }

    AndroidView(
        modifier = modifier,
        factory = { ctx ->
            val previewView = PreviewView(ctx).apply {
                scaleType = PreviewView.ScaleType.FILL_CENTER
                contentDescription = ctx.getString(R.string.qr_viewfinder_desc)
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_YES
            }
            val providerFuture = ProcessCameraProvider.getInstance(ctx)
            providerFuture.addListener(
                {
                    val cameraProvider = runCatching { providerFuture.get() }.getOrElse {
                        onCameraError("Could not start camera preview. Try entering the pairing code manually.")
                        return@addListener
                    }
                    val preview = Preview.Builder().build().also {
                        it.setSurfaceProvider(previewView.surfaceProvider)
                    }
                    val resolutionSelector = ResolutionSelector.Builder()
                        .setResolutionStrategy(
                            ResolutionStrategy(
                                Size(1280, 720),
                                ResolutionStrategy.FALLBACK_RULE_CLOSEST_HIGHER_THEN_LOWER,
                            ),
                        )
                        .build()
                    val analysis = ImageAnalysis.Builder()
                        .setResolutionSelector(resolutionSelector)
                        .setBackpressureStrategy(ImageAnalysis.STRATEGY_KEEP_ONLY_LATEST)
                        .build()
                    analysis.setAnalyzer(executor) { imageProxy ->
                        val mediaImage = imageProxy.image
                        if (mediaImage == null || emitted.get()) {
                            imageProxy.close()
                            return@setAnalyzer
                        }
                        val image = InputImage.fromMediaImage(
                            mediaImage,
                            imageProxy.imageInfo.rotationDegrees,
                        )
                        scanner.process(image)
                            .addOnSuccessListener { barcodes ->
                                val rawValues = barcodes.mapNotNull { it.rawValue }
                                if (rawValues.isEmpty()) return@addOnSuccessListener
                                val validRaw = rawValues.firstOrNull { value ->
                                    runCatching { QrPayloadParser.parse(value) != null }.getOrDefault(false)
                                }
                                if (validRaw != null && emitted.compareAndSet(false, true)) {
                                    onQrScanned(validRaw)
                                } else if (!emitted.get()) {
                                    val now = SystemClock.elapsedRealtime()
                                    val prev = lastInvalidNoticeMs.get()
                                    if (now - prev >= 2_000L && lastInvalidNoticeMs.compareAndSet(prev, now)) {
                                        onInvalidQr()
                                    }
                                }
                            }
                            .addOnCompleteListener {
                                imageProxy.close()
                            }
                    }

                    runCatching {
                        cameraProvider.unbindAll()
                        val bound = cameraProvider.bindToLifecycle(
                            lifecycleOwner,
                            CameraSelector.DEFAULT_BACK_CAMERA,
                            preview,
                            analysis,
                        )
                        cameraRef = bound
                    }.onFailure {
                        onCameraError("Camera unavailable on this device. You can enter the pairing code manually.")
                    }
                },
                ContextCompat.getMainExecutor(ctx),
            )
            previewView
        },
    )
}
