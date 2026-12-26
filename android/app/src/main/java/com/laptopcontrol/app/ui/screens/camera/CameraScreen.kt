package com.laptopcontrol.app.ui.screens.camera

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTransformGestures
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
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.PhotoCamera
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Security
import androidx.compose.material.icons.outlined.WarningAmber
import androidx.compose.material.icons.outlined.ZoomIn
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.laptopcontrol.app.ui.components.EmptyStateCard
import com.laptopcontrol.app.ui.components.ErrorStateCard
import com.laptopcontrol.app.ui.components.LoadingStateCard
import com.laptopcontrol.app.ui.components.OfflineBanner
import com.laptopcontrol.app.ui.components.StatusBadge
import com.laptopcontrol.app.ui.model.CapturedPhoto
import com.laptopcontrol.app.ui.model.MainUiState
import com.laptopcontrol.app.ui.model.PhotoFilter
import com.laptopcontrol.app.ui.model.PhotoSource
import com.laptopcontrol.app.ui.model.ScreenDataMode
import com.laptopcontrol.app.ui.theme.LaptopTheme
import com.laptopcontrol.app.ui.theme.Spacing

@Composable
fun CameraScreen(
    uiState: MainUiState,
    onSelectFilter: (PhotoFilter) -> Unit,
    onTakePhoto: () -> Unit,
    onSavePhoto: (CapturedPhoto) -> Unit,
    onDeletePhoto: (CapturedPhoto) -> Unit,
    onRetry: () -> Unit,
    photoBitmaps: Map<String, ImageBitmap> = emptyMap(),
    onRequestPhotoLoad: (String) -> Unit = {},
    onRefresh: () -> Unit = {},
    onVerifyBeforeView: ((CapturedPhoto, onAllowed: () -> Unit) -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val ext = LaptopTheme.colors
    val laptop = uiState.laptop
    val isOffline = uiState.dataMode == ScreenDataMode.Offline || !laptop.isOnline
    val controlsEnabled = uiState.dataMode == ScreenDataMode.Online && laptop.isOnline && !uiState.isCapturingPhoto
    var previewPhoto by remember { mutableStateOf<CapturedPhoto?>(null) }

    val filteredPhotos = remember(uiState.photos, uiState.photoFilter) {
        when (uiState.photoFilter) {
            PhotoFilter.All -> uiState.photos
            PhotoFilter.Manual -> uiState.photos.filter { it.source == PhotoSource.Manual }
            PhotoFilter.WrongPassword -> uiState.photos.filter { it.source == PhotoSource.WrongPassword }
        }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(Color.Transparent)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = Spacing.screenPadding, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Camera",
                    style = MaterialTheme.typography.headlineMedium,
                    color = ext.textPrimary,
                )
                Text(
                    text = "Laptop always shows a notice when a photo is taken",
                    style = MaterialTheme.typography.bodySmall,
                    color = ext.textSecondary,
                )
            }
            IconButton(onClick = onRefresh, enabled = !isOffline) {
                Icon(
                    imageVector = Icons.Outlined.Refresh,
                    contentDescription = "Refresh photos",
                    tint = MaterialTheme.colorScheme.primary,
                )
            }
        }

        if (uiState.dataMode == ScreenDataMode.Loading) {
            LoadingStateCard("Loading encrypted photo gallery…")
            return@Column
        }
        if (uiState.dataMode == ScreenDataMode.Error) {
            ErrorStateCard(
                title = "Camera unavailable",
                message = "Windows denied camera access while the screen was locked, or the webcam is in use by another app.",
                onAction = onRetry,
            )
            return@Column
        }
        if (isOffline) {
            OfflineBanner(
                lastSeenLabel = laptop.lastSeenLabel,
                reason = "Taking new photos is disabled while offline. Cached photos remain viewable.",
                onRetry = onRetry,
            )
        }

        // Primary Take photo card
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(Spacing.cardCorner))
                .background(ext.glassFill)
                .border(1.dp, ext.outlineSubtle, RoundedCornerShape(Spacing.cardCorner))
                .padding(Spacing.cardPadding),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(48.dp)
                        .clip(CircleShape)
                        .background(MaterialTheme.colorScheme.primaryContainer),
                    contentAlignment = Alignment.Center,
                ) {
                    if (uiState.isCapturingPhoto) {
                        CircularProgressIndicator(
                            color = MaterialTheme.colorScheme.primary,
                            strokeWidth = 2.5.dp,
                            modifier = Modifier.size(24.dp),
                        )
                    } else {
                        Icon(
                            imageVector = Icons.Outlined.PhotoCamera,
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.primary,
                            modifier = Modifier.size(24.dp),
                        )
                    }
                }
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = if (uiState.isCapturingPhoto) "Capturing photo…" else "Capture a single photo",
                        style = MaterialTheme.typography.titleMedium,
                        color = ext.textPrimary,
                    )
                    Text(
                        text = "Encrypted on arrival · Auto-deletes after ${uiState.photoRetentionDays} days",
                        style = MaterialTheme.typography.bodySmall,
                        color = ext.textSecondary,
                    )
                }
            }

            Button(
                onClick = onTakePhoto,
                enabled = controlsEnabled,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(54.dp),
                shape = RoundedCornerShape(Spacing.buttonCorner),
            ) {
                Icon(Icons.Outlined.PhotoCamera, contentDescription = null, modifier = Modifier.size(20.dp))
                Spacer(modifier = Modifier.width(8.dp))
                Text(if (uiState.isCapturingPhoto) "Taking photo…" else "Take photo")
            }

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    imageVector = Icons.Outlined.Info,
                    contentDescription = null,
                    tint = ext.textTertiary,
                    modifier = Modifier.size(16.dp),
                )
                Text(
                    text = "Wrong-password alerts use Windows Security Event ID 4625.",
                    style = MaterialTheme.typography.bodySmall,
                    color = ext.textTertiary,
                )
            }
        }

        // Gallery filters
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Gallery",
                style = MaterialTheme.typography.titleMedium,
                color = ext.textPrimary,
            )
            Text(
                text = "${filteredPhotos.size} photos",
                style = MaterialTheme.typography.bodySmall,
                color = ext.textSecondary,
            )
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            PhotoFilter.entries.forEach { filter ->
                FilterChip(
                    selected = uiState.photoFilter == filter,
                    onClick = { onSelectFilter(filter) },
                    label = { Text(filter.label) },
                )
            }
        }

        if (uiState.dataMode == ScreenDataMode.Empty || filteredPhotos.isEmpty()) {
            EmptyStateCard(
                title = "No photos in this view",
                message = "Take a photo manually or wait for a wrong Windows login password event.",
                actionLabel = if (isOffline) null else "Take first photo",
                onAction = if (isOffline) null else onTakePhoto,
            )
        } else {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                filteredPhotos.forEach { photo ->
                    LaunchedEffect(photo.id) {
                        onRequestPhotoLoad(photo.id)
                    }
                    PhotoGalleryCard(
                        photo = photo,
                        bitmap = photoBitmaps[photo.id],
                        onOpen = {
                            val gate = onVerifyBeforeView
                            if (gate != null) {
                                gate(photo) { previewPhoto = photo }
                            } else {
                                previewPhoto = photo
                            }
                        },
                        onSave = { onSavePhoto(photo) },
                        onDelete = { onDeletePhoto(photo) },
                    )
                }
            }
        }

        Spacer(modifier = Modifier.height(8.dp))
    }

    previewPhoto?.let { photo ->
        PhotoPreviewDialog(
            photo = photo,
            bitmap = photoBitmaps[photo.id],
            onDismiss = { previewPhoto = null },
            onSave = { onSavePhoto(photo) },
            onDelete = {
                onDeletePhoto(photo)
                previewPhoto = null
            },
        )
    }
}

@Composable
private fun PhotoPlaceholderArtwork(
    source: PhotoSource,
    modifier: Modifier = Modifier,
) {
    val isAlert = source == PhotoSource.WrongPassword
    val gradient = if (isAlert) {
        Brush.linearGradient(listOf(Color(0xFF3A1D24), Color(0xFF1A2230)))
    } else {
        Brush.linearGradient(listOf(Color(0xFF1A3048), Color(0xFF13222F)))
    }
    Box(
        modifier = modifier.background(gradient),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Icon(
                imageVector = if (isAlert) Icons.Outlined.Security else Icons.Outlined.PhotoCamera,
                contentDescription = null,
                tint = if (isAlert) Color(0xFFFF8A96) else Color(0xFF7CC0FF),
                modifier = Modifier.size(32.dp),
            )
            Text(
                text = if (isAlert) "Login Alert Snapshot" else "Webcam Snapshot",
                style = MaterialTheme.typography.labelMedium,
                color = Color.White.copy(alpha = 0.85f),
            )
        }
    }
}

@Composable
private fun PhotoGalleryCard(
    photo: CapturedPhoto,
    bitmap: ImageBitmap?,
    onOpen: () -> Unit,
    onSave: () -> Unit,
    onDelete: () -> Unit,
) {
    val ext = LaptopTheme.colors
    val isAlert = photo.source == PhotoSource.WrongPassword

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Spacing.cardCorner))
            .background(ext.glassFill)
            .border(1.dp, ext.outlineSubtle, RoundedCornerShape(Spacing.cardCorner))
            .clickable(onClick = onOpen),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(16f / 9f)
                .clip(RoundedCornerShape(topStart = Spacing.cardCorner, topEnd = Spacing.cardCorner)),
        ) {
            if (bitmap != null) {
                Image(
                    bitmap = bitmap,
                    contentDescription = "${photo.source.label} photo from ${photo.timestampLabel}",
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                )
            } else {
                PhotoPlaceholderArtwork(photo.source, Modifier.fillMaxSize())
            }
            StatusBadge(
                label = photo.source.label,
                icon = if (isAlert) Icons.Outlined.WarningAmber else Icons.Outlined.PhotoCamera,
                tint = if (isAlert) ext.danger else MaterialTheme.colorScheme.primary,
                containerColor = if (isAlert) ext.dangerContainer.copy(alpha = 0.92f) else MaterialTheme.colorScheme.primaryContainer.copy(alpha = 0.92f),
                modifier = Modifier
                    .align(Alignment.TopStart)
                    .padding(12.dp),
            )
            Box(
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(12.dp)
                    .size(36.dp)
                    .clip(CircleShape)
                    .background(Color.Black.copy(alpha = 0.45f)),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    imageVector = Icons.Outlined.ZoomIn,
                    contentDescription = "Preview and zoom photo",
                    tint = Color.White,
                    modifier = Modifier.size(18.dp),
                )
            }
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = photo.timestampLabel,
                    style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = ext.textPrimary,
                )
                Text(
                    text = "${photo.cameraStatusNote} · ${photo.sizeLabel}",
                    style = MaterialTheme.typography.bodySmall,
                    color = ext.textSecondary,
                )
            }
            Row {
                IconButton(onClick = onSave) {
                    Icon(
                        imageVector = Icons.Outlined.Download,
                        contentDescription = if (photo.isSaved) "Saved" else "Save photo",
                        tint = if (photo.isSaved) ext.success else ext.textSecondary,
                    )
                }
                IconButton(onClick = onDelete) {
                    Icon(
                        imageVector = Icons.Outlined.DeleteOutline,
                        contentDescription = "Delete photo",
                        tint = ext.danger,
                    )
                }
            }
        }
    }
}

@Composable
private fun PhotoPreviewDialog(
    photo: CapturedPhoto,
    bitmap: ImageBitmap?,
    onDismiss: () -> Unit,
    onSave: () -> Unit,
    onDelete: () -> Unit,
) {
    val ext = LaptopTheme.colors
    var scale by remember { mutableFloatStateOf(1f) }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(Color(0xFF070A0E))
                .padding(20.dp),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column {
                    Text(
                        text = photo.timestampLabel,
                        style = MaterialTheme.typography.titleMedium,
                        color = Color.White,
                    )
                    Text(
                        text = "${photo.source.label} · Pinch to zoom (${"%.1f".format(scale)}×)",
                        style = MaterialTheme.typography.bodySmall,
                        color = Color.White.copy(alpha = 0.7f),
                    )
                }
                IconButton(onClick = onDismiss) {
                    Icon(Icons.Outlined.Close, contentDescription = "Close preview", tint = Color.White)
                }
            }

            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(4f / 3f)
                    .clip(RoundedCornerShape(20.dp))
                    .pointerInput(Unit) {
                        detectTransformGestures { _, _, zoom, _ ->
                            scale = (scale * zoom).coerceIn(1f, 3f)
                        }
                    }
                    .graphicsLayer(scaleX = scale, scaleY = scale),
            ) {
                if (bitmap != null) {
                    Image(
                        bitmap = bitmap,
                        contentDescription = "${photo.source.label} photo preview",
                        contentScale = ContentScale.Fit,
                        modifier = Modifier.fillMaxSize(),
                    )
                } else {
                    PhotoPlaceholderArtwork(photo.source, Modifier.fillMaxSize())
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                OutlinedButton(
                    onClick = onSave,
                    modifier = Modifier.weight(1f).heightIn(min = 50.dp),
                    shape = RoundedCornerShape(Spacing.buttonCorner),
                ) {
                    Icon(Icons.Outlined.Download, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(if (photo.isSaved) "Saved" else "Save")
                }
                Button(
                    onClick = onDelete,
                    modifier = Modifier.weight(1f).heightIn(min = 50.dp),
                    shape = RoundedCornerShape(Spacing.buttonCorner),
                    colors = androidx.compose.material3.ButtonDefaults.buttonColors(containerColor = ext.danger),
                ) {
                    Icon(Icons.Outlined.DeleteOutline, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(modifier = Modifier.width(8.dp))
                    Text("Delete")
                }
            }
        }
    }
}
