package com.laptopcontrol.app.ui.components

import android.os.SystemClock
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Fingerprint
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.R
import com.laptopcontrol.app.ui.theme.LeashCanvas
import com.laptopcontrol.app.ui.theme.LeashControlBorder
import com.laptopcontrol.app.ui.theme.LeashInk
import com.laptopcontrol.app.ui.theme.LeashMuted
import com.laptopcontrol.app.ui.theme.Spacing
import kotlinx.coroutines.launch

/**
 * Pure monotonic hold-progress calculator independent of Android `MotionDurationScale`
 * so `ANIMATOR_DURATION_SCALE = 0` ("Remove animations") cannot bypass the safety hold.
 */
object HoldTimerMath {
    const val MIN_SAFETY_HOLD_MS = 1_400L

    fun progress(startElapsedMs: Long, nowElapsedMs: Long, holdDurationMs: Long): Float {
        val required = holdDurationMs.coerceAtLeast(MIN_SAFETY_HOLD_MS)
        val elapsed = (nowElapsedMs - startElapsedMs).coerceAtLeast(0L)
        return (elapsed.toFloat() / required.toFloat()).coerceIn(0f, 1f)
    }

    fun isComplete(startElapsedMs: Long, nowElapsedMs: Long, holdDurationMs: Long): Boolean {
        val required = holdDurationMs.coerceAtLeast(MIN_SAFETY_HOLD_MS)
        return (nowElapsedMs - startElapsedMs) >= required
    }
}

@Composable
fun HoldToConfirmButton(
    label: String,
    accentColor: Color,
    containerColor: Color,
    onConfirmed: () -> Unit,
    modifier: Modifier = Modifier,
    holdDurationMs: Long = HoldTimerMath.MIN_SAFETY_HOLD_MS,
) {
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val currentOnConfirmed by rememberUpdatedState(onConfirmed)
    var progress by remember { mutableFloatStateOf(0f) }
    var isHolding by remember { mutableStateOf(false) }
    var showConfirmDialog by remember { mutableStateOf(false) }

    val effectiveHoldMs = holdDurationMs.coerceAtLeast(HoldTimerMath.MIN_SAFETY_HOLD_MS)
    val buttonText = if (isHolding) "Keep holding…" else "Hold to $label"

    if (showConfirmDialog) {
        AlertDialog(
            onDismissRequest = { showConfirmDialog = false },
            containerColor = LeashCanvas,
            title = {
                Text(
                    text = "Confirm $label?",
                    color = LeashInk,
                )
            },
            text = {
                Text(
                    text = "This action proceeds to biometric verification before sending the command to your laptop.",
                    color = LeashMuted,
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        showConfirmDialog = false
                        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                        currentOnConfirmed()
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = accentColor,
                        contentColor = Color.White,
                    ),
                    shape = RoundedCornerShape(10.dp),
                    modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                ) {
                    Text("Confirm")
                }
            },
            dismissButton = {
                TextButton(
                    onClick = { showConfirmDialog = false },
                    modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                ) {
                    Text(stringResource(R.string.cancel), color = LeashInk)
                }
            },
        )
    }

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = 56.dp)
                .clip(RoundedCornerShape(Spacing.buttonCorner))
                .background(containerColor)
                .border(1.dp, LeashControlBorder, RoundedCornerShape(Spacing.buttonCorner))
                .focusable()
                .onKeyEvent { event ->
                    if (event.type == KeyEventType.KeyUp &&
                        (event.key == Key.Enter || event.key == Key.Spacebar || event.key == Key.DirectionCenter)
                    ) {
                        showConfirmDialog = true
                        true
                    } else {
                        false
                    }
                }
                .semantics(mergeDescendants = true) {
                    role = Role.Button
                    contentDescription = "Press and hold to $label, or activate to confirm with dialog"
                    customActions = listOf(
                        CustomAccessibilityAction("Confirm $label") {
                            showConfirmDialog = true
                            true
                        },
                    )
                }
                .pointerInput(effectiveHoldMs) {
                    detectTapGestures(
                        onPress = {
                            isHolding = true
                            haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                            val startElapsed = SystemClock.elapsedRealtime()
                            val job = scope.launch {
                                progress = 0f
                                while (!HoldTimerMath.isComplete(startElapsed, SystemClock.elapsedRealtime(), effectiveHoldMs)) {
                                    withFrameNanos { }
                                    progress = HoldTimerMath.progress(startElapsed, SystemClock.elapsedRealtime(), effectiveHoldMs)
                                }
                                progress = 1f
                                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                currentOnConfirmed()
                            }
                            tryAwaitRelease()
                            isHolding = false
                            if (job.isActive) {
                                job.cancel()
                                val releaseStart = SystemClock.elapsedRealtime()
                                val startProgress = progress
                                scope.launch {
                                    while (progress > 0f && !isHolding) {
                                        withFrameNanos { }
                                        val frac = ((SystemClock.elapsedRealtime() - releaseStart) / 180f).coerceIn(0f, 1f)
                                        progress = startProgress * (1f - frac)
                                    }
                                    if (!isHolding) progress = 0f
                                }
                            }
                        },
                    )
                },
            contentAlignment = Alignment.Center,
        ) {
            // Sweeping accent fill background
            Box(
                modifier = Modifier
                    .matchParentSize()
                    .drawWithContent {
                        if (progress > 0f) {
                            drawRect(
                                color = accentColor,
                                size = size.copy(width = size.width * progress),
                            )
                        }
                    },
            )

            // Base high-contrast layer (accent on container)
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(horizontal = 16.dp, vertical = 14.dp)
                    .drawWithContent {
                        clipRect(left = size.width * progress) {
                            this@drawWithContent.drawContent()
                        }
                    },
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.Center,
            ) {
                Icon(
                    imageVector = Icons.Outlined.Fingerprint,
                    contentDescription = null,
                    tint = accentColor,
                    modifier = Modifier.size(20.dp),
                )
                Spacer(modifier = Modifier.width(8.dp))
                Text(
                    text = buttonText,
                    style = MaterialTheme.typography.labelLarge,
                    color = accentColor,
                    textAlign = TextAlign.Center,
                )
            }

            // Clipped inverted high-contrast layer (white on sweeping accent)
            if (progress > 0f) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 14.dp)
                        .drawWithContent {
                            clipRect(right = size.width * progress) {
                                this@drawWithContent.drawContent()
                            }
                        },
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.Center,
                ) {
                    Icon(
                        imageVector = Icons.Outlined.Fingerprint,
                        contentDescription = null,
                        tint = Color.White,
                        modifier = Modifier.size(20.dp),
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(
                        text = buttonText,
                        style = MaterialTheme.typography.labelLarge,
                        color = Color.White,
                        textAlign = TextAlign.Center,
                    )
                }
            }
        }

        // Accessible single-tap / Switch Access / keyboard alternative (opens confirmation dialog)
        TextButton(
            onClick = { showConfirmDialog = true },
            modifier = Modifier
                .fillMaxWidth()
                .heightIn(min = Spacing.minTouchTarget),
        ) {
            Text(
                text = stringResource(R.string.hold_confirm_alternative),
                style = MaterialTheme.typography.labelMedium,
                color = LeashInk,
            )
        }
    }
}
