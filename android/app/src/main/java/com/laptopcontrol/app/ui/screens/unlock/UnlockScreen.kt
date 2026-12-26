package com.laptopcontrol.app.ui.screens.unlock

import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.CheckCircle
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.Fingerprint
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material.icons.outlined.Pin
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.ui.components.LaptopLogo
import com.laptopcontrol.app.ui.model.UnlockState
import com.laptopcontrol.app.ui.theme.LaptopTheme
import com.laptopcontrol.app.ui.theme.Spacing

@Composable
fun UnlockScreen(
    laptopName: String,
    actionLabel: String = "Unlock LaptopControl",
    onUnlocked: () -> Unit,
    onRequestSystemBiometric: ((onResult: (UnlockState) -> Unit) -> Unit)? = null,
    onBackToWelcome: (() -> Unit)? = null,
    initialState: UnlockState = UnlockState.Ready,
    modifier: Modifier = Modifier,
) {
    var state by remember { mutableStateOf(initialState) }
    val ext = LaptopTheme.colors

    val iconTint = when (state) {
        UnlockState.Failed, UnlockState.LockedOut -> ext.danger
        UnlockState.Cancelled -> ext.warning
        UnlockState.Success -> ext.success
        else -> MaterialTheme.colorScheme.primary
    }
    val iconContainer = when (state) {
        UnlockState.Failed, UnlockState.LockedOut -> ext.dangerContainer
        UnlockState.Cancelled -> ext.warningContainer
        UnlockState.Success -> ext.successContainer
        else -> MaterialTheme.colorScheme.primaryContainer
    }
    val statusIcon = when (state) {
        UnlockState.Failed, UnlockState.LockedOut -> Icons.Outlined.ErrorOutline
        UnlockState.Cancelled -> Icons.Outlined.Lock
        UnlockState.Success -> Icons.Outlined.CheckCircle
        else -> Icons.Outlined.Fingerprint
    }
    val statusTitle = when (state) {
        UnlockState.Ready -> "Verify with fingerprint"
        UnlockState.Authenticating -> "Waiting for fingerprint…"
        UnlockState.Failed -> "Fingerprint not recognized"
        UnlockState.LockedOut -> "Too many attempts"
        UnlockState.Cancelled -> "Verification cancelled"
        UnlockState.Success -> "Verified"
    }
    val statusMessage = when (state) {
        UnlockState.Ready -> "Confirm your identity to access $laptopName. Your Keystore signing key stays on this device."
        UnlockState.Authenticating -> "Touch the fingerprint sensor to continue."
        UnlockState.Failed -> "Try again or use your device screen lock PIN."
        UnlockState.LockedOut -> "Biometrics are temporarily locked. Use your phone's screen PIN or wait 30 seconds."
        UnlockState.Cancelled -> "No command was sent to $laptopName."
        UnlockState.Success -> "Signing key unlocked for 30 seconds."
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(Color.Transparent)
            .padding(horizontal = Spacing.screenPadding, vertical = 32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            LaptopLogo(size = 64.dp)
            Text(
                text = "LaptopControl",
                style = MaterialTheme.typography.headlineSmall,
                color = ext.textPrimary,
            )
            Text(
                text = actionLabel,
                style = MaterialTheme.typography.bodyMedium,
                color = ext.textSecondary,
            )
        }

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(Spacing.cardCorner))
                .background(ext.glassFill)
                .border(1.dp, ext.outlineSubtle, RoundedCornerShape(Spacing.cardCorner))
                .padding(24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(80.dp)
                    .clip(CircleShape)
                    .background(iconContainer),
                contentAlignment = Alignment.Center,
            ) {
                if (state == UnlockState.Authenticating) {
                    CircularProgressIndicator(
                        color = iconTint,
                        strokeWidth = 3.dp,
                        modifier = Modifier.size(40.dp),
                    )
                } else {
                    Icon(
                        imageVector = statusIcon,
                        contentDescription = statusTitle,
                        tint = iconTint,
                        modifier = Modifier.size(40.dp),
                    )
                }
            }

            Text(
                text = statusTitle,
                style = MaterialTheme.typography.titleLarge,
                color = ext.textPrimary,
                textAlign = TextAlign.Center,
            )
            Text(
                text = statusMessage,
                style = MaterialTheme.typography.bodyMedium,
                color = ext.textSecondary,
                textAlign = TextAlign.Center,
            )

            Spacer(modifier = Modifier.height(4.dp))

            Button(
                onClick = {
                    val trigger = onRequestSystemBiometric
                    if (trigger != null) {
                        state = UnlockState.Authenticating
                        trigger { result ->
                            state = result
                            if (result == UnlockState.Success) {
                                onUnlocked()
                            }
                        }
                    } else {
                        state = UnlockState.Success
                        onUnlocked()
                    }
                },
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp),
                shape = RoundedCornerShape(Spacing.buttonCorner),
            ) {
                Icon(Icons.Outlined.Fingerprint, contentDescription = null, modifier = Modifier.size(20.dp))
                Spacer(modifier = Modifier.width(8.dp))
                Text(if (state == UnlockState.Failed) "Try fingerprint again" else "Use fingerprint")
            }

            OutlinedButton(
                onClick = {
                    val trigger = onRequestSystemBiometric
                    if (trigger != null) {
                        state = UnlockState.Authenticating
                        trigger { result ->
                            state = result
                            if (result == UnlockState.Success) {
                                onUnlocked()
                            }
                        }
                    } else {
                        onUnlocked()
                    }
                },
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp),
                shape = RoundedCornerShape(Spacing.buttonCorner),
            ) {
                Icon(Icons.Outlined.Pin, contentDescription = null, modifier = Modifier.size(20.dp))
                Spacer(modifier = Modifier.width(8.dp))
                Text("Use device screen PIN")
            }

            // Mock state triggers for Phase 1 preview review
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                TextButton(
                    onClick = { state = UnlockState.Failed },
                    modifier = Modifier.weight(1f).heightIn(min = Spacing.minTouchTarget),
                ) { Text("Fail", style = MaterialTheme.typography.labelMedium) }
                TextButton(
                    onClick = { state = UnlockState.LockedOut },
                    modifier = Modifier.weight(1f).heightIn(min = Spacing.minTouchTarget),
                ) { Text("Lockout", style = MaterialTheme.typography.labelMedium) }
                TextButton(
                    onClick = { state = UnlockState.Cancelled },
                    modifier = Modifier.weight(1f).heightIn(min = Spacing.minTouchTarget),
                ) { Text("Cancel", style = MaterialTheme.typography.labelMedium) }
            }
        }

        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            Text(
                text = "Fingerprint data never leaves your phone",
                style = MaterialTheme.typography.bodySmall,
                color = ext.textTertiary,
            )
            if (onBackToWelcome != null) {
                TextButton(
                    onClick = onBackToWelcome,
                    modifier = Modifier.heightIn(min = Spacing.minTouchTarget),
                ) {
                    Text("Preview pairing flow")
                }
            }
        }
    }
}
