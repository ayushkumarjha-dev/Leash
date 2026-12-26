package com.laptopcontrol.app.ui.screens.home

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.ui.model.PowerAction
import com.laptopcontrol.app.ui.theme.LaptopTheme
import com.laptopcontrol.app.ui.theme.Spacing
import com.laptopcontrol.app.ui.theme.tabular

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TimedPowerBottomSheet(
    onDismiss: () -> Unit,
    onSchedule: (PowerAction, Int) -> Unit,
) {
    val ext = LaptopTheme.colors
    var selectedAction by remember { mutableStateOf(PowerAction.Shutdown) }
    var selectedMinutes by remember { mutableIntStateOf(30) }
    val presets = listOf(15, 30, 60)

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        containerColor = MaterialTheme.colorScheme.surface,
        shape = RoundedCornerShape(topStart = 24.dp, topEnd = 24.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = Spacing.screenPadding)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text(
                text = "Schedule timed power",
                style = MaterialTheme.typography.headlineSmall,
                color = ext.textPrimary,
            )

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                listOf(PowerAction.Shutdown, PowerAction.Restart).forEach { action ->
                    FilterChip(
                        selected = selectedAction == action,
                        onClick = { selectedAction = action },
                        label = { Text(action.title) },
                        modifier = Modifier.weight(1f),
                    )
                }
            }

            Text(
                text = "Presets",
                style = MaterialTheme.typography.labelLarge,
                color = ext.textSecondary,
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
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
                        modifier = Modifier.weight(1f),
                    )
                }
            }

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
                Slider(
                    value = selectedMinutes.toFloat(),
                    onValueChange = { selectedMinutes = it.toInt().coerceIn(5, 180) },
                    valueRange = 5f..180f,
                )
            }

            Spacer(modifier = Modifier.height(4.dp))

            Button(
                onClick = { onSchedule(selectedAction, selectedMinutes) },
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp),
                shape = RoundedCornerShape(Spacing.buttonCorner),
            ) {
                Text("Schedule ${selectedAction.title.lowercase()} in $selectedMinutes min")
            }

            TextButton(
                onClick = onDismiss,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(48.dp),
            ) {
                Text("Cancel")
            }
        }
    }
}
