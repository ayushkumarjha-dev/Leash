package com.laptopcontrol.app.ui.screens.performance

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.BatteryChargingFull
import androidx.compose.material.icons.outlined.BatteryStd
import androidx.compose.material.icons.outlined.DeviceThermostat
import androidx.compose.material.icons.outlined.SensorsOff
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.ui.components.CircularGauge
import com.laptopcontrol.app.ui.components.EmptyStateCard
import com.laptopcontrol.app.ui.components.ErrorStateCard
import com.laptopcontrol.app.ui.components.LoadingStateCard
import com.laptopcontrol.app.ui.components.MetricLineChartCard
import com.laptopcontrol.app.ui.components.OfflineBanner
import com.laptopcontrol.app.ui.components.OnlineStatusChip
import com.laptopcontrol.app.ui.model.HistoryRange
import com.laptopcontrol.app.ui.model.MainUiState
import com.laptopcontrol.app.ui.model.MockData
import com.laptopcontrol.app.ui.model.ScreenDataMode
import com.laptopcontrol.app.ui.theme.LaptopTheme
import com.laptopcontrol.app.ui.theme.Spacing
import com.laptopcontrol.app.ui.theme.tabular

@Composable
fun PerformanceScreen(
    uiState: MainUiState,
    onSelectRange: (HistoryRange) -> Unit,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val ext = LaptopTheme.colors
    val laptop = uiState.laptop
    val isOffline = uiState.dataMode == ScreenDataMode.Offline || !laptop.isOnline
    val series = uiState.liveHistory ?: MockData.seriesFor(uiState.selectedRange)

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
            Column {
                Text(
                    text = "Performance",
                    style = MaterialTheme.typography.headlineMedium,
                    color = ext.textPrimary,
                )
                Text(
                    text = if (isOffline) "Last updated ${laptop.lastSeenLabel}" else "Live · every 2 seconds",
                    style = MaterialTheme.typography.bodySmall,
                    color = ext.textSecondary,
                )
            }
            OnlineStatusChip(isOnline = !isOffline && uiState.dataMode != ScreenDataMode.Error)
        }

        if (uiState.dataMode == ScreenDataMode.Loading) {
            LoadingStateCard("Waiting for telemetry stream…")
            return@Column
        }
        if (uiState.dataMode == ScreenDataMode.Empty) {
            EmptyStateCard(
                title = "No performance data yet",
                message = "Once your laptop connects, CPU, RAM, battery, and temperature history will appear here.",
                actionLabel = "Show live sample",
                onAction = onRetry,
            )
            return@Column
        }
        if (uiState.dataMode == ScreenDataMode.Error) {
            ErrorStateCard(
                title = "Telemetry stream interrupted",
                message = "WebSocket /live disconnected unexpectedly. Tap retry to reconnect.",
                onAction = onRetry,
            )
            return@Column
        }
        if (isOffline) {
            OfflineBanner(
                lastSeenLabel = laptop.lastSeenLabel,
                reason = "Charts display the last recorded values.",
                onRetry = onRetry,
            )
        }

        // Gauges card
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(Spacing.cardCorner))
                .background(ext.glassFill)
                .border(1.dp, ext.outlineSubtle, RoundedCornerShape(Spacing.cardCorner))
                .padding(vertical = 20.dp, horizontal = 12.dp),
            horizontalArrangement = Arrangement.SpaceEvenly,
        ) {
            CircularGauge(
                label = "CPU",
                valuePercent = laptop.cpuPercent,
                subtitle = if (isOffline) "Stale reading" else "8 cores active",
                accentColor = MaterialTheme.colorScheme.primary,
            )
            CircularGauge(
                label = "RAM",
                valuePercent = laptop.ramPercent,
                subtitle = "${laptop.ramUsedGb} / ${laptop.ramTotalGb.toInt()} GB",
                accentColor = ext.success,
            )
        }

        // Battery & Temperature cards
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // Battery
            Column(
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(Spacing.cardCorner))
                    .background(ext.glassFill)
                    .border(1.dp, ext.outlineSubtle, RoundedCornerShape(Spacing.cardCorner))
                    .padding(Spacing.cardPadding),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = if (laptop.isCharging) Icons.Outlined.BatteryChargingFull else Icons.Outlined.BatteryStd,
                        contentDescription = null,
                        tint = ext.success,
                        modifier = Modifier.size(20.dp),
                    )
                    Text(
                        text = "Battery",
                        style = MaterialTheme.typography.titleSmall,
                        color = ext.textSecondary,
                    )
                }
                Text(
                    text = "${laptop.batteryPercent}%",
                    style = MaterialTheme.typography.headlineSmall.tabular().copy(fontWeight = FontWeight.Bold),
                    color = ext.textPrimary,
                )
                LinearProgressIndicator(
                    progress = { laptop.batteryPercent / 100f },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(6.dp)
                        .clip(RoundedCornerShape(3.dp)),
                    color = ext.success,
                    trackColor = ext.outlineSubtle,
                    strokeCap = StrokeCap.Round,
                    gapSize = 0.dp,
                    drawStopIndicator = {},
                )
                Text(
                    text = if (laptop.isCharging) "Plugged in · Charging" else "On battery",
                    style = MaterialTheme.typography.bodySmall,
                    color = ext.textTertiary,
                )
            }

            // Temperature (explicit Unavailable state when missing)
            val tempAvailable = uiState.sensorTemperatureAvailable && laptop.temperatureCelsius != null
            Column(
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(Spacing.cardCorner))
                    .background(ext.glassFill)
                    .border(1.dp, ext.outlineSubtle, RoundedCornerShape(Spacing.cardCorner))
                    .padding(Spacing.cardPadding),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = if (tempAvailable) Icons.Outlined.DeviceThermostat else Icons.Outlined.SensorsOff,
                        contentDescription = null,
                        tint = if (tempAvailable) ext.warning else ext.textTertiary,
                        modifier = Modifier.size(20.dp),
                    )
                    Text(
                        text = "Temperature",
                        style = MaterialTheme.typography.titleSmall,
                        color = ext.textSecondary,
                    )
                }
                if (tempAvailable) {
                    val temp = laptop.temperatureCelsius!!
                    Text(
                        text = "${temp.toInt()}°C",
                        style = MaterialTheme.typography.headlineSmall.tabular().copy(fontWeight = FontWeight.Bold),
                        color = ext.textPrimary,
                    )
                    LinearProgressIndicator(
                        progress = { ((temp - 25f) / 75f).coerceIn(0f, 1f) },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(6.dp)
                            .clip(RoundedCornerShape(3.dp)),
                        color = ext.warning,
                        trackColor = ext.outlineSubtle,
                        strokeCap = StrokeCap.Round,
                        gapSize = 0.dp,
                        drawStopIndicator = {},
                    )
                    Text(
                        text = "CPU package · Warm",
                        style = MaterialTheme.typography.bodySmall,
                        color = ext.textTertiary,
                    )
                } else {
                    Text(
                        text = "Unavailable",
                        style = MaterialTheme.typography.titleLarge.copy(fontWeight = FontWeight.SemiBold),
                        color = ext.textSecondary,
                    )
                    Spacer(modifier = Modifier.height(6.dp))
                    Text(
                        text = "Sensor not exposed by Windows. Install LibreHardwareMonitor to enable.",
                        style = MaterialTheme.typography.bodySmall,
                        color = ext.textTertiary,
                    )
                }
            }
        }

        // Range selector
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "History",
                style = MaterialTheme.typography.titleMedium,
                color = ext.textPrimary,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                HistoryRange.entries.forEach { range ->
                    FilterChip(
                        selected = uiState.selectedRange == range,
                        onClick = { onSelectRange(range) },
                        label = {
                            Text(
                                text = range.label,
                                style = MaterialTheme.typography.labelMedium.tabular(),
                            )
                        },
                    )
                }
            }
        }

        MetricLineChartCard(
            title = "CPU usage",
            currentValue = "${laptop.cpuPercent.toInt()}%",
            unitLabel = "Last ${uiState.selectedRange.label} · 0–100%",
            points = series.cpu,
            minBound = 0f,
            maxBound = 100f,
            accentColor = MaterialTheme.colorScheme.primary,
        )

        MetricLineChartCard(
            title = "RAM usage",
            currentValue = "${laptop.ramPercent.toInt()}%",
            unitLabel = "Last ${uiState.selectedRange.label} · ${laptop.ramUsedGb} GB used",
            points = series.ram,
            minBound = 0f,
            maxBound = 100f,
            accentColor = ext.success,
        )

        if (uiState.sensorTemperatureAvailable && laptop.temperatureCelsius != null) {
            MetricLineChartCard(
                title = "CPU temperature",
                currentValue = "${laptop.temperatureCelsius.toInt()}°C",
                unitLabel = "Last ${uiState.selectedRange.label} · 30–100°C",
                points = series.temperature,
                minBound = 30f,
                maxBound = 100f,
                accentColor = ext.warning,
            )
        }

        Spacer(modifier = Modifier.height(8.dp))
    }
}
