package com.laptopcontrol.app.ui.screens.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.ui.components.LeashEditorialHeading
import com.laptopcontrol.app.ui.components.OnlineStatusChip
import com.laptopcontrol.app.ui.model.MainUiState
import com.laptopcontrol.app.ui.model.ScreenDataMode
import com.laptopcontrol.app.ui.theme.LeashCanvas
import com.laptopcontrol.app.ui.theme.LeashCardOat
import com.laptopcontrol.app.ui.theme.LeashHairline
import com.laptopcontrol.app.ui.theme.LeashInk
import com.laptopcontrol.app.ui.theme.LeashMuted
import com.laptopcontrol.app.ui.theme.LeashStrongSurface
import com.laptopcontrol.app.ui.theme.tabular

@Composable
fun SettingsScreen(
    uiState: MainUiState,
    onToggleNotifications: (Boolean) -> Unit,
    onToggleWrongPasswordAlerts: (Boolean) -> Unit,
    onChangeRetention: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val laptop = uiState.laptop
    val isOnline = uiState.dataMode == ScreenDataMode.Online && laptop.isOnline

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(LeashCanvas)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 20.dp, vertical = 18.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        LeashEditorialHeading(
            leadBold = "Settings.",
            statementSerif = "Your paired laptop and preferences.",
        )

        Spacer(modifier = Modifier.height(4.dp))

        // Paired laptop row
        HorizontalDivider(color = LeashHairline)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 12.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(
                    text = "Paired laptop",
                    style = MaterialTheme.typography.bodySmall,
                    color = LeashMuted,
                )
                Text(
                    text = laptop.name,
                    style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.SemiBold),
                    color = LeashInk,
                )
                Text(
                    text = laptop.connectionType.label,
                    style = MaterialTheme.typography.bodySmall,
                    color = LeashMuted,
                )
            }
            OnlineStatusChip(isOnline = isOnline)
        }

        // Notifications toggle
        HorizontalDivider(color = LeashHairline)
        SwitchRow(
            title = "Command notifications",
            subtitle = "Notify when remote actions complete",
            checked = uiState.notificationsEnabled,
            onCheckedChange = onToggleNotifications,
        )

        // Wrong password alerts toggle
        HorizontalDivider(color = LeashHairline)
        SwitchRow(
            title = "Wrong password alerts",
            subtitle = "Notify on Windows Security Event ID 4625",
            checked = uiState.wrongPasswordAlertEnabled,
            onCheckedChange = onToggleWrongPasswordAlerts,
        )

        // Photo retention
        HorizontalDivider(color = LeashHairline)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(vertical = 10.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = "Photo retention",
                style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                color = LeashInk,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf(7, 14, 30).forEach { days ->
                    FilterChip(
                        selected = uiState.photoRetentionDays == days,
                        onClick = { onChangeRetention(days) },
                        label = { Text("$days days", style = MaterialTheme.typography.labelMedium.tabular()) },
                        colors = FilterChipDefaults.filterChipColors(
                            selectedContainerColor = LeashStrongSurface,
                            selectedLabelColor = LeashInk,
                            labelColor = LeashMuted,
                        ),
                    )
                }
            }
        }

        HorizontalDivider(color = LeashHairline)
        Spacer(modifier = Modifier.height(8.dp))

        // One-phone notice
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(14.dp))
                .background(LeashCardOat)
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            Text(
                text = "One phone per laptop",
                style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                color = LeashInk,
            )
            Text(
                text = "To change the paired phone or reset pairing, uninstall and reinstall Leash on your Windows 11 laptop.",
                style = MaterialTheme.typography.bodySmall,
                color = LeashMuted,
            )
        }

        Spacer(modifier = Modifier.height(12.dp))
    }
}

@Composable
private fun SwitchRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = 56.dp)
            .clickable { onCheckedChange(!checked) }
            .padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                color = LeashInk,
            )
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = LeashMuted,
            )
        }
        Switch(
            checked = checked,
            onCheckedChange = onCheckedChange,
            colors = SwitchDefaults.colors(
                checkedThumbColor = LeashCanvas,
                checkedTrackColor = LeashInk,
            ),
        )
    }
}
