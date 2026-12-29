package com.laptopcontrol.app.ui.screens.home

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.Bedtime
import androidx.compose.material.icons.outlined.Fingerprint
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.PowerSettingsNew
import androidx.compose.material.icons.outlined.RestartAlt
import androidx.compose.material.icons.outlined.WarningAmber
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.R
import com.laptopcontrol.app.ui.components.HoldToConfirmButton
import com.laptopcontrol.app.ui.model.PowerAction
import com.laptopcontrol.app.ui.theme.LaptopTheme
import com.laptopcontrol.app.ui.theme.LeashControlBorder
import com.laptopcontrol.app.ui.theme.Spacing

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PowerConfirmBottomSheet(
    action: PowerAction,
    laptopName: String,
    onDismiss: () -> Unit,
    onConfirm: (PowerAction) -> Unit,
) {
    val ext = LaptopTheme.colors
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val accent = when {
        action.isDestructive && action == PowerAction.Shutdown -> ext.danger
        action.isDestructive || action == PowerAction.Sleep -> ext.warning
        else -> MaterialTheme.colorScheme.primary
    }
    val container = when {
        action.isDestructive && action == PowerAction.Shutdown -> ext.dangerContainer
        action.isDestructive || action == PowerAction.Sleep -> ext.warningContainer
        else -> MaterialTheme.colorScheme.primaryContainer
    }
    val icon = when (action) {
        PowerAction.Lock -> Icons.Outlined.Lock
        PowerAction.Sleep -> Icons.Outlined.Bedtime
        PowerAction.Restart -> Icons.Outlined.RestartAlt
        PowerAction.Shutdown -> Icons.Outlined.PowerSettingsNew
    }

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
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(14.dp),
            ) {
                Box(
                    modifier = Modifier
                        .size(48.dp)
                        .clip(CircleShape)
                        .background(container),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(icon, contentDescription = null, tint = accent, modifier = Modifier.size(24.dp))
                }
                Column {
                    Text(
                        text = "${action.verb}?",
                        style = MaterialTheme.typography.headlineSmall,
                        color = ext.textPrimary,
                        modifier = Modifier.semantics { heading() },
                    )
                    Text(
                        text = laptopName,
                        style = MaterialTheme.typography.bodySmall,
                        color = ext.textSecondary,
                    )
                }
            }

            Text(
                text = action.effect,
                style = MaterialTheme.typography.bodyLarge,
                color = ext.textSecondary,
            )

            if (action.unreachableWarning) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clip(RoundedCornerShape(14.dp))
                        .background(ext.warningContainer)
                        .border(1.dp, LeashControlBorder, RoundedCornerShape(14.dp))
                        .padding(12.dp),
                    verticalAlignment = Alignment.Top,
                    horizontalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Icon(
                        imageVector = Icons.Outlined.WarningAmber,
                        contentDescription = null,
                        tint = ext.warning,
                        modifier = Modifier.size(20.dp),
                    )
                    Text(
                        text = "Your laptop will be unreachable from Leash after ${action.title.lowercase()}. Waking it remotely is not supported.",
                        style = MaterialTheme.typography.bodySmall,
                        color = ext.textPrimary,
                    )
                }
            }

            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Icon(
                    imageVector = Icons.Outlined.Fingerprint,
                    contentDescription = null,
                    tint = ext.textTertiary,
                    modifier = Modifier.size(16.dp),
                )
                Text(
                    text = "A fingerprint or screen-lock check is required before sending this command.",
                    style = MaterialTheme.typography.bodySmall,
                    color = ext.textTertiary,
                )
            }

            Spacer(modifier = Modifier.height(4.dp))

            if (action.requiresHold) {
                HoldToConfirmButton(
                    label = action.verb.lowercase(),
                    accentColor = accent,
                    containerColor = container,
                    onConfirmed = { onConfirm(action) },
                )
            } else {
                Button(
                    onClick = { onConfirm(action) },
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 52.dp),
                    shape = RoundedCornerShape(Spacing.buttonCorner),
                    colors = ButtonDefaults.buttonColors(containerColor = accent),
                ) {
                    Text(action.verb)
                }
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
