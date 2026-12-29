package com.laptopcontrol.app.ui.screens.settings

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.R
import com.laptopcontrol.app.ui.components.LeashEditorialHeading
import com.laptopcontrol.app.ui.components.OnlineStatusChip
import com.laptopcontrol.app.ui.model.MainUiState
import com.laptopcontrol.app.ui.model.ScreenDataMode
import com.laptopcontrol.app.ui.theme.LeashCanvas
import com.laptopcontrol.app.ui.theme.LeashCardOat
import com.laptopcontrol.app.ui.theme.LeashControlBorder
import com.laptopcontrol.app.ui.theme.LeashInk
import com.laptopcontrol.app.ui.theme.LeashMuted
import com.laptopcontrol.app.ui.theme.LeashStrongSurface
import com.laptopcontrol.app.ui.theme.Spacing
import com.laptopcontrol.app.ui.theme.StatusRed

@Composable
fun SettingsScreen(
    uiState: MainUiState,
    onToggleNotifications: (Boolean) -> Unit,
    onUnpairConfirmed: () -> Unit = {},
    modifier: Modifier = Modifier,
) {
    val laptop = uiState.laptop
    val isOnline = uiState.dataMode == ScreenDataMode.Online && laptop.isOnline
    var showUnpairDialog by remember { mutableStateOf(false) }

    if (showUnpairDialog) {
        AlertDialog(
            onDismissRequest = { showUnpairDialog = false },
            containerColor = LeashCanvas,
            title = { Text(stringResource(R.string.unpair_dialog_title), color = LeashInk) },
            text = { Text(stringResource(R.string.unpair_dialog_body), color = LeashMuted) },
            confirmButton = {
                Button(
                    onClick = {
                        showUnpairDialog = false
                        onUnpairConfirmed()
                    },
                    colors = ButtonDefaults.buttonColors(containerColor = StatusRed, contentColor = LeashCanvas),
                    shape = RoundedCornerShape(10.dp),
                    modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                ) {
                    Text(stringResource(R.string.unpair_confirm))
                }
            },
            dismissButton = {
                TextButton(
                    onClick = { showUnpairDialog = false },
                    modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                ) {
                    Text(stringResource(R.string.cancel), color = LeashInk)
                }
            },
        )
    }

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
        HorizontalDivider(color = LeashControlBorder.copy(alpha = 0.45f))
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

        // Local phone notification toggle (single accessible switch stop)
        HorizontalDivider(color = LeashControlBorder.copy(alpha = 0.45f))
        SwitchRow(
            title = "Command notifications",
            subtitle = "Local status confirmations inside this app",
            checked = uiState.notificationsEnabled,
            onCheckedChange = onToggleNotifications,
        )

        // Read-only laptop settings synced from GET /status (`SEC-47`)
        HorizontalDivider(color = LeashControlBorder.copy(alpha = 0.45f))
        ReadOnlySettingRow(
            title = "Wrong password alerts",
            value = if (uiState.laptopSettingsLoaded) {
                if (uiState.wrongPasswordAlertEnabled) "Enabled on laptop" else "Disabled on laptop"
            } else {
                stringResource(R.string.wrong_password_readonly)
            },
            subtitle = "Windows Security Event ID 4625 monitoring is configured on your laptop.",
        )

        HorizontalDivider(color = LeashControlBorder.copy(alpha = 0.45f))
        ReadOnlySettingRow(
            title = "Photo retention",
            value = stringResource(R.string.photo_retention_readonly, uiState.photoRetentionDays),
            subtitle = "Encrypted snapshots are pruned on your laptop by the Windows service.",
        )

        HorizontalDivider(color = LeashControlBorder.copy(alpha = 0.45f))
        Spacer(modifier = Modifier.height(8.dp))

        // One-phone notice + Unpair/Reset action (`SEC-18`)
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(14.dp))
                .background(LeashCardOat)
                .border(1.dp, LeashControlBorder.copy(alpha = 0.55f), RoundedCornerShape(14.dp))
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Text(
                text = "One phone per laptop",
                style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
                color = LeashInk,
                modifier = Modifier.semantics { heading() },
            )
            Text(
                text = "Resetting this phone deletes its Keystore signing key and encrypted pairing secrets. To re-pair, reset or reinstall Leash on your Windows 11 laptop.",
                style = MaterialTheme.typography.bodySmall,
                color = LeashMuted,
            )
            OutlinedButton(
                onClick = { showUnpairDialog = true },
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = Spacing.minTouchTarget),
                shape = RoundedCornerShape(10.dp),
                border = BorderStroke(1.dp, StatusRed),
            ) {
                Text(stringResource(R.string.unpair_button), color = StatusRed)
            }
        }

        Spacer(modifier = Modifier.height(12.dp))
    }
}

@Composable
private fun ReadOnlySettingRow(
    title: String,
    value: String,
    subtitle: String,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.titleSmall.copy(fontWeight = FontWeight.SemiBold),
            color = LeashInk,
        )
        Text(
            text = value,
            style = MaterialTheme.typography.bodyMedium.copy(fontWeight = FontWeight.Medium),
            color = LeashInk,
        )
        Text(
            text = subtitle,
            style = MaterialTheme.typography.bodySmall,
            color = LeashMuted,
        )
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
            .toggleable(
                value = checked,
                role = Role.Switch,
                onValueChange = onCheckedChange,
            )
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
            onCheckedChange = null,
            colors = SwitchDefaults.colors(
                checkedThumbColor = LeashCanvas,
                checkedTrackColor = LeashInk,
                uncheckedThumbColor = LeashControlBorder,
                uncheckedTrackColor = LeashStrongSurface,
                uncheckedBorderColor = LeashControlBorder,
            ),
        )
    }
}
