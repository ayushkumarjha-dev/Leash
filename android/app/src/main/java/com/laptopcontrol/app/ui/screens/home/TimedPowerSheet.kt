package com.laptopcontrol.app.ui.screens.home

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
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
import androidx.compose.material.icons.outlined.Add
import androidx.compose.material.icons.outlined.Remove
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedIconButton
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.R
import com.laptopcontrol.app.ui.model.PowerAction
import com.laptopcontrol.app.ui.theme.LaptopTheme
import com.laptopcontrol.app.ui.theme.LeashControlBorder
import com.laptopcontrol.app.ui.theme.LeashInk
import com.laptopcontrol.app.ui.theme.LeashMuted
import com.laptopcontrol.app.ui.theme.LeashStrongSurface
import com.laptopcontrol.app.ui.theme.Spacing
import com.laptopcontrol.app.ui.theme.tabular
import kotlin.math.roundToInt

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun TimedPowerBottomSheet(
    onDismiss: () -> Unit,
    onSchedule: (PowerAction, Int) -> Unit,
) {
    val ext = LaptopTheme.colors
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var selectedAction by remember { mutableStateOf(PowerAction.Shutdown) }
    var selectedMinutes by remember { mutableIntStateOf(30) }
    val presets = listOf(15, 30, 60)

    fun snapTo5Min(raw: Float): Int = (((raw / 5f).roundToInt()) * 5).coerceIn(5, 180)

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.surface,
        shape = RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = Spacing.screenPadding)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text(
                text = "Schedule timed power",
                style = MaterialTheme.typography.headlineSmall,
                color = ext.textPrimary,
                modifier = Modifier.semantics { heading() },
            )

            FlowRow(
                modifier = Modifier.fillMaxWidth().selectableGroup(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                listOf(PowerAction.Shutdown, PowerAction.Restart).forEach { action ->
                    FilterChip(
                        selected = selectedAction == action,
                        onClick = { selectedAction = action },
                        label = { Text(action.title) },
                        border = FilterChipDefaults.filterChipBorder(
                            enabled = true,
                            selected = selectedAction == action,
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

            Text(
                text = "Presets",
                style = MaterialTheme.typography.labelLarge,
                color = ext.textSecondary,
            )
            FlowRow(
                modifier = Modifier.fillMaxWidth().selectableGroup(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                presets.forEach { minutes ->
                    FilterChip(
                        selected = selectedMinutes == minutes,
                        onClick = { selectedMinutes = minutes },
                        label = {
                            Text(
                                text = "$minutes min",
                                style = MaterialTheme.typography.labelMedium.tabular(),
                            )
                        },
                        border = FilterChipDefaults.filterChipBorder(
                            enabled = true,
                            selected = selectedMinutes == minutes,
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

            val delayDescription = pluralStringResource(R.plurals.power_minutes, selectedMinutes, selectedMinutes)
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(16.dp))
                    .background(ext.raisedSurface)
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "Custom delay",
                        style = MaterialTheme.typography.titleSmall,
                        color = ext.textSecondary,
                    )
                    Text(
                        text = if (selectedMinutes >= 60) {
                            "${selectedMinutes / 60}h ${selectedMinutes % 60}m"
                        } else {
                            "$selectedMinutes min"
                        },
                        style = MaterialTheme.typography.titleMedium.tabular(),
                        color = ext.textPrimary,
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedIconButton(
                        onClick = { selectedMinutes = (selectedMinutes - 5).coerceIn(5, 180) },
                        enabled = selectedMinutes > 5,
                        border = BorderStroke(1.dp, LeashControlBorder),
                        modifier = Modifier.size(Spacing.minTouchTarget),
                    ) {
                        Icon(Icons.Outlined.Remove, contentDescription = "Decrease delay by 5 minutes", tint = LeashInk)
                    }
                    Slider(
                        value = selectedMinutes.toFloat(),
                        onValueChange = { selectedMinutes = snapTo5Min(it) },
                        valueRange = 5f..180f,
                        steps = 34,
                        modifier = Modifier
                            .weight(1f)
                            .semantics {
                                contentDescription = "Custom delay in minutes"
                                stateDescription = delayDescription
                            },
                    )
                    OutlinedIconButton(
                        onClick = { selectedMinutes = (selectedMinutes + 5).coerceIn(5, 180) },
                        enabled = selectedMinutes < 180,
                        border = BorderStroke(1.dp, LeashControlBorder),
                        modifier = Modifier.size(Spacing.minTouchTarget),
                    ) {
                        Icon(Icons.Outlined.Add, contentDescription = "Increase delay by 5 minutes", tint = LeashInk)
                    }
                }
            }

            Spacer(modifier = Modifier.height(4.dp))

            Button(
                onClick = { onSchedule(selectedAction, selectedMinutes) },
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 52.dp),
                shape = RoundedCornerShape(Spacing.buttonCorner),
            ) {
                Text("Schedule ${selectedAction.title.lowercase()} in $selectedMinutes min")
            }

            TextButton(
                onClick = onDismiss,
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = Spacing.minTouchTarget),
            ) {
                Text(stringResource(R.string.cancel))
            }
        }
    }
}
