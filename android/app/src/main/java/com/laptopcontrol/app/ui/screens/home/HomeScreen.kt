package com.laptopcontrol.app.ui.screens.home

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
import androidx.compose.material.icons.outlined.BatteryChargingFull
import androidx.compose.material.icons.outlined.BatteryStd
import androidx.compose.material.icons.outlined.Bedtime
import androidx.compose.material.icons.outlined.Cancel
import androidx.compose.material.icons.outlined.DeviceThermostat
import androidx.compose.material.icons.outlined.LaptopWindows
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.Memory
import androidx.compose.material.icons.outlined.PowerSettingsNew
import androidx.compose.material.icons.outlined.RestartAlt
import androidx.compose.material.icons.outlined.Schedule
import androidx.compose.material.icons.outlined.Speed
import androidx.compose.material3.ButtonDefaults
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.ui.components.ConnectionTypeChip
import com.laptopcontrol.app.ui.components.EmptyStateCard
import com.laptopcontrol.app.ui.components.ErrorStateCard
import com.laptopcontrol.app.ui.components.LoadingStateCard
import com.laptopcontrol.app.ui.components.OfflineBanner
import com.laptopcontrol.app.ui.components.OnlineStatusChip
import com.laptopcontrol.app.ui.model.MainUiState
import com.laptopcontrol.app.ui.model.PowerAction
import com.laptopcontrol.app.ui.model.ScreenDataMode
import com.laptopcontrol.app.ui.model.TimedPowerState
import com.laptopcontrol.app.ui.theme.LaptopTheme
import com.laptopcontrol.app.ui.theme.Spacing
import com.laptopcontrol.app.ui.theme.tabular

@Composable
fun HomeScreen(
    uiState: MainUiState,
    onPowerActionClick: (PowerAction) -> Unit,
    onOpenTimedPower: () -> Unit,
    onCancelTimedPower: () -> Unit,
    onRetryConnection: () -> Unit,
    onOpenPerformance: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val ext = LaptopTheme.colors
    val laptop = uiState.laptop
    val isOffline = uiState.dataMode == ScreenDataMode.Offline || !laptop.isOnline
    val controlsEnabled = uiState.dataMode == ScreenDataMode.Online && laptop.isOnline

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(Color.Transparent)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = Spacing.screenPadding, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        // Header card
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(Spacing.cardCorner))
                .background(ext.glassFill)
                .border(1.dp, ext.outlineSubtle, RoundedCornerShape(Spacing.cardCorner))
                .padding(Spacing.cardPadding),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(48.dp)
                        .clip(RoundedCornerShape(14.dp))
                        .background(MaterialTheme.colorScheme.primaryContainer),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Outlined.LaptopWindows,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.size(26.dp),
                    )
                }
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = laptop.name,
                        style = MaterialTheme.typography.headlineSmall,
                        color = ext.textPrimary,
                    )
                    Text(
                        text = "Last seen ${laptop.lastSeenLabel}",
                        style = MaterialTheme.typography.bodySmall,
                        color = ext.textSecondary,
                    )
                }
            }
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OnlineStatusChip(isOnline = !isOffline && uiState.dataMode != ScreenDataMode.Error)
                ConnectionTypeChip(connectionType = laptop.connectionType)
                Spacer(modifier = Modifier.weight(1f))
                Text(
                    text = "Up ${laptop.uptimeLabel}",
                    style = MaterialTheme.typography.labelSmall.tabular(),
                    color = ext.textTertiary,
                )
            }
        }

        // State feedback banners
        if (uiState.dataMode == ScreenDataMode.Loading) {
            LoadingStateCard("Connecting to ${laptop.name}…")
            return@Column
        }
        if (uiState.dataMode == ScreenDataMode.Empty) {
            EmptyStateCard(
                title = "No laptop paired yet",
                message = "Scan the QR code in the Windows tray window to connect your first laptop.",
                actionLabel = "Reconnect demo laptop",
                onAction = onRetryConnection,
            )
            return@Column
        }
        if (uiState.dataMode == ScreenDataMode.Error) {
            ErrorStateCard(
                title = "Could not reach laptop agent",
                message = "The TLS handshake failed or the certificate changed. Check that LaptopControl is running on Windows.",
                onAction = onRetryConnection,
            )
            return@Column
        }
        if (isOffline) {
            OfflineBanner(
                lastSeenLabel = laptop.lastSeenLabel,
                onRetry = onRetryConnection,
            )
        }

        // Active timed power countdown banner
        uiState.timedPower?.let { timed ->
            TimedCountdownBanner(
                timedPower = timed,
                enabled = controlsEnabled,
                onCancel = onCancelTimedPower,
            )
        }

        // Quick telemetry row
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "Live status",
                style = MaterialTheme.typography.titleMedium,
                color = ext.textPrimary,
            )
            TextButton(
                onClick = onOpenPerformance,
                modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
            ) {
                Text("Details")
            }
        }

        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                CompactMetricCard(
                    icon = Icons.Outlined.Speed,
                    label = "CPU",
                    value = "${laptop.cpuPercent.toInt()}%",
                    sublabel = if (isOffline) "Stale" else "Normal load",
                    accent = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.weight(1f),
                    onClick = onOpenPerformance,
                )
                CompactMetricCard(
                    icon = Icons.Outlined.Memory,
                    label = "RAM",
                    value = "${laptop.ramPercent.toInt()}%",
                    sublabel = "${laptop.ramUsedGb} / ${laptop.ramTotalGb.toInt()} GB",
                    accent = ext.success,
                    modifier = Modifier.weight(1f),
                    onClick = onOpenPerformance,
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                CompactMetricCard(
                    icon = if (laptop.isCharging) Icons.Outlined.BatteryChargingFull else Icons.Outlined.BatteryStd,
                    label = "Battery",
                    value = "${laptop.batteryPercent}%",
                    sublabel = if (laptop.isCharging) "Charging" else "On battery",
                    accent = ext.success,
                    modifier = Modifier.weight(1f),
                    onClick = onOpenPerformance,
                )
                val tempValue = if (uiState.sensorTemperatureAvailable && laptop.temperatureCelsius != null) {
                    "${laptop.temperatureCelsius.toInt()}°C"
                } else {
                    "Unavailable"
                }
                CompactMetricCard(
                    icon = Icons.Outlined.DeviceThermostat,
                    label = "Temp",
                    value = tempValue,
                    sublabel = if (tempValue == "Unavailable") "Sensor missing" else "CPU package",
                    accent = if (tempValue == "Unavailable") ext.textTertiary else ext.warning,
                    modifier = Modifier.weight(1f),
                    onClick = onOpenPerformance,
                )
            }
        }

        // Power controls
        Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
            Text(
                text = "Power controls",
                style = MaterialTheme.typography.titleMedium,
                color = ext.textPrimary,
            )
            if (!controlsEnabled) {
                Text(
                    text = "Power controls are disabled while your laptop is offline.",
                    style = MaterialTheme.typography.bodySmall,
                    color = ext.textSecondary,
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                PowerActionTile(
                    title = "Lock",
                    subtitle = "Instant",
                    icon = Icons.Outlined.Lock,
                    accent = MaterialTheme.colorScheme.primary,
                    container = MaterialTheme.colorScheme.primaryContainer,
                    enabled = controlsEnabled,
                    onClick = { onPowerActionClick(PowerAction.Lock) },
                    modifier = Modifier.weight(1f),
                )
                PowerActionTile(
                    title = "Sleep",
                    subtitle = "Low power",
                    icon = Icons.Outlined.Bedtime,
                    accent = ext.warning,
                    container = ext.warningContainer,
                    enabled = controlsEnabled,
                    onClick = { onPowerActionClick(PowerAction.Sleep) },
                    modifier = Modifier.weight(1f),
                )
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                PowerActionTile(
                    title = "Restart",
                    subtitle = "Hold to confirm",
                    icon = Icons.Outlined.RestartAlt,
                    accent = ext.warning,
                    container = ext.warningContainer,
                    enabled = controlsEnabled,
                    onClick = { onPowerActionClick(PowerAction.Restart) },
                    modifier = Modifier.weight(1f),
                )
                PowerActionTile(
                    title = "Shutdown",
                    subtitle = "Hold to confirm",
                    icon = Icons.Outlined.PowerSettingsNew,
                    accent = ext.danger,
                    container = ext.dangerContainer,
                    enabled = controlsEnabled,
                    onClick = { onPowerActionClick(PowerAction.Shutdown) },
                    modifier = Modifier.weight(1f),
                )
            }

            OutlinedButton(
                onClick = onOpenTimedPower,
                enabled = controlsEnabled,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp),
                shape = RoundedCornerShape(Spacing.buttonCorner),
            ) {
                Icon(Icons.Outlined.Schedule, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(modifier = Modifier.width(8.dp))
                Text("Schedule timed shutdown or restart")
            }
        }

        Spacer(modifier = Modifier.height(8.dp))
    }
}

@Composable
fun TimedCountdownBanner(
    timedPower: TimedPowerState,
    enabled: Boolean,
    onCancel: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val ext = LaptopTheme.colors
    val minutes = timedPower.remainingSeconds / 60
    val seconds = timedPower.remainingSeconds % 60
    val formatted = "%02d:%02d".format(minutes, seconds)

    Row(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Spacing.cardCorner))
            .background(ext.warningContainer)
            .border(1.dp, ext.warning.copy(alpha = 0.4f), RoundedCornerShape(Spacing.cardCorner))
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(
            imageVector = Icons.Outlined.Schedule,
            contentDescription = "Scheduled power action",
            tint = ext.warning,
            modifier = Modifier.size(22.dp),
        )
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = "${timedPower.action.title} in $formatted",
                style = MaterialTheme.typography.titleSmall.tabular().copy(fontWeight = FontWeight.SemiBold),
                color = ext.textPrimary,
            )
            Text(
                text = "Tap cancel to keep your laptop running",
                style = MaterialTheme.typography.bodySmall,
                color = ext.textSecondary,
            )
        }
        TextButton(
            onClick = onCancel,
            enabled = enabled,
            colors = ButtonDefaults.textButtonColors(contentColor = ext.danger),
            modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
        ) {
            Icon(Icons.Outlined.Cancel, contentDescription = null, modifier = Modifier.size(16.dp))
            Spacer(modifier = Modifier.width(4.dp))
            Text("Cancel")
        }
    }
}

@Composable
private fun CompactMetricCard(
    icon: ImageVector,
    label: String,
    value: String,
    sublabel: String,
    accent: Color,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val ext = LaptopTheme.colors
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(Spacing.cardCorner))
            .background(ext.glassFill)
            .border(1.dp, ext.outlineSubtle, RoundedCornerShape(Spacing.cardCorner))
            .clickable(onClick = onClick)
            .padding(Spacing.cardPadding)
            .semantics { contentDescription = "$label $value, $sublabel" },
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelMedium,
                color = ext.textSecondary,
            )
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = accent,
                modifier = Modifier.size(18.dp),
            )
        }
        Text(
            text = value,
            style = MaterialTheme.typography.titleLarge.tabular().copy(fontWeight = FontWeight.Bold),
            color = ext.textPrimary,
            maxLines = 1,
        )
        Text(
            text = sublabel,
            style = MaterialTheme.typography.bodySmall,
            color = ext.textTertiary,
            maxLines = 1,
        )
    }
}

@Composable
private fun PowerActionTile(
    title: String,
    subtitle: String,
    icon: ImageVector,
    accent: Color,
    container: Color,
    enabled: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val ext = LaptopTheme.colors
    Column(
        modifier = modifier
            .heightIn(min = 96.dp)
            .alpha(if (enabled) 1f else 0.45f)
            .clip(RoundedCornerShape(Spacing.cardCorner))
            .background(ext.glassFill)
            .border(1.dp, ext.outlineSubtle, RoundedCornerShape(Spacing.cardCorner))
            .clickable(enabled = enabled, onClick = onClick)
            .padding(Spacing.cardPadding)
            .semantics {
                contentDescription = "$title, $subtitle" + if (!enabled) ", disabled while offline" else ""
            },
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(
            modifier = Modifier
                .size(40.dp)
                .clip(CircleShape)
                .background(container),
            contentAlignment = Alignment.Center,
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = accent,
                modifier = Modifier.size(20.dp),
            )
        }
        Column {
            Text(
                text = title,
                style = MaterialTheme.typography.titleMedium,
                color = ext.textPrimary,
            )
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = ext.textSecondary,
            )
        }
    }
}
