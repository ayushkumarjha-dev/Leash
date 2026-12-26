package com.laptopcontrol.app.ui.screens.camera

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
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
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.PhotoCamera
import androidx.compose.material.icons.outlined.RadioButtonUnchecked
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Schedule
import androidx.compose.material.icons.outlined.WarningAmber
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.laptopcontrol.app.ui.components.LeashEditorialHeading
import com.laptopcontrol.app.ui.model.CapturedPhoto
import com.laptopcontrol.app.ui.model.MainUiState
import com.laptopcontrol.app.ui.model.PhotoFilter
import com.laptopcontrol.app.ui.model.PhotoSource
import com.laptopcontrol.app.ui.model.ScreenDataMode
import com.laptopcontrol.app.ui.theme.LeashCanvas
import com.laptopcontrol.app.ui.theme.LeashCardOat
import com.laptopcontrol.app.ui.theme.LeashHairline
import com.laptopcontrol.app.ui.theme.LeashInk
import com.laptopcontrol.app.ui.theme.LeashMuted
import com.laptopcontrol.app.ui.theme.LeashStrongHairline
import com.laptopcontrol.app.ui.theme.LeashStrongSurface
import com.laptopcontrol.app.ui.theme.StatusAmber
import com.laptopcontrol.app.ui.theme.StatusRed
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale

@Composable
fun CameraScreen(
    uiState: MainUiState,
    onSelectFilter: (PhotoFilter) -> Unit,
    onTakePhoto: () -> Unit,
    onSavePhoto: (CapturedPhoto) -> Unit,
    onDeletePhotos: (List<String>) -> Unit,
    onRetry: () -> Unit,
    photoBitmaps: Map<String, ImageBitmap> = emptyMap(),
    onRequestPhotoLoad: (String) -> Unit = {},
    onRefresh: () -> Unit = {},
    onVerifyBeforeView: ((CapturedPhoto, onAllowed: () -> Unit) -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val isOnline = uiState.dataMode == ScreenDataMode.Online && uiState.laptop.isOnline
    val canCapture = isOnline && !uiState.isCapturingPhoto

    var selectionMode by remember { mutableStateOf(false) }
    var selectedIds by remember { mutableStateOf<Set<String>>(emptySet()) }
    var confirmDeleteIds by remember { mutableStateOf<List<String>?>(null) }
    var pagerStartIndex by remember { mutableStateOf<Int?>(null) }

    val filteredPhotos = remember(uiState.photos, uiState.photoFilter) {
        when (uiState.photoFilter) {
            PhotoFilter.All -> uiState.photos
            PhotoFilter.Manual -> uiState.photos.filter { it.source == PhotoSource.Manual }
            PhotoFilter.WrongPassword -> uiState.photos.filter { it.source == PhotoSource.WrongPassword }
        }
    }

    val newestPhoto = filteredPhotos.firstOrNull()
    val groupedOlder = remember(filteredPhotos) {
        val older = if (filteredPhotos.size > 1) filteredPhotos.drop(1) else emptyList()
        groupPhotosByDate(older)
    }

    // Permanent delete confirmation dialog
    confirmDeleteIds?.let { ids ->
        AlertDialog(
            onDismissRequest = { confirmDeleteIds = null },
            containerColor = LeashCanvas,
            title = {
                Text(
                    text = if (ids.size == 1) "Delete photo permanently?" else "Delete ${ids.size} photos permanently?",
                    color = LeashInk,
                )
            },
            text = {
                Text(
                    text = if (isOnline) {
                        "Deletion is permanent on both this phone and your laptop. This cannot be undone."
                    } else {
                        "Deletion is permanent on both this phone and your laptop. Because your laptop is offline, items will be marked Pending delete and removed automatically when reconnected."
                    },
                    color = LeashMuted,
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        onDeletePhotos(ids)
                        confirmDeleteIds = null
                        selectedIds = emptySet()
                        selectionMode = false
                        pagerStartIndex = null
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = StatusRed, contentColor = LeashCanvas),
                    shape = RoundedCornerShape(10.dp),
                ) {
                    Text("Delete permanently")
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmDeleteIds = null }) {
                    Text("Cancel", color = LeashInk)
                }
            },
        )
    }

    // Full-screen HorizontalPager viewer with pinch-zoom
    pagerStartIndex?.let { startIdx ->
        if (filteredPhotos.isNotEmpty()) {
            FullScreenPhotoPagerDialog(
                photos = filteredPhotos,
                initialIndex = startIdx.coerceIn(0, filteredPhotos.lastIndex),
                photoBitmaps = photoBitmaps,
                onRequestPhotoLoad = onRequestPhotoLoad,
                onDismiss = { pagerStartIndex = null },
                onSave = onSavePhoto,
                onDelete = { photo -> confirmDeleteIds = listOf(photo.id) },
            )
        }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(LeashCanvas)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp, vertical = 18.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        // Header
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                LeashEditorialHeading(
                    leadBold = "Camera.",
                    statementSerif = "Snapshots on demand.",
                )
                Text(
                    text = "Your laptop always shows a notice for every capture.",
                    style = MaterialTheme.typography.bodySmall,
                    color = LeashMuted,
                )
            }
            IconButton(
                onClick = onRefresh,
                enabled = isOnline,
                modifier = Modifier.size(44.dp),
            ) {
                Icon(Icons.Outlined.Refresh, contentDescription = "Refresh photos", tint = if (isOnline) LeashInk else LeashMuted)
            }
        }

        // Capture card
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(LeashCardOat)
                .border(1.dp, LeashHairline, RoundedCornerShape(16.dp))
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Button(
                onClick = onTakePhoto,
                enabled = canCapture,
                modifier = Modifier.fillMaxWidth().heightIn(min = 50.dp),
                shape = RoundedCornerShape(10.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = LeashInk,
                    contentColor = LeashCanvas,
                    disabledContainerColor = LeashInk.copy(alpha = 0.25f),
                    disabledContentColor = LeashCanvas,
                ),
            ) {
                if (uiState.isCapturingPhoto) {
                    CircularProgressIndicator(color = LeashCanvas, strokeWidth = 2.dp, modifier = Modifier.size(18.dp))
                    Spacer(modifier = Modifier.width(8.dp))
                    Text("Capturing photo…")
                } else {
                    Icon(Icons.Outlined.PhotoCamera, contentDescription = null, modifier = Modifier.size(20.dp))
                    Spacer(modifier = Modifier.width(8.dp))
                    Text("Take photo")
                }
            }

            if (uiState.isCapturingPhoto) {
                LinearProgressIndicator(
                    modifier = Modifier.fillMaxWidth().height(4.dp).clip(RoundedCornerShape(2.dp)),
                    color = LeashInk,
                    trackColor = LeashStrongSurface,
                )
                Text(
                    text = uiState.captureProgressMessage ?: "Waiting for webcam capture…",
                    style = MaterialTheme.typography.bodySmall,
                    color = LeashMuted,
                )
            } else if (!isOnline) {
                Text(
                    text = "Offline · Taking new photos is disabled until your laptop reconnects.",
                    style = MaterialTheme.typography.bodySmall,
                    color = LeashMuted,
                )
            }

            uiState.lastCaptureError?.let { err ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(10.dp))
                        .background(LeashStrongSurface)
                        .padding(10.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(err, style = MaterialTheme.typography.bodySmall, color = StatusRed, modifier = Modifier.weight(1f))
                    TextButton(onClick = onTakePhoto, enabled = isOnline) {
                        Text("Retry", color = LeashInk)
                    }
                }
            }
        }

        // Filter pills + multi-select bar
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                PhotoFilter.entries.forEach { filter ->
                    FilterChip(
                        selected = uiState.photoFilter == filter,
                        onClick = { onSelectFilter(filter) },
                        label = { Text(filter.label) },
                        colors = FilterChipDefaults.filterChipColors(
                            selectedContainerColor = LeashStrongSurface,
                            selectedLabelColor = LeashInk,
                            labelColor = LeashMuted,
                        ),
                    )
                }
            }

            if (filteredPhotos.isNotEmpty()) {
                TextButton(
                    onClick = {
                        selectionMode = !selectionMode
                        if (!selectionMode) selectedIds = emptySet()
                    },
                    modifier = Modifier.heightIn(min = 44.dp),
                ) {
                    Text(if (selectionMode) "Done" else "Select", color = LeashInk)
                }
            }
        }

        if (selectionMode && selectedIds.isNotEmpty()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(LeashStrongSurface)
                    .padding(horizontal = 14.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "${selectedIds.size} selected",
                    style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = LeashInk,
                )
                Button(
                    onClick = { confirmDeleteIds = selectedIds.toList() },
                    colors = ButtonDefaults.buttonColors(containerColor = StatusRed, contentColor = LeashCanvas),
                    shape = RoundedCornerShape(10.dp),
                    modifier = Modifier.heightIn(min = 44.dp),
                ) {
                    Icon(Icons.Outlined.DeleteOutline, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Delete")
                }
            }
        }

        // Gallery states
        when {
            uiState.isLoadingPhotos && filteredPhotos.isEmpty() -> {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(16.dp))
                        .background(LeashCardOat)
                        .padding(32.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    CircularProgressIndicator(color = LeashInk, strokeWidth = 2.5.dp, modifier = Modifier.size(28.dp))
                    Text("Loading photos…", style = MaterialTheme.typography.bodyMedium, color = LeashMuted)
                }
            }

            uiState.photosError != null && filteredPhotos.isEmpty() -> {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(16.dp))
                        .background(LeashCardOat)
                        .padding(24.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text("Could not load photos", style = MaterialTheme.typography.titleMedium, color = LeashInk)
                    Text(uiState.photosError, style = MaterialTheme.typography.bodySmall, color = LeashMuted, textAlign = TextAlign.Center)
                    OutlinedButton(
                        onClick = onRetry,
                        shape = RoundedCornerShape(10.dp),
                        border = BorderStroke(1.dp, LeashStrongHairline),
                    ) {
                        Text("Retry", color = LeashInk)
                    }
                }
            }

            newestPhoto == null -> {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(16.dp))
                        .background(LeashCardOat)
                        .border(1.dp, LeashHairline, RoundedCornerShape(16.dp))
                        .padding(28.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(Icons.Outlined.Info, contentDescription = null, tint = LeashMuted, modifier = Modifier.size(28.dp))
                    Text("No photos yet", style = MaterialTheme.typography.titleMedium, color = LeashInk)
                    Text(
                        text = if (uiState.photoFilter == PhotoFilter.All) {
                            "Take a manual photo above, or wait for a failed Windows sign-in alert."
                        } else {
                            "No ${uiState.photoFilter.label.lowercase()} photos in this filter."
                        },
                        style = MaterialTheme.typography.bodySmall,
                        color = LeashMuted,
                        textAlign = TextAlign.Center,
                    )
                }
            }

            else -> {
                // Newest photo large
                LaunchedEffect(newestPhoto.id) { onRequestPhotoLoad(newestPhoto.id) }
                Text(
                    text = "Latest photo",
                    style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold),
                    color = LeashMuted,
                )
                PhotoHeroCard(
                    photo = newestPhoto,
                    bitmap = photoBitmaps[newestPhoto.id],
                    selectionMode = selectionMode,
                    isSelected = newestPhoto.id in selectedIds,
                    onClick = {
                        if (selectionMode) {
                            selectedIds = toggleSelection(selectedIds, newestPhoto.id)
                        } else {
                            openWithGate(newestPhoto, 0, onVerifyBeforeView) { pagerStartIndex = it }
                        }
                    },
                    onDelete = { confirmDeleteIds = listOf(newestPhoto.id) },
                )

                // Remaining photos grouped by date in 2-column grid
                var runningIndex = 1
                groupedOlder.forEach { (dateHeading, photosInDay) ->
                    Text(
                        text = dateHeading,
                        style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold),
                        color = LeashMuted,
                        modifier = Modifier.padding(top = 6.dp),
                    )
                    photosInDay.chunked(2).forEach { pair ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            pair.forEach { photo ->
                                val idx = runningIndex++
                                LaunchedEffect(photo.id) { onRequestPhotoLoad(photo.id) }
                                PhotoGridTile(
                                    photo = photo,
                                    bitmap = photoBitmaps[photo.id],
                                    selectionMode = selectionMode,
                                    isSelected = photo.id in selectedIds,
                                    onClick = {
                                        if (selectionMode) {
                                            selectedIds = toggleSelection(selectedIds, photo.id)
                                        } else {
                                            openWithGate(photo, idx, onVerifyBeforeView) { pagerStartIndex = it }
                                        }
                                    },
                                    modifier = Modifier.weight(1f),
                                )
                            }
                            if (pair.size == 1) {
                                Spacer(modifier = Modifier.weight(1f))
                            }
                        }
                    }
                }
            }
        }

        Spacer(modifier = Modifier.height(8.dp))
    }
}

private fun toggleSelection(current: Set<String>, id: String): Set<String> {
    return if (id in current) current - id else current + id
}

private fun openWithGate(
    photo: CapturedPhoto,
    index: Int,
    gate: ((CapturedPhoto, () -> Unit) -> Unit)?,
    open: (Int) -> Unit,
) {
    if (gate != null) gate(photo) { open(index) } else open(index)
}

@Composable
private fun PhotoHeroCard(
    photo: CapturedPhoto,
    bitmap: ImageBitmap?,
    selectionMode: Boolean,
    isSelected: Boolean,
    onClick: () -> Unit,
    onDelete: () -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(LeashCardOat)
            .border(1.dp, if (isSelected) LeashInk else LeashHairline, RoundedCornerShape(16.dp))
            .clickable(onClick = onClick),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(16f / 10f)
                .background(LeashStrongSurface),
        ) {
            if (bitmap != null) {
                Image(
                    bitmap = bitmap,
                    contentDescription = "${photo.source.label} photo",
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                )
            } else {
                Icon(
                    imageVector = Icons.Outlined.PhotoCamera,
                    contentDescription = null,
                    tint = LeashMuted,
                    modifier = Modifier.align(Alignment.Center).size(36.dp),
                )
            }
            if (selectionMode) {
                SelectionBadge(
                    selected = isSelected,
                    modifier = Modifier.align(Alignment.TopEnd).padding(10.dp),
                )
            }
            if (photo.pendingDelete) {
                PendingDeleteBadge(
                    modifier = Modifier.align(Alignment.TopStart).padding(10.dp),
                )
            }
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = photo.source.label,
                    style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = LeashInk,
                )
                Text(
                    text = "${photo.timestampLabel} · ${photo.sizeLabel}",
                    style = MaterialTheme.typography.bodySmall,
                    color = LeashMuted,
                )
            }
            if (!selectionMode) {
                IconButton(onClick = onDelete, modifier = Modifier.size(44.dp)) {
                    Icon(Icons.Outlined.DeleteOutline, contentDescription = "Delete photo", tint = StatusRed)
                }
            }
        }
    }
}

@Composable
private fun PhotoGridTile(
    photo: CapturedPhoto,
    bitmap: ImageBitmap?,
    selectionMode: Boolean,
    isSelected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(LeashCardOat)
            .border(1.dp, if (isSelected) LeashInk else LeashHairline, RoundedCornerShape(14.dp))
            .clickable(onClick = onClick),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(1f)
                .background(LeashStrongSurface),
        ) {
            if (bitmap != null) {
                Image(
                    bitmap = bitmap,
                    contentDescription = "${photo.source.label} photo",
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                )
            } else {
                Icon(Icons.Outlined.PhotoCamera, contentDescription = null, tint = LeashMuted, modifier = Modifier.align(Alignment.Center).size(24.dp))
            }
            if (selectionMode) {
                SelectionBadge(
                    selected = isSelected,
                    modifier = Modifier.align(Alignment.TopEnd).padding(8.dp),
                )
            }
            if (photo.pendingDelete) {
                PendingDeleteBadge(
                    modifier = Modifier.align(Alignment.TopStart).padding(6.dp),
                )
            }
        }
        Column(modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                if (photo.source == PhotoSource.WrongPassword) {
                    Icon(Icons.Outlined.WarningAmber, contentDescription = null, tint = StatusRed, modifier = Modifier.size(13.dp))
                }
                Text(
                    text = photo.source.label,
                    style = MaterialTheme.typography.labelMedium.copy(fontWeight = FontWeight.SemiBold),
                    color = LeashInk,
                    maxLines = 1,
                )
            }
            Text(
                text = photo.relativeTime,
                style = MaterialTheme.typography.bodySmall,
                color = LeashMuted,
                maxLines = 1,
            )
        }
    }
}

@Composable
private fun SelectionBadge(selected: Boolean, modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .size(28.dp)
            .clip(CircleShape)
            .background(if (selected) LeashInk else Color.Black.copy(alpha = 0.45f)),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = if (selected) Icons.Outlined.CheckCircle else Icons.Outlined.RadioButtonUnchecked,
            contentDescription = if (selected) "Selected" else "Select",
            tint = Color.White,
            modifier = Modifier.size(20.dp),
        )
    }
}

@Composable
private fun PendingDeleteBadge(modifier: Modifier = Modifier) {
    Row(
        modifier = modifier
            .clip(RoundedCornerShape(99.dp))
            .background(LeashInk.copy(alpha = 0.85f))
            .padding(horizontal = 8.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Icon(Icons.Outlined.Schedule, contentDescription = null, tint = StatusAmber, modifier = Modifier.size(12.dp))
        Text(
            text = "Pending delete",
            style = MaterialTheme.typography.labelSmall,
            color = Color.White,
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun FullScreenPhotoPagerDialog(
    photos: List<CapturedPhoto>,
    initialIndex: Int,
    photoBitmaps: Map<String, ImageBitmap>,
    onRequestPhotoLoad: (String) -> Unit,
    onDismiss: () -> Unit,
    onSave: (CapturedPhoto) -> Unit,
    onDelete: (CapturedPhoto) -> Unit,
) {
    val pagerState = rememberPagerState(initialPage = initialIndex, pageCount = { photos.size })
    val currentPhoto = photos[pagerState.currentPage]

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(Color(0xFF0B0B0A))
                .padding(16.dp),
            verticalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = currentPhoto.source.label,
                        style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                        color = Color.White,
                    )
                    Text(
                        text = "${currentPhoto.timestampLabel} · ${pagerState.currentPage + 1}/${photos.size}",
                        style = MaterialTheme.typography.bodySmall,
                        color = Color.White.copy(alpha = 0.72f),
                    )
                }
                IconButton(onClick = onDismiss) {
                    Icon(Icons.Outlined.Close, contentDescription = "Close", tint = Color.White)
                }
            }

            HorizontalPager(
                state = pagerState,
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .padding(vertical = 12.dp),
            ) { page ->
                val photo = photos[page]
                LaunchedEffect(photo.id) { onRequestPhotoLoad(photo.id) }
                var scale by remember(photo.id) { mutableFloatStateOf(1f) }
                val bmp = photoBitmaps[photo.id]

                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(photo.id) {
                            detectTransformGestures { _, _, zoom, _ ->
                                scale = (scale * zoom).coerceIn(1f, 3.5f)
                            }
                        }
                        .graphicsLayer(scaleX = scale, scaleY = scale),
                    contentAlignment = Alignment.Center,
                ) {
                    if (bmp != null) {
                        Image(
                            bitmap = bmp,
                            contentDescription = "${photo.source.label} photo",
                            contentScale = ContentScale.Fit,
                            modifier = Modifier.fillMaxSize(),
                        )
                    } else {
                        CircularProgressIndicator(color = Color.White, strokeWidth = 2.dp)
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                OutlinedButton(
                    onClick = { onSave(currentPhoto) },
                    modifier = Modifier.weight(1f).heightIn(min = 48.dp),
                    shape = RoundedCornerShape(10.dp),
                    border = BorderStroke(1.dp, Color.White.copy(alpha = 0.35f)),
                ) {
                    Icon(Icons.Outlined.Download, contentDescription = null, tint = Color.White, modifier = Modifier.size(18.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(if (currentPhoto.isSaved) "Saved" else "Save", color = Color.White)
                }
                Button(
                    onClick = { onDelete(currentPhoto) },
                    modifier = Modifier.weight(1f).heightIn(min = 48.dp),
                    shape = RoundedCornerShape(10.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = StatusRed, contentColor = Color.White),
                ) {
                    Icon(Icons.Outlined.DeleteOutline, contentDescription = null, modifier = Modifier.size(18.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Delete")
                }
            }
        }
    }
}

private fun groupPhotosByDate(photos: List<CapturedPhoto>): List<Pair<String, List<CapturedPhoto>>> {
    if (photos.isEmpty()) return emptyList()
    val dayFmt = SimpleDateFormat("MMM d, yyyy", Locale.getDefault())
    val todayCal = Calendar.getInstance()
    val yesterdayCal = Calendar.getInstance().apply { add(Calendar.DAY_OF_YEAR, -1) }
    val todayKey = dayFmt.format(todayCal.time)
    val yesterdayKey = dayFmt.format(yesterdayCal.time)

    return photos.groupBy { photo ->
        if (photo.createdAtUnix <= 0L) {
            "Earlier"
        } else {
            val formatted = dayFmt.format(Date(photo.createdAtUnix * 1000L))
            when (formatted) {
                todayKey -> "Today"
                yesterdayKey -> "Yesterday"
                else -> formatted
            }
        }
    }.toList()
}
