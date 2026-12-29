package com.laptopcontrol.app.ui.screens.camera

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.displayCutoutPadding
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.NavigateBefore
import androidx.compose.material.icons.automirrored.outlined.NavigateNext
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.Close
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.Download
import androidx.compose.material.icons.outlined.Fingerprint
import androidx.compose.material.icons.outlined.Info
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.PhotoCamera
import androidx.compose.material.icons.outlined.RadioButtonUnchecked
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Remove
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
import androidx.compose.material3.OutlinedIconButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.laptopcontrol.app.R
import com.laptopcontrol.app.ui.components.LeashEditorialHeading
import com.laptopcontrol.app.ui.model.CapturedPhoto
import com.laptopcontrol.app.ui.model.MainUiState
import com.laptopcontrol.app.ui.model.PhotoFilter
import com.laptopcontrol.app.ui.model.PhotoSource
import com.laptopcontrol.app.ui.model.ScreenDataMode
import com.laptopcontrol.app.ui.theme.LeashCanvas
import com.laptopcontrol.app.ui.theme.LeashCardOat
import com.laptopcontrol.app.ui.theme.LeashControlBorder
import com.laptopcontrol.app.ui.theme.LeashInk
import com.laptopcontrol.app.ui.theme.LeashMuted
import com.laptopcontrol.app.ui.theme.LeashStrongSurface
import com.laptopcontrol.app.ui.theme.PendingBadgeAmber
import com.laptopcontrol.app.ui.theme.Spacing
import com.laptopcontrol.app.ui.theme.StatusRed
import kotlinx.coroutines.launch
import java.text.SimpleDateFormat
import java.util.Calendar
import java.util.Date
import java.util.Locale

@OptIn(ExperimentalLayoutApi::class)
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
    onVerifyBeforeSave: ((CapturedPhoto, onAllowed: () -> Unit) -> Unit)? = null,
    modifier: Modifier = Modifier,
) {
    val isOnline = uiState.dataMode == ScreenDataMode.Online && uiState.laptop.isOnline
    val canCapture = isOnline && !uiState.isCapturingPhoto
    val photosVerified = uiState.isPhotoSessionVerified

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

    confirmDeleteIds?.let { ids ->
        AlertDialog(
            onDismissRequest = { confirmDeleteIds = null },
            containerColor = LeashCanvas,
            title = {
                Text(
                    text = pluralStringResource(R.plurals.delete_photos_title, ids.size, ids.size),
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
                    modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                ) {
                    Text(stringResource(R.string.delete_permanently))
                }
            },
            dismissButton = {
                TextButton(
                    onClick = { confirmDeleteIds = null },
                    modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                ) {
                    Text(stringResource(R.string.cancel), color = LeashInk)
                }
            },
        )
    }

    pagerStartIndex?.let { startIdx ->
        if (filteredPhotos.isNotEmpty()) {
            FullScreenPhotoPagerDialog(
                photos = filteredPhotos,
                initialIndex = startIdx.coerceIn(0, filteredPhotos.lastIndex),
                photoBitmaps = photoBitmaps,
                photosVerified = photosVerified,
                onRequestPhotoLoad = onRequestPhotoLoad,
                onRequestVerify = { photo ->
                    onVerifyBeforeView?.invoke(photo) {}
                },
                onDismiss = { pagerStartIndex = null },
                onSave = { photo ->
                    val verifySave = onVerifyBeforeSave
                    if (verifySave != null) {
                        verifySave(photo) { onSavePhoto(photo) }
                    } else {
                        onSavePhoto(photo)
                    }
                },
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
                modifier = Modifier.size(Spacing.minTouchTarget),
            ) {
                Icon(Icons.Outlined.Refresh, contentDescription = "Refresh photos", tint = if (isOnline) LeashInk else LeashMuted)
            }
        }

        // Capture card
        val offlineCameraHint = stringResource(R.string.camera_disabled_offline)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(LeashCardOat)
                .border(1.dp, LeashControlBorder.copy(alpha = 0.55f), RoundedCornerShape(16.dp))
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Button(
                onClick = onTakePhoto,
                enabled = canCapture,
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 50.dp)
                    .semantics {
                        if (!isOnline) stateDescription = offlineCameraHint
                    },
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
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(5.dp)
                        .clip(RoundedCornerShape(3.dp))
                        .border(0.5.dp, LeashControlBorder, RoundedCornerShape(3.dp)),
                    color = LeashInk,
                    trackColor = LeashControlBorder.copy(alpha = 0.25f),
                )
                Text(
                    text = uiState.captureProgressMessage ?: "Waiting for webcam capture…",
                    style = MaterialTheme.typography.bodySmall,
                    color = LeashMuted,
                    modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                )
            } else if (!isOnline) {
                Text(
                    text = offlineCameraHint,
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
                        .border(1.dp, LeashControlBorder, RoundedCornerShape(10.dp))
                        .padding(10.dp)
                        .semantics { liveRegion = LiveRegionMode.Polite },
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Text(err, style = MaterialTheme.typography.bodySmall, color = StatusRed, modifier = Modifier.weight(1f))
                    TextButton(
                        onClick = onTakePhoto,
                        enabled = isOnline,
                        modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                    ) {
                        Text(stringResource(R.string.retry), color = LeashInk)
                    }
                }
            }
        }

        // Wrapping filter pills + multi-select button (`A11Y-AND-11`, `A11Y-AND-10`)
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.Top,
        ) {
            FlowRow(
                modifier = Modifier.weight(1f).selectableGroup(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                PhotoFilter.entries.forEach { filter ->
                    FilterChip(
                        selected = uiState.photoFilter == filter,
                        onClick = { onSelectFilter(filter) },
                        label = { Text(filter.label) },
                        border = FilterChipDefaults.filterChipBorder(
                            enabled = true,
                            selected = uiState.photoFilter == filter,
                            borderColor = LeashControlBorder,
                            selectedBorderColor = LeashInk,
                        ),
                        colors = FilterChipDefaults.filterChipColors(
                            selectedContainerColor = LeashStrongSurface,
                            selectedLabelColor = LeashInk,
                            labelColor = LeashMuted,
                        ),
                        modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                    )
                }
            }

            if (filteredPhotos.isNotEmpty()) {
                TextButton(
                    onClick = {
                        selectionMode = !selectionMode
                        if (!selectionMode) selectedIds = emptySet()
                    },
                    modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                ) {
                    Text(
                        text = stringResource(if (selectionMode) R.string.done else R.string.select),
                        color = LeashInk,
                    )
                }
            }
        }

        if (selectionMode && selectedIds.isNotEmpty()) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(12.dp))
                    .background(LeashStrongSurface)
                    .border(1.dp, LeashControlBorder, RoundedCornerShape(12.dp))
                    .padding(horizontal = 14.dp, vertical = 10.dp)
                    .semantics { liveRegion = LiveRegionMode.Polite },
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = pluralStringResource(R.plurals.photos_selected, selectedIds.size, selectedIds.size),
                    style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = LeashInk,
                )
                Button(
                    onClick = { confirmDeleteIds = selectedIds.toList() },
                    colors = ButtonDefaults.buttonColors(containerColor = StatusRed, contentColor = LeashCanvas),
                    shape = RoundedCornerShape(10.dp),
                    modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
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
                        .padding(32.dp)
                        .semantics { liveRegion = LiveRegionMode.Polite },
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
                        .border(1.dp, LeashControlBorder, RoundedCornerShape(16.dp))
                        .padding(24.dp)
                        .semantics { liveRegion = LiveRegionMode.Polite },
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text("Could not load photos", style = MaterialTheme.typography.titleMedium, color = LeashInk)
                    Text(uiState.photosError, style = MaterialTheme.typography.bodySmall, color = LeashMuted, textAlign = TextAlign.Center)
                    OutlinedButton(
                        onClick = onRetry,
                        shape = RoundedCornerShape(10.dp),
                        border = BorderStroke(1.dp, LeashControlBorder),
                        modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                    ) {
                        Text(stringResource(R.string.retry), color = LeashInk)
                    }
                }
            }

            newestPhoto == null -> {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(16.dp))
                        .background(LeashCardOat)
                        .border(1.dp, LeashControlBorder.copy(alpha = 0.55f), RoundedCornerShape(16.dp))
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
                // Session authentication gate banner before decrypting thumbnails (`SEC-32`)
                if (!photosVerified) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clip(RoundedCornerShape(16.dp))
                            .background(LeashStrongSurface)
                            .border(1.dp, LeashControlBorder, RoundedCornerShape(16.dp))
                            .padding(18.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Icon(Icons.Outlined.Lock, contentDescription = null, tint = LeashInk, modifier = Modifier.size(26.dp))
                        Text(
                            text = stringResource(R.string.photo_auth_gate_title),
                            style = MaterialTheme.typography.titleMedium,
                            color = LeashInk,
                            textAlign = TextAlign.Center,
                        )
                        Text(
                            text = stringResource(R.string.photo_auth_gate_body),
                            style = MaterialTheme.typography.bodySmall,
                            color = LeashMuted,
                            textAlign = TextAlign.Center,
                        )
                        Button(
                            onClick = {
                                onVerifyBeforeView?.invoke(newestPhoto) {}
                            },
                            shape = RoundedCornerShape(10.dp),
                            colors = ButtonDefaults.buttonColors(containerColor = LeashInk, contentColor = LeashCanvas),
                            modifier = Modifier.fillMaxWidth().heightIn(min = Spacing.minTouchTarget),
                        ) {
                            Icon(Icons.Outlined.Fingerprint, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(8.dp))
                            Text(stringResource(R.string.photo_auth_gate_button))
                        }
                    }
                }

                // Newest photo hero card
                if (photosVerified) {
                    LaunchedEffect(newestPhoto.id) { onRequestPhotoLoad(newestPhoto.id) }
                }
                Text(
                    text = "Latest photo",
                    style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold),
                    color = LeashMuted,
                    modifier = Modifier.semantics { heading() },
                )
                PhotoHeroCard(
                    photo = newestPhoto,
                    index = 0,
                    totalCount = filteredPhotos.size,
                    verified = photosVerified,
                    bitmap = if (photosVerified) photoBitmaps[newestPhoto.id] else null,
                    selectionMode = selectionMode,
                    isSelected = newestPhoto.id in selectedIds,
                    onClick = {
                        if (selectionMode) {
                            selectedIds = toggleSelection(selectedIds, newestPhoto.id)
                        } else {
                            openWithGate(newestPhoto, 0, photosVerified, onVerifyBeforeView) { pagerStartIndex = it }
                        }
                    },
                    onDelete = { confirmDeleteIds = listOf(newestPhoto.id) },
                )

                var runningIndex = 1
                groupedOlder.forEach { (dateHeading, photosInDay) ->
                    Text(
                        text = dateHeading,
                        style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold),
                        color = LeashMuted,
                        modifier = Modifier.padding(top = 6.dp).semantics { heading() },
                    )
                    photosInDay.chunked(2).forEach { pair ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                        ) {
                            pair.forEach { photo ->
                                val idx = runningIndex++
                                if (photosVerified) {
                                    LaunchedEffect(photo.id) { onRequestPhotoLoad(photo.id) }
                                }
                                PhotoGridTile(
                                    photo = photo,
                                    index = idx,
                                    totalCount = filteredPhotos.size,
                                    verified = photosVerified,
                                    bitmap = if (photosVerified) photoBitmaps[photo.id] else null,
                                    selectionMode = selectionMode,
                                    isSelected = photo.id in selectedIds,
                                    onClick = {
                                        if (selectionMode) {
                                            selectedIds = toggleSelection(selectedIds, photo.id)
                                        } else {
                                            openWithGate(photo, idx, photosVerified, onVerifyBeforeView) { pagerStartIndex = it }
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

private fun toggleSelection(current: Set<String>, id: String): Set<String> =
    if (id in current) current - id else current + id

private fun openWithGate(
    photo: CapturedPhoto,
    index: Int,
    alreadyVerified: Boolean,
    gate: ((CapturedPhoto, () -> Unit) -> Unit)?,
    open: (Int) -> Unit,
) {
    if (alreadyVerified || gate == null) {
        open(index)
    } else {
        gate(photo) { open(index) }
    }
}

private fun buildPhotoDescription(
    photo: CapturedPhoto,
    index: Int,
    totalCount: Int,
    verified: Boolean,
): String = buildString {
    append("${photo.source.label} photo, ${photo.timestampLabel}, ${photo.sizeLabel}")
    if (photo.pendingDelete) append(", pending delete")
    if (photo.isSaved) append(", saved to gallery")
    if (totalCount > 0) append(", item ${index + 1} of $totalCount")
    if (photo.cameraStatusNote.isNotBlank()) append(". ${photo.cameraStatusNote}")
    if (!verified) append(". Locked; activate to verify and view.")
}

@Composable
private fun PhotoHeroCard(
    photo: CapturedPhoto,
    index: Int,
    totalCount: Int,
    verified: Boolean,
    bitmap: ImageBitmap?,
    selectionMode: Boolean,
    isSelected: Boolean,
    onClick: () -> Unit,
    onDelete: () -> Unit,
) {
    val photoDesc = buildPhotoDescription(photo, index, totalCount, verified)
    val interactionModifier = if (selectionMode) {
        Modifier.toggleable(
            value = isSelected,
            role = Role.Checkbox,
            onValueChange = { onClick() },
        )
    } else {
        Modifier.clickable(role = Role.Button, onClick = onClick)
    }

    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(LeashCardOat)
            .border(
                width = if (isSelected) 2.dp else 1.dp,
                color = if (isSelected) LeashInk else LeashControlBorder,
                shape = RoundedCornerShape(16.dp),
            )
            .then(interactionModifier),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(16f / 10f)
                .background(LeashStrongSurface),
        ) {
            when {
                !verified -> Icon(
                    imageVector = Icons.Outlined.Lock,
                    contentDescription = "Protected photo preview",
                    tint = LeashMuted,
                    modifier = Modifier.align(Alignment.Center).size(36.dp),
                )
                bitmap != null -> Image(
                    bitmap = bitmap,
                    contentDescription = photoDesc,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                )
                else -> Column(
                    modifier = Modifier.align(Alignment.Center),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    CircularProgressIndicator(color = LeashInk, strokeWidth = 2.dp, modifier = Modifier.size(24.dp))
                    Text(stringResource(R.string.loading_photo), style = MaterialTheme.typography.bodySmall, color = LeashMuted)
                }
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
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
                Text(
                    text = "${photo.timestampLabel} · ${photo.sizeLabel}",
                    style = MaterialTheme.typography.bodySmall,
                    color = LeashMuted,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            if (!selectionMode) {
                IconButton(onClick = onDelete, modifier = Modifier.size(Spacing.minTouchTarget)) {
                    Icon(Icons.Outlined.DeleteOutline, contentDescription = "Delete photo", tint = StatusRed)
                }
            }
        }
    }
}

@Composable
private fun PhotoGridTile(
    photo: CapturedPhoto,
    index: Int,
    totalCount: Int,
    verified: Boolean,
    bitmap: ImageBitmap?,
    selectionMode: Boolean,
    isSelected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val photoDesc = buildPhotoDescription(photo, index, totalCount, verified)
    val interactionModifier = if (selectionMode) {
        Modifier.toggleable(
            value = isSelected,
            role = Role.Checkbox,
            onValueChange = { onClick() },
        )
    } else {
        Modifier.clickable(role = Role.Button, onClick = onClick)
    }

    Column(
        modifier = modifier
            .clip(RoundedCornerShape(14.dp))
            .background(LeashCardOat)
            .border(
                width = if (isSelected) 2.dp else 1.dp,
                color = if (isSelected) LeashInk else LeashControlBorder,
                shape = RoundedCornerShape(14.dp),
            )
            .then(interactionModifier),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(1f)
                .background(LeashStrongSurface),
        ) {
            when {
                !verified -> Icon(
                    imageVector = Icons.Outlined.Lock,
                    contentDescription = "Protected photo preview",
                    tint = LeashMuted,
                    modifier = Modifier.align(Alignment.Center).size(24.dp),
                )
                bitmap != null -> Image(
                    bitmap = bitmap,
                    contentDescription = photoDesc,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize(),
                )
                else -> Icon(
                    imageVector = Icons.Outlined.PhotoCamera,
                    contentDescription = stringResource(R.string.loading_photo),
                    tint = LeashMuted,
                    modifier = Modifier.align(Alignment.Center).size(24.dp),
                )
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
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Text(
                text = photo.relativeTime,
                style = MaterialTheme.typography.bodySmall,
                color = LeashMuted,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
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
            .background(if (selected) LeashInk else Color.Black.copy(alpha = 0.55f)),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = if (selected) Icons.Outlined.CheckCircle else Icons.Outlined.RadioButtonUnchecked,
            contentDescription = null,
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
            .background(LeashInk.copy(alpha = 0.88f))
            .padding(horizontal = 8.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Icon(Icons.Outlined.Schedule, contentDescription = null, tint = PendingBadgeAmber, modifier = Modifier.size(12.dp))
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
    photosVerified: Boolean,
    onRequestPhotoLoad: (String) -> Unit,
    onRequestVerify: (CapturedPhoto) -> Unit,
    onDismiss: () -> Unit,
    onSave: (CapturedPhoto) -> Unit,
    onDelete: (CapturedPhoto) -> Unit,
) {
    val pagerState = rememberPagerState(initialPage = initialIndex, pageCount = { photos.size })
    val scope = rememberCoroutineScope()
    val currentPhoto = photos[pagerState.currentPage]
    var scale by remember(currentPhoto.id) { mutableFloatStateOf(1f) }
    var offsetX by remember(currentPhoto.id) { mutableFloatStateOf(0f) }
    var offsetY by remember(currentPhoto.id) { mutableFloatStateOf(0f) }

    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .background(Color(0xFF0B0B0A))
                .systemBarsPadding()
                .displayCutoutPadding()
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
                        color = Color.White.copy(alpha = 0.78f),
                    )
                }
                IconButton(onClick = onDismiss, modifier = Modifier.size(Spacing.minTouchTarget)) {
                    Icon(Icons.Outlined.Close, contentDescription = "Close viewer", tint = Color.White)
                }
            }

            HorizontalPager(
                state = pagerState,
                userScrollEnabled = scale <= 1.05f,
                modifier = Modifier
                    .fillMaxWidth()
                    .weight(1f)
                    .padding(vertical = 8.dp),
            ) { page ->
                val photo = photos[page]
                if (photosVerified) {
                    LaunchedEffect(photo.id) { onRequestPhotoLoad(photo.id) }
                }
                val bmp = if (photosVerified) photoBitmaps[photo.id] else null
                val desc = buildPhotoDescription(photo, page, photos.size, photosVerified)

                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .pointerInput(photo.id) {
                            detectTapGestures(
                                onDoubleTap = {
                                    if (page == pagerState.currentPage) {
                                        if (scale > 1.2f) {
                                            scale = 1f
                                            offsetX = 0f
                                            offsetY = 0f
                                        } else {
                                            scale = 2f
                                        }
                                    }
                                },
                            )
                        }
                        .pointerInput(photo.id) {
                            detectTransformGestures { _, pan: Offset, zoom, _ ->
                                if (page == pagerState.currentPage) {
                                    val nextScale = (scale * zoom).coerceIn(1f, 3.5f)
                                    scale = nextScale
                                    if (nextScale > 1f) {
                                        offsetX = (offsetX + pan.x).coerceIn(-600f, 600f)
                                        offsetY = (offsetY + pan.y).coerceIn(-600f, 600f)
                                    } else {
                                        offsetX = 0f
                                        offsetY = 0f
                                    }
                                }
                            }
                        }
                        .graphicsLayer(
                            scaleX = if (page == pagerState.currentPage) scale else 1f,
                            scaleY = if (page == pagerState.currentPage) scale else 1f,
                            translationX = if (page == pagerState.currentPage) offsetX else 0f,
                            translationY = if (page == pagerState.currentPage) offsetY else 0f,
                        ),
                    contentAlignment = Alignment.Center,
                ) {
                    when {
                        !photosVerified -> Button(
                            onClick = { onRequestVerify(photo) },
                            colors = ButtonDefaults.buttonColors(containerColor = LeashCanvas, contentColor = LeashInk),
                            modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                        ) {
                            Text(stringResource(R.string.photo_auth_gate_button))
                        }
                        bmp != null -> Image(
                            bitmap = bmp,
                            contentDescription = desc,
                            contentScale = ContentScale.Fit,
                            modifier = Modifier.fillMaxSize(),
                        )
                        else -> CircularProgressIndicator(
                            color = Color.White,
                            strokeWidth = 2.dp,
                            modifier = Modifier.semantics { contentDescription = "Loading photo" },
                        )
                    }
                }
            }

            // Accessible Prev / Zoom - / Reset / Zoom + / Next controls (`A11Y-AND-06`)
            Row(
                modifier = Modifier.fillMaxWidth().padding(bottom = 8.dp),
                horizontalArrangement = Arrangement.SpaceEvenly,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedIconButton(
                    onClick = {
                        scope.launch { pagerState.animateScrollToPage((pagerState.currentPage - 1).coerceAtLeast(0)) }
                    },
                    enabled = pagerState.currentPage > 0,
                    border = BorderStroke(1.dp, Color.White.copy(alpha = 0.45f)),
                    modifier = Modifier.size(Spacing.minTouchTarget),
                ) {
                    Icon(Icons.AutoMirrored.Outlined.NavigateBefore, contentDescription = "Previous photo", tint = Color.White)
                }
                OutlinedIconButton(
                    onClick = {
                        scale = (scale - 0.5f).coerceAtLeast(1f)
                        if (scale <= 1f) { offsetX = 0f; offsetY = 0f }
                    },
                    enabled = scale > 1f,
                    border = BorderStroke(1.dp, Color.White.copy(alpha = 0.45f)),
                    modifier = Modifier.size(Spacing.minTouchTarget),
                ) {
                    Icon(Icons.Outlined.Remove, contentDescription = "Zoom out", tint = Color.White)
                }
                TextButton(
                    onClick = { scale = 1f; offsetX = 0f; offsetY = 0f },
                    modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                ) {
                    Text("${(scale * 100).toInt()}%", color = Color.White)
                }
                OutlinedIconButton(
                    onClick = { scale = (scale + 0.5f).coerceAtMost(3.5f) },
                    enabled = scale < 3.5f,
                    border = BorderStroke(1.dp, Color.White.copy(alpha = 0.45f)),
                    modifier = Modifier.size(Spacing.minTouchTarget),
                ) {
                    Icon(Icons.Outlined.Add, contentDescription = "Zoom in", tint = Color.White)
                }
                OutlinedIconButton(
                    onClick = {
                        scope.launch { pagerState.animateScrollToPage((pagerState.currentPage + 1).coerceAtMost(photos.lastIndex)) }
                    },
                    enabled = pagerState.currentPage < photos.lastIndex,
                    border = BorderStroke(1.dp, Color.White.copy(alpha = 0.45f)),
                    modifier = Modifier.size(Spacing.minTouchTarget),
                ) {
                    Icon(Icons.AutoMirrored.Outlined.NavigateNext, contentDescription = "Next photo", tint = Color.White)
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                OutlinedButton(
                    onClick = { onSave(currentPhoto) },
                    enabled = photosVerified,
                    modifier = Modifier.weight(1f).heightIn(min = Spacing.minTouchTarget),
                    shape = RoundedCornerShape(10.dp),
                    border = BorderStroke(1.dp, Color.White.copy(alpha = 0.45f)),
                ) {
                    Icon(Icons.Outlined.Download, contentDescription = null, tint = Color.White, modifier = Modifier.size(18.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text(if (currentPhoto.isSaved) "Saved" else "Save", color = Color.White)
                }
                Button(
                    onClick = { onDelete(currentPhoto) },
                    modifier = Modifier.weight(1f).heightIn(min = Spacing.minTouchTarget),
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
