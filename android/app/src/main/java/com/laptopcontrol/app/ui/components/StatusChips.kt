package com.laptopcontrol.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CloudDone
import androidx.compose.material.icons.outlined.CloudOff
import androidx.compose.material.icons.outlined.Public
import androidx.compose.material.icons.outlined.Wifi
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.ui.model.ConnectionType
import com.laptopcontrol.app.ui.theme.LaptopTheme
import com.laptopcontrol.app.ui.theme.LeashControlBorder
import com.laptopcontrol.app.ui.theme.Spacing

@Composable
fun StatusBadge(
    label: String,
    icon: ImageVector,
    tint: Color,
    containerColor: Color,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier
            .clip(RoundedCornerShape(Spacing.chipCorner))
            .background(containerColor)
            .border(1.dp, LeashControlBorder, RoundedCornerShape(Spacing.chipCorner))
            .padding(horizontal = 10.dp, vertical = 6.dp)
            .clearAndSetSemantics { contentDescription = "Status: $label" },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            tint = tint,
            modifier = Modifier.size(14.dp),
        )
        Spacer(modifier = Modifier.width(6.dp))
        Text(
            text = label,
            style = MaterialTheme.typography.labelMedium,
            color = tint,
        )
    }
}

@Composable
fun OnlineStatusChip(
    isOnline: Boolean,
    isConnecting: Boolean = false,
    modifier: Modifier = Modifier,
) {
    val ext = LaptopTheme.colors
    when {
        isOnline -> StatusBadge(
            label = "Live",
            icon = Icons.Outlined.CloudDone,
            tint = ext.success,
            containerColor = ext.successContainer,
            modifier = modifier,
        )
        isConnecting -> StatusBadge(
            label = "Connecting",
            icon = Icons.Outlined.Public,
            tint = ext.warning,
            containerColor = ext.warningContainer,
            modifier = modifier,
        )
        else -> StatusBadge(
            label = "Laptop offline",
            icon = Icons.Outlined.CloudOff,
            tint = ext.danger,
            containerColor = ext.dangerContainer,
            modifier = modifier,
        )
    }
}

@Composable
fun ConnectionTypeChip(
    connectionType: ConnectionType,
    modifier: Modifier = Modifier,
) {
    val isLocal = connectionType == ConnectionType.Local
    StatusBadge(
        label = if (isLocal) "Local" else "Cloud",
        icon = if (isLocal) Icons.Outlined.Wifi else Icons.Outlined.Public,
        tint = MaterialTheme.colorScheme.primary,
        containerColor = MaterialTheme.colorScheme.primaryContainer,
        modifier = modifier,
    )
}
