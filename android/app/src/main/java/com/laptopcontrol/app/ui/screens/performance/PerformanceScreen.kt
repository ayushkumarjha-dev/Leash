package com.laptopcontrol.app.ui.screens.performance

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.BatteryChargingFull
import androidx.compose.material.icons.outlined.BatteryStd
import androidx.compose.material.icons.outlined.DeviceThermostat
import androidx.compose.material.icons.outlined.SensorsOff
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.R
import com.laptopcontrol.app.ui.components.LeashEditorialHeading
import com.laptopcontrol.app.ui.components.MetricLineChartCard
import com.laptopcontrol.app.ui.components.OnlineStatusChip
import com.laptopcontrol.app.ui.model.HistoryRange
import com.laptopcontrol.app.ui.model.MainUiState
import com.laptopcontrol.app.ui.model.ScreenDataMode
import com.laptopcontrol.app.ui.theme.LeashCanvas
import com.laptopcontrol.app.ui.theme.LeashCardOat
import com.laptopcontrol.app.ui.theme.LeashControlBorder
import com.laptopcontrol.app.ui.theme.LeashInk
import com.laptopcontrol.app.ui.theme.LeashMuted
import com.laptopcontrol.app.ui.theme.LeashStrongSurface
import com.laptopcontrol.app.ui.theme.Spacing
import com.laptopcontrol.app.ui.theme.tabular

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PerformanceScreen(
    uiState: MainUiState,
    onSelectRange: (HistoryRange) -> Unit,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val laptop = uiState.laptop
    val isOnline = uiState.dataMode == ScreenDataMode.Online && laptop.isOnline
    val series = uiState.liveHistory

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(LeashCanvas)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp, vertical = 18.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        FlowRow(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Column {
                LeashEditorialHeading(
                    leadBold = "Performance.",
                    statementSerif = if (isOnline) "Live metrics." else "Offline.",
                )
                Text(
                    text = if (isOnline) "Updated every 2 seconds" else uiState.cachedAtLabel ?: "No cached samples yet",
                    style = MaterialTheme.typography.bodySmall,
                    color = LeashMuted,
                )
            }
            OnlineStatusChip(
                isOnline = isOnline,
                isConnecting = uiState.dataMode == ScreenDataMode.Loading,
            )
        }

        if (!isOnline) {
            OutlinedButton(
                onClick = onRetry,
                modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                shape = RoundedCornerShape(10.dp),
                border = BorderStroke(1.dp, LeashControlBorder),
            ) {
                Text(stringResource(R.string.retry_connection), color = LeashInk)
            }
        }

        // Battery & Temperature row
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Column(
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(16.dp))
                    .background(LeashCardOat)
                    .border(1.dp, LeashControlBorder.copy(alpha = 0.55f), RoundedCornerShape(16.dp))
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = if (laptop.isCharging) Icons.Outlined.BatteryChargingFull else Icons.Outlined.BatteryStd,
                        contentDescription = null,
                        tint = LeashInk,
                        modifier = Modifier.size(18.dp),
                    )
                    Text("Battery", style = MaterialTheme.typography.labelMedium, color = LeashMuted)
                }
                val batOk = (isOnline || uiState.isCachedData) && laptop.batteryPercent > 0
                Text(
                    text = if (batOk) "${laptop.batteryPercent}%" else "Unavailable",
                    style = MaterialTheme.typography.titleLarge.tabular().copy(fontWeight = FontWeight.Bold),
                    color = LeashInk,
                )
                if (batOk) {
                    LinearProgressIndicator(
                        progress = { laptop.batteryPercent / 100f },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(6.dp)
                            .clip(RoundedCornerShape(3.dp))
                            .border(0.5.dp, LeashControlBorder, RoundedCornerShape(3.dp)),
                        color = LeashInk,
                        trackColor = LeashControlBorder.copy(alpha = 0.25f),
                        strokeCap = StrokeCap.Round,
                        gapSize = 0.dp,
                        drawStopIndicator = {},
                    )
                }
                Text(
                    text = if (!batOk) "Sensor missing" else if (laptop.isCharging) "Charging" else "On battery",
                    style = MaterialTheme.typography.bodySmall,
                    color = LeashMuted,
                )
            }

            val tempOk = uiState.sensorTemperatureAvailable && laptop.temperatureCelsius != null
            Column(
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(16.dp))
                    .background(LeashCardOat)
                    .border(1.dp, LeashControlBorder.copy(alpha = 0.55f), RoundedCornerShape(16.dp))
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(
                        imageVector = if (tempOk) Icons.Outlined.DeviceThermostat else Icons.Outlined.SensorsOff,
                        contentDescription = null,
                        tint = LeashInk,
                        modifier = Modifier.size(18.dp),
                    )
                    Text("Temperature", style = MaterialTheme.typography.labelMedium, color = LeashMuted)
                }
                Text(
                    text = if (tempOk) "${laptop.temperatureCelsius!!.toInt()}°C" else "Unavailable",
                    style = MaterialTheme.typography.titleLarge.tabular().copy(fontWeight = FontWeight.Bold),
                    color = LeashInk,
                )
                Text(
                    text = if (tempOk) "CPU package" else "Sensor missing",
                    style = MaterialTheme.typography.bodySmall,
                    color = LeashMuted,
                )
            }
        }

        // Range pills wrapped cleanly via FlowRow (`A11Y-AND-11`)
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = "History",
                style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                color = LeashInk,
                modifier = Modifier.semantics { heading() },
            )
            FlowRow(
                modifier = Modifier.fillMaxWidth().selectableGroup(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                HistoryRange.entries.forEach { range ->
                    FilterChip(
                        selected = uiState.selectedRange == range,
                        onClick = { onSelectRange(range) },
                        label = { Text(range.label, style = MaterialTheme.typography.labelMedium.tabular()) },
                        border = FilterChipDefaults.filterChipBorder(
                            enabled = true,
                            selected = uiState.selectedRange == range,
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
        }

        if (series == null) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(LeashCardOat)
                    .border(1.dp, LeashControlBorder.copy(alpha = 0.55f), RoundedCornerShape(16.dp))
                    .padding(24.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = "Waiting for live samples…",
                    style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                    color = LeashInk,
                )
                Text(
                    text = "Live CPU and RAM charts appear automatically as your laptop streams real telemetry.",
                    style = MaterialTheme.typography.bodySmall,
                    color = LeashMuted,
                )
            }
        } else {
            MetricLineChartCard(
                title = "CPU usage",
                currentValue = "${laptop.cpuPercent.toInt()}%",
                unitLabel = "Last ${uiState.selectedRange.label} · 0–100%",
                points = series.cpu,
                minBound = 0f,
                maxBound = 100f,
                accentColor = LeashInk,
                unitSuffix = "%",
            )
            MetricLineChartCard(
                title = "RAM usage",
                currentValue = "${laptop.ramPercent.toInt()}%",
                unitLabel = "Last ${uiState.selectedRange.label} · %.1f GB used".format(laptop.ramUsedGb),
                points = series.ram,
                minBound = 0f,
                maxBound = 100f,
                accentColor = LeashInk,
                unitSuffix = "%",
            )
            if (uiState.sensorTemperatureAvailable && laptop.temperatureCelsius != null && series.temperature.size >= 2) {
                MetricLineChartCard(
                    title = "CPU temperature",
                    currentValue = "${laptop.temperatureCelsius.toInt()}°C",
                    unitLabel = "Last ${uiState.selectedRange.label} · 30–100°C",
                    points = series.temperature,
                    minBound = 30f,
                    maxBound = 100f,
                    accentColor = LeashInk,
                    unitSuffix = "°C",
                )
            }
        }

        Spacer(modifier = Modifier.height(8.dp))
    }
}
