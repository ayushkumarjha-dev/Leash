package com.laptopcontrol.app.ui.screens.home

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.BatteryChargingFull
import androidx.compose.material.icons.outlined.BatteryStd
import androidx.compose.material.icons.outlined.Bedtime
import androidx.compose.material.icons.outlined.Cancel
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.CloudOff
import androidx.compose.material.icons.outlined.DeviceThermostat
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.Memory
import androidx.compose.material.icons.outlined.PowerSettingsNew
import androidx.compose.material.icons.outlined.RestartAlt
import androidx.compose.material.icons.outlined.Schedule
import androidx.compose.material.icons.outlined.Speed
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.R
import com.laptopcontrol.app.ui.components.ConnectionTypeChip
import com.laptopcontrol.app.ui.components.LeashEditorialHeading
import com.laptopcontrol.app.ui.components.OnlineStatusChip
import com.laptopcontrol.app.ui.model.ActionStatus
import com.laptopcontrol.app.ui.model.MainUiState
import com.laptopcontrol.app.ui.model.PowerAction
import com.laptopcontrol.app.ui.model.PowerActionFeedback
import com.laptopcontrol.app.ui.model.ScreenDataMode
import com.laptopcontrol.app.ui.model.TimedPowerState
import com.laptopcontrol.app.ui.theme.LeashCanvas
import com.laptopcontrol.app.ui.theme.LeashCardOat
import com.laptopcontrol.app.ui.theme.LeashControlBorder
import com.laptopcontrol.app.ui.theme.LeashInk
import com.laptopcontrol.app.ui.theme.LeashMuted
import com.laptopcontrol.app.ui.theme.LeashStrongSurface
import com.laptopcontrol.app.ui.theme.MonoFontFamily
import com.laptopcontrol.app.ui.theme.Spacing
import com.laptopcontrol.app.ui.theme.StatusGreen
import com.laptopcontrol.app.ui.theme.StatusRed
import com.laptopcontrol.app.ui.theme.tabular

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun HomeScreen(
    uiState: MainUiState,
    onPowerActionClick: (PowerAction) -> Unit,
    onRetryPowerAction: (PowerAction) -> Unit,
    onOpenTimedPower: () -> Unit,
    onCancelTimedPower: () -> Unit,
    onRetryConnection: () -> Unit,
    onOpenPerformance: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val laptop = uiState.laptop
    val isOnline = uiState.dataMode == ScreenDataMode.Online && laptop.isOnline
    val isLoading = uiState.dataMode == ScreenDataMode.Loading

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(LeashCanvas)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp, vertical = 18.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        LeashEditorialHeading(
            leadBold = "${laptop.name}.",
            statementSerif = when {
                isOnline -> "Your laptop is online."
                isLoading -> "Connecting now…"
                else -> "Currently unreachable."
            },
        )

        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
            modifier = Modifier.fillMaxWidth(),
        ) {
            OnlineStatusChip(isOnline = isOnline, isConnecting = isLoading)
            ConnectionTypeChip(connectionType = laptop.connectionType)
            if (isOnline && laptop.uptimeLabel != "—") {
                Text(
                    text = "Up ${laptop.uptimeLabel}",
                    style = MaterialTheme.typography.labelSmall.tabular(),
                    color = LeashMuted,
                    modifier = Modifier.align(Alignment.CenterVertically),
                )
            }
        }

        // Cached / offline notice with Retry connection button (`A11Y-AND-15`)
        if (!isOnline) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(LeashCardOat)
                    .border(1.dp, LeashControlBorder, RoundedCornerShape(16.dp))
                    .padding(14.dp)
                    .semantics { liveRegion = LiveRegionMode.Polite },
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    if (isLoading) {
                        CircularProgressIndicator(color = LeashInk, strokeWidth = 2.dp, modifier = Modifier.size(16.dp))
                    } else {
                        Icon(Icons.Outlined.CloudOff, contentDescription = null, tint = StatusRed, modifier = Modifier.size(18.dp))
                    }
                    Text(
                        text = when {
                            isLoading && uiState.cachedAtLabel != null ->
                                stringResource(R.string.connecting_status_cached, uiState.cachedAtLabel)
                            isLoading -> stringResource(R.string.connecting_status)
                            uiState.cachedAtLabel != null ->
                                stringResource(R.string.offline_status_cached, uiState.cachedAtLabel)
                            else -> stringResource(R.string.offline_status_reconnecting)
                        },
                        style = MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.Medium),
                        color = LeashInk,
                    )
                }
                if (!isLoading) {
                    OutlinedButton(
                        onClick = onRetryConnection,
                        modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                        shape = RoundedCornerShape(10.dp),
                        border = BorderStroke(1.dp, LeashControlBorder),
                    ) {
                        Text(stringResource(R.string.retry_connection), color = LeashInk)
                    }
                }
            }
        }

        uiState.timedPower?.let { timed ->
            TimedCountdownBanner(
                timedPower = timed,
                enabled = isOnline,
                onCancel = onCancelTimedPower,
            )
        }

        // 2x2 Metrics grid
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                MetricTile(
                    icon = Icons.Outlined.Speed,
                    label = "CPU",
                    value = if (uiState.isCachedData || isOnline) "${laptop.cpuPercent.toInt()}%" else "Unavailable",
                    sublabel = if (isOnline) "Live" else uiState.cachedAtLabel ?: "Waiting",
                    onClick = onOpenPerformance,
                    modifier = Modifier.weight(1f),
                )
                MetricTile(
                    icon = Icons.Outlined.Memory,
                    label = "RAM",
                    value = if (uiState.isCachedData || isOnline) "${laptop.ramPercent.toInt()}%" else "Unavailable",
                    sublabel = if ((uiState.isCachedData || isOnline) && laptop.ramTotalGb > 0f) {
                        "%.1f / %.0f GB".format(laptop.ramUsedGb, laptop.ramTotalGb)
                    } else {
                        "Waiting"
                    },
                    onClick = onOpenPerformance,
                    modifier = Modifier.weight(1f),
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                MetricTile(
                    icon = if (laptop.isCharging) Icons.Outlined.BatteryChargingFull else Icons.Outlined.BatteryStd,
                    label = "Battery",
                    value = if ((uiState.isCachedData || isOnline) && laptop.batteryPercent > 0) "${laptop.batteryPercent}%" else "Unavailable",
                    sublabel = if ((uiState.isCachedData || isOnline) && laptop.batteryPercent > 0) {
                        if (laptop.isCharging) "Charging" else "On battery"
                    } else {
                        "Sensor missing"
                    },
                    onClick = onOpenPerformance,
                    modifier = Modifier.weight(1f),
                )
                val tempOk = uiState.sensorTemperatureAvailable && laptop.temperatureCelsius != null
                MetricTile(
                    icon = Icons.Outlined.DeviceThermostat,
                    label = "Temperature",
                    value = if (tempOk) "${laptop.temperatureCelsius!!.toInt()}°C" else "Unavailable",
                    sublabel = if (tempOk) "CPU package" else "Sensor missing",
                    onClick = onOpenPerformance,
                    modifier = Modifier.weight(1f),
                )
            }
        }

        // Power controls
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(
                text = "Power controls",
                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                color = LeashInk,
                modifier = Modifier.semantics { heading() },
            )
            val offlineHint = stringResource(R.string.power_disabled_offline)
            if (!isOnline) {
                Text(
                    text = offlineHint,
                    style = MaterialTheme.typography.bodySmall,
                    color = LeashMuted,
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                PowerButtonTile(
                    action = PowerAction.Lock,
                    subtitle = "Fingerprint",
                    icon = Icons.Outlined.Lock,
                    enabled = isOnline,
                    disabledReason = offlineHint,
                    feedback = uiState.powerFeedback[PowerAction.Lock],
                    onClick = { onPowerActionClick(PowerAction.Lock) },
                    onRetry = { onRetryPowerAction(PowerAction.Lock) },
                    modifier = Modifier.weight(1f),
                )
                PowerButtonTile(
                    action = PowerAction.Sleep,
                    subtitle = "Fingerprint",
                    icon = Icons.Outlined.Bedtime,
                    enabled = isOnline,
                    disabledReason = offlineHint,
                    feedback = uiState.powerFeedback[PowerAction.Sleep],
                    onClick = { onPowerActionClick(PowerAction.Sleep) },
                    onRetry = { onRetryPowerAction(PowerAction.Sleep) },
                    modifier = Modifier.weight(1f),
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                PowerButtonTile(
                    action = PowerAction.Restart,
                    subtitle = "Hold to confirm",
                    icon = Icons.Outlined.RestartAlt,
                    enabled = isOnline,
                    disabledReason = offlineHint,
                    feedback = uiState.powerFeedback[PowerAction.Restart],
                    onClick = { onPowerActionClick(PowerAction.Restart) },
                    onRetry = { onRetryPowerAction(PowerAction.Restart) },
                    modifier = Modifier.weight(1f),
                )
                PowerButtonTile(
                    action = PowerAction.Shutdown,
                    subtitle = "Hold to confirm",
                    icon = Icons.Outlined.PowerSettingsNew,
                    enabled = isOnline,
                    disabledReason = offlineHint,
                    feedback = uiState.powerFeedback[PowerAction.Shutdown],
                    onClick = { onPowerActionClick(PowerAction.Shutdown) },
                    onRetry = { onRetryPowerAction(PowerAction.Shutdown) },
                    modifier = Modifier.weight(1f),
                )
            }

            Button(
                onClick = onOpenTimedPower,
                enabled = isOnline,
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 50.dp)
                    .semantics {
                        if (!isOnline) stateDescription = offlineHint
                    },
                shape = RoundedCornerShape(10.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = LeashInk,
                    contentColor = LeashCanvas,
                    disabledContainerColor = LeashInk.copy(alpha = 0.25f),
                    disabledContentColor = LeashCanvas,
                ),
            ) {
                Icon(Icons.Outlined.Schedule, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(modifier = Modifier.width(8.dp))
                Text("Timer")
            }
        }
    }
}

@Composable
private fun MetricTile(
    icon: ImageVector,
    label: String,
    value: String,
    sublabel: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(16.dp))
            .background(LeashCardOat)
            .border(1.dp, LeashControlBorder.copy(alpha = 0.55f), RoundedCornerShape(16.dp))
            .clickable(role = Role.Button, onClick = onClick)
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelMedium,
                color = LeashMuted,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f),
            )
            Icon(icon, contentDescription = null, tint = LeashInk, modifier = Modifier.size(18.dp))
        }
        Text(
            text = value,
            style = MaterialTheme.typography.titleLarge.tabular().copy(fontWeight = FontWeight.Bold),
            color = LeashInk,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = sublabel,
            style = MaterialTheme.typography.bodySmall,
            color = LeashMuted,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
private fun PowerButtonTile(
    action: PowerAction,
    subtitle: String,
    icon: ImageVector,
    enabled: Boolean,
    disabledReason: String,
    feedback: PowerActionFeedback?,
    onClick: () -> Unit,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val status = feedback?.status ?: ActionStatus.Idle
    val isSending = status == ActionStatus.Sending
    val isDone = status == ActionStatus.Done
    val isFailed = status == ActionStatus.Failed
    val clickable = enabled && !isSending

    Column(
        modifier = modifier
            .clip(RoundedCornerShape(16.dp))
            .background(LeashCardOat)
            .border(
                1.dp,
                when {
                    isFailed -> StatusRed
                    isDone -> StatusGreen
                    else -> LeashControlBorder
                },
                RoundedCornerShape(16.dp),
            )
            .alpha(if (enabled) 1f else 0.55f)
            .clickable(
                enabled = clickable,
                role = Role.Button,
                onClick = if (isFailed) onRetry else onClick,
            )
            .semantics(mergeDescendants = true) {
                if (!enabled) {
                    stateDescription = disabledReason
                } else if (isDone || isFailed || isSending) {
                    liveRegion = LiveRegionMode.Polite
                }
            }
            .heightIn(min = 96.dp)
            .padding(14.dp),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(36.dp)
                    .clip(RoundedCornerShape(10.dp))
                    .background(LeashStrongSurface),
                contentAlignment = Alignment.Center,
            ) {
                when {
                    isSending -> CircularProgressIndicator(color = LeashInk, strokeWidth = 2.dp, modifier = Modifier.size(18.dp))
                    isDone -> Icon(Icons.Outlined.CheckCircle, contentDescription = null, tint = StatusGreen, modifier = Modifier.size(20.dp))
                    isFailed -> Icon(Icons.Outlined.ErrorOutline, contentDescription = null, tint = StatusRed, modifier = Modifier.size(20.dp))
                    else -> Icon(icon, contentDescription = null, tint = if (action.isDestructive) StatusRed else LeashInk, modifier = Modifier.size(20.dp))
                }
            }
            if (isFailed) {
                Text(
                    text = stringResource(R.string.retry),
                    style = MaterialTheme.typography.labelSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = StatusRed,
                )
            }
        }
        Spacer(modifier = Modifier.height(10.dp))
        Text(
            text = action.title,
            style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
            color = LeashInk,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = when {
                isSending -> "Sending…"
                isDone -> stringResource(R.string.done)
                isFailed -> feedback?.error ?: "Failed — tap to retry"
                else -> subtitle
            },
            style = MaterialTheme.typography.bodySmall,
            color = when {
                isDone -> StatusGreen
                isFailed -> StatusRed
                else -> LeashMuted
            },
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

@Composable
fun TimedCountdownBanner(
    timedPower: TimedPowerState,
    enabled: Boolean,
    onCancel: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val minutes = timedPower.remainingSeconds / 60
    val seconds = timedPower.remainingSeconds % 60
    val formatted = "%02d:%02d".format(minutes, seconds)

    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(LeashStrongSurface)
            .border(1.dp, LeashControlBorder, RoundedCornerShape(16.dp))
            .padding(horizontal = 16.dp, vertical = 12.dp)
            .semantics { liveRegion = LiveRegionMode.Polite },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(Icons.Outlined.Schedule, contentDescription = null, tint = LeashInk, modifier = Modifier.size(20.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = "${timedPower.action.title} in $formatted",
                style = MaterialTheme.typography.titleSmall.copy(fontFamily = MonoFontFamily, fontWeight = FontWeight.SemiBold),
                color = LeashInk,
            )
            Text(
                text = "Tap cancel to keep your laptop running",
                style = MaterialTheme.typography.bodySmall,
                color = LeashMuted,
            )
        }
        TextButton(
            onClick = onCancel,
            enabled = enabled,
            colors = ButtonDefaults.textButtonColors(contentColor = StatusRed),
            modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
        ) {
            Icon(Icons.Outlined.Cancel, contentDescription = null, modifier = Modifier.size(16.dp))
            Spacer(modifier = Modifier.width(4.dp))
            Text(stringResource(R.string.cancel))
        }
    }
}
