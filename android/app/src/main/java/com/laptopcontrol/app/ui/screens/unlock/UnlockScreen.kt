package com.laptopcontrol.app.ui.screens.unlock

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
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
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.Fingerprint
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.ui.model.UnlockState
import com.laptopcontrol.app.ui.theme.LeashCanvas
import com.laptopcontrol.app.ui.theme.LeashCardOat
import com.laptopcontrol.app.ui.theme.LeashHairline
import com.laptopcontrol.app.ui.theme.LeashInk
import com.laptopcontrol.app.ui.theme.LeashMuted
import com.laptopcontrol.app.ui.theme.LeashStrongSurface
import com.laptopcontrol.app.ui.theme.StatusRed

/**
 * Later-launch lock screen: shows ONLY the fingerprint prompt.
 * Never reveals laptop name, telemetry, or any protected data before verification.
 */
@Composable
fun UnlockScreen(
    onUnlocked: () -> Unit,
    onRequestSystemBiometric: ((onResult: (UnlockState) -> Unit) -> Unit)? = null,
    initialState: UnlockState = UnlockState.Ready,
    modifier: Modifier = Modifier,
) {
    var state by remember { mutableStateOf(initialState) }
    var autoTriggered by remember { mutableStateOf(false) }

    fun triggerUnlock() {
        val trigger = onRequestSystemBiometric
        if (trigger == null) {
            state = UnlockState.Success
            onUnlocked()
            return
        }
        state = UnlockState.Authenticating
        trigger { result ->
            state = result
            if (result == UnlockState.Success) {
                onUnlocked()
            }
        }
    }

    LaunchedEffect(Unit) {
        if (!autoTriggered && onRequestSystemBiometric != null) {
            autoTriggered = true
            triggerUnlock()
        }
    }

    val isError = state == UnlockState.Failed || state == UnlockState.LockedOut

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(LeashCanvas)
            .padding(horizontal = 24.dp, vertical = 32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Box(
            modifier = Modifier
                .size(56.dp)
                .clip(RoundedCornerShape(14.dp))
                .background(LeashInk),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = "L",
                style = MaterialTheme.typography.headlineMedium.copy(fontWeight = FontWeight.Bold),
                color = LeashCanvas,
            )
        }
        Spacer(modifier = Modifier.height(12.dp))
        Text(
            text = "Leash",
            style = MaterialTheme.typography.headlineSmall.copy(fontWeight = FontWeight.Bold),
            color = LeashInk,
        )

        Spacer(modifier = Modifier.height(32.dp))

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(LeashCardOat)
                .border(1.dp, LeashHairline, RoundedCornerShape(16.dp))
                .padding(24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(72.dp)
                    .clip(CircleShape)
                    .background(LeashStrongSurface),
                contentAlignment = Alignment.Center,
            ) {
                if (state == UnlockState.Authenticating) {
                    CircularProgressIndicator(
                        color = LeashInk,
                        strokeWidth = 3.dp,
                        modifier = Modifier.size(34.dp),
                    )
                } else {
                    Icon(
                        imageVector = if (isError) Icons.Outlined.ErrorOutline else Icons.Outlined.Fingerprint,
                        contentDescription = "Unlock with fingerprint",
                        tint = if (isError) StatusRed else LeashInk,
                        modifier = Modifier.size(36.dp),
                    )
                }
            }

            Text(
                text = when (state) {
                    UnlockState.Authenticating -> "Waiting for fingerprint…"
                    UnlockState.Failed -> "Fingerprint not recognized"
                    UnlockState.LockedOut -> "Too many attempts"
                    UnlockState.Cancelled -> "Verification cancelled"
                    else -> "Unlock Leash"
                },
                style = MaterialTheme.typography.titleLarge,
                color = LeashInk,
                textAlign = TextAlign.Center,
            )

            Text(
                text = when (state) {
                    UnlockState.LockedOut -> "Wait 30 seconds or use your phone screen lock."
                    UnlockState.Cancelled -> "Use your fingerprint or phone screen lock to continue."
                    UnlockState.Failed -> "Try again to unlock."
                    else -> "Use your fingerprint or phone screen lock."
                },
                style = MaterialTheme.typography.bodyMedium,
                color = LeashMuted,
                textAlign = TextAlign.Center,
            )

            Button(
                onClick = { triggerUnlock() },
                enabled = state != UnlockState.Authenticating,
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 50.dp),
                shape = RoundedCornerShape(10.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = LeashInk,
                    contentColor = LeashCanvas,
                    disabledContainerColor = LeashInk.copy(alpha = 0.45f),
                    disabledContentColor = LeashCanvas,
                ),
            ) {
                Icon(Icons.Outlined.Fingerprint, contentDescription = null, modifier = Modifier.size(20.dp))
                Spacer(modifier = Modifier.width(8.dp))
                Text(if (isError || state == UnlockState.Cancelled) "Try again" else "Unlock")
            }
        }
    }
}
