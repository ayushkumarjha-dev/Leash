package com.laptopcontrol.app.ui.screens.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.DeleteOutline
import androidx.compose.material.icons.outlined.Fingerprint
import androidx.compose.material.icons.outlined.History
import androidx.compose.material.icons.outlined.LaptopWindows
import androidx.compose.material.icons.outlined.LinkOff
import androidx.compose.material.icons.outlined.Notifications
import androidx.compose.material.icons.outlined.Palette
import androidx.compose.material.icons.outlined.Public
import androidx.compose.material.icons.outlined.QrCodeScanner
import androidx.compose.material.icons.outlined.Wifi
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.ui.components.OnlineStatusChip
import com.laptopcontrol.app.ui.model.MainUiState
import com.laptopcontrol.app.ui.model.ScreenDataMode
import com.laptopcontrol.app.ui.theme.LaptopTheme
import com.laptopcontrol.app.ui.theme.Spacing
import com.laptopcontrol.app.ui.theme.ThemeMode
import com.laptopcontrol.app.ui.theme.tabular

@Composable
fun SettingsScreen(
    uiState: MainUiState,
    themeMode: ThemeMode,
    onChangeTheme: (ThemeMode) -> Unit,
    onToggleNotifications: (Boolean) -> Unit,
    onToggleWrongPasswordAlerts: (Boolean) -> Unit,
    onChangeRetention: (Int) -> Unit,
    onChangeDataMode: (ScreenDataMode) -> Unit,
    onToggleTempSensor: (Boolean) -> Unit,
    onOpenWelcomePreview: () -> Unit,
    onOpenUnlockPreview: () -> Unit,
    onUpdateRemoteUrl: (String) -> Unit = {},
    onUnpair: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val ext = LaptopTheme.colors
    val laptop = uiState.laptop
    var showRemoteDialog by remember { mutableStateOf(false) }
    var remoteDraft by remember(laptop.tailscaleAddress) { mutableStateOf(laptop.tailscaleAddress) }

    if (showRemoteDialog) {
        AlertDialog(
            onDismissRequest = { showRemoteDialog = false },
            title = { Text("Cloudflare Worker URL") },
            text = {
                OutlinedTextField(
                    value = remoteDraft,
                    onValueChange = { remoteDraft = it },
                    label = { Text("https://laptopcontrol-relay.….workers.dev") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        onUpdateRemoteUrl(remoteDraft)
                        showRemoteDialog = false
                    },
                ) {
                    Text("Save & Connect")
                }
            },
            dismissButton = {
                TextButton(onClick = { showRemoteDialog = false }) {
                    Text("Cancel")
                }
            },
        )
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(Color.Transparent)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = Spacing.screenPadding, vertical = 16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Text(
            text = "Settings",
            style = MaterialTheme.typography.headlineMedium,
            color = ext.textPrimary,
        )

        // Paired laptop card
        SettingsSectionCard(title = "Paired laptop") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Icon(
                        imageVector = Icons.Outlined.LaptopWindows,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.size(28.dp),
                    )
                    Column {
                        Text(
                            text = laptop.name,
                            style = MaterialTheme.typography.titleMedium,
                            color = ext.textPrimary,
                        )
                        Text(
                            text = laptop.osVersion,
                            style = MaterialTheme.typography.bodySmall,
                            color = ext.textSecondary,
                        )
                    }
                }
                OnlineStatusChip(isOnline = uiState.dataMode == ScreenDataMode.Online && laptop.isOnline)
            }
            Spacer(modifier = Modifier.height(8.dp))
            OutlinedButton(
                onClick = onUnpair,
                modifier = Modifier.fillMaxWidth().heightIn(min = Spacing.minTouchTarget),
                shape = RoundedCornerShape(Spacing.buttonCorner),
                colors = ButtonDefaults.outlinedButtonColors(contentColor = ext.danger),
            ) {
                Icon(Icons.Outlined.LinkOff, contentDescription = null, modifier = Modifier.size(18.dp))
                Spacer(modifier = Modifier.width(8.dp))
                Text("Unpair laptop (requires fingerprint)")
            }
        }

        // Theme & appearance
        SettingsSectionCard(title = "Appearance") {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Icon(Icons.Outlined.Palette, contentDescription = null, tint = ext.textSecondary, modifier = Modifier.size(20.dp))
                Text("Theme", style = MaterialTheme.typography.titleSmall, color = ext.textPrimary)
            }
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                ThemeMode.entries.forEach { mode ->
                    FilterChip(
                        selected = themeMode == mode,
                        onClick = { onChangeTheme(mode) },
                        label = { Text(mode.name) },
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }

        // Notifications & retention
        SettingsSectionCard(title = "Alerts & privacy") {
            SwitchSettingRow(
                icon = Icons.Outlined.Notifications,
                title = "Remote command notifications",
                subtitle = "Notify when actions run on ${laptop.name}",
                checked = uiState.notificationsEnabled,
                onCheckedChange = onToggleNotifications,
            )
            HorizontalDivider(color = ext.outlineSubtle)
            SwitchSettingRow(
                icon = Icons.Outlined.Fingerprint,
                title = "Wrong password alerts",
                subtitle = "Notify on Security Event ID 4625",
                checked = uiState.wrongPasswordAlertEnabled,
                onCheckedChange = onToggleWrongPasswordAlerts,
            )
            HorizontalDivider(color = ext.outlineSubtle)
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Icon(Icons.Outlined.DeleteOutline, contentDescription = null, tint = ext.textSecondary, modifier = Modifier.size(20.dp))
                    Text("Photo retention", style = MaterialTheme.typography.titleSmall, color = ext.textPrimary)
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf(7, 14, 30).forEach { days ->
                        FilterChip(
                            selected = uiState.photoRetentionDays == days,
                            onClick = { onChangeRetention(days) },
                            label = { Text("$days days", style = MaterialTheme.typography.labelMedium.tabular()) },
                        )
                    }
                }
            }
        }

        // Connection addresses
        SettingsSectionCard(title = "Connection addresses") {
            AddressRow(
                icon = Icons.Outlined.Wifi,
                label = "Local Wi-Fi / Hotspot",
                address = laptop.localAddress,
            )
            HorizontalDivider(color = ext.outlineSubtle)
            AddressRow(
                icon = Icons.Outlined.Public,
                label = "Cloudflare Worker (Remote)",
                address = laptop.tailscaleAddress.ifBlank { "Not configured (tap Edit)" },
            )
            TextButton(
                onClick = {
                    remoteDraft = laptop.tailscaleAddress
                    showRemoteDialog = true
                },
                modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
            ) {
                Text("Edit Cloudflare Worker URL")
            }
        }

        // Recent activity
        SettingsSectionCard(title = "Recent activity") {
            if (uiState.activityLog.isEmpty()) {
                Text(
                    text = "No activity recorded yet.",
                    style = MaterialTheme.typography.bodySmall,
                    color = ext.textSecondary,
                )
            } else {
                uiState.activityLog.forEachIndexed { index, entry ->
                    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text(
                                text = entry.title,
                                style = MaterialTheme.typography.titleSmall,
                                color = if (entry.isAlert) ext.danger else ext.textPrimary,
                                modifier = Modifier.weight(1f),
                            )
                            Text(
                                text = entry.timestamp,
                                style = MaterialTheme.typography.labelSmall,
                                color = ext.textTertiary,
                            )
                        }
                        Text(
                            text = entry.detail,
                            style = MaterialTheme.typography.bodySmall,
                            color = ext.textSecondary,
                        )
                    }
                    if (index < uiState.activityLog.lastIndex) {
                        HorizontalDivider(color = ext.outlineSubtle)
                    }
                }
            }
        }

        // Connection & re-pairing
        SettingsSectionCard(title = "Pairing") {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                TextButton(
                    onClick = onOpenWelcomePreview,
                    modifier = Modifier.weight(1f).heightIn(min = Spacing.minTouchTarget),
                ) {
                    Icon(Icons.Outlined.QrCodeScanner, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Scan new QR")
                }
                TextButton(
                    onClick = onOpenUnlockPreview,
                    modifier = Modifier.weight(1f).heightIn(min = Spacing.minTouchTarget),
                ) {
                    Icon(Icons.Outlined.Fingerprint, contentDescription = null, modifier = Modifier.size(16.dp))
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Lock app")
                }
            }
        }

        Spacer(modifier = Modifier.height(8.dp))
    }
}

@Composable
private fun SettingsSectionCard(
    title: String,
    content: @Composable () -> Unit,
) {
    val ext = LaptopTheme.colors
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Spacing.cardCorner))
            .background(ext.glassFill)
            .border(1.dp, ext.outlineSubtle, RoundedCornerShape(Spacing.cardCorner))
            .padding(Spacing.cardPadding),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = title,
            style = MaterialTheme.typography.labelLarge.copy(fontWeight = FontWeight.SemiBold),
            color = MaterialTheme.colorScheme.primary,
        )
        content()
    }
}

@Composable
private fun SwitchSettingRow(
    icon: ImageVector,
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    val ext = LaptopTheme.colors
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .heightIn(min = Spacing.minTouchTarget)
            .clickable { onCheckedChange(!checked) },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(icon, contentDescription = null, tint = ext.textSecondary, modifier = Modifier.size(20.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.titleSmall, color = ext.textPrimary)
            Text(subtitle, style = MaterialTheme.typography.bodySmall, color = ext.textSecondary)
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

@Composable
private fun AddressRow(
    icon: ImageVector,
    label: String,
    address: String,
) {
    val ext = LaptopTheme.colors
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Icon(icon, contentDescription = null, tint = MaterialTheme.colorScheme.primary, modifier = Modifier.size(20.dp))
        Column {
            Text(label, style = MaterialTheme.typography.titleSmall, color = ext.textPrimary)
            Text(address, style = MaterialTheme.typography.bodySmall.tabular(), color = ext.textSecondary)
        }
    }
}
