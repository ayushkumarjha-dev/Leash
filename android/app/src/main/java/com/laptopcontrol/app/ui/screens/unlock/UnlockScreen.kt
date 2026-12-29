package com.laptopcontrol.app.ui.screens.unlock

import androidx.compose.foundation.BorderStroke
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.outlined.ErrorOutline
import androidx.compose.material.icons.outlined.Fingerprint
import androidx.compose.material.icons.outlined.Lock
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.R
import com.laptopcontrol.app.ui.model.UnlockState
import com.laptopcontrol.app.ui.theme.LeashCanvas
import com.laptopcontrol.app.ui.theme.LeashCardOat
import com.laptopcontrol.app.ui.theme.LeashControlBorder
import com.laptopcontrol.app.ui.theme.LeashInk
import com.laptopcontrol.app.ui.theme.LeashMuted
import com.laptopcontrol.app.ui.theme.LeashStrongSurface
import com.laptopcontrol.app.ui.theme.Spacing
import com.laptopcontrol.app.ui.theme.StatusRed
import kotlinx.coroutines.delay

/**
 * Later-launch lock screen: shows ONLY the biometric / screen-lock prompt.
 * Never reveals laptop name, telemetry, or any protected data before verification.
 * Fails closed when no screen lock is enrolled (`UnlockState.NotEnrolled`).
 */
@Composable
fun UnlockScreen(
    onUnlocked: () -> Unit,
    onRequestSystemBiometric: ((onResult: (UnlockState) -> Unit) -> Unit)? = null,
    onOpenSecuritySettings: () -> Unit = {},
    initialState: UnlockState = UnlockState.Ready,
    modifier: Modifier = Modifier,
) {
    var state by remember { mutableStateOf(initialState) }
    var autoTriggered by remember { mutableStateOf(false) }
    var lockoutCountdown by remember { mutableIntStateOf(30) }

    fun triggerUnlock() {
        val trigger = onRequestSystemBiometric
        if (trigger == null) {
            state = UnlockState.NotEnrolled
            return
        }
        state = UnlockState.Authenticating
        trigger { result ->
            state = result
            if (result == UnlockState.LockedOut) {
                lockoutCountdown = 30
            } else if (result == UnlockState.Success) {
                onUnlocked()
            }
        }
    }

    LaunchedEffect(state) {
        if (state == UnlockState.LockedOut) {
            while (lockoutCountdown > 0) {
                delay(1_000L)
                lockoutCountdown--
            }
        }
    }

    LaunchedEffect(Unit) {
        if (!autoTriggered && onRequestSystemBiometric != null) {
            autoTriggered = true
            triggerUnlock()
        }
    }

    val isError = state == UnlockState.Failed ||
        state == UnlockState.LockedOut ||
        state == UnlockState.LockedOutPermanent ||
        state == UnlockState.NotEnrolled

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(LeashCanvas)
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 32.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Box(
            modifier = Modifier
                .size(56.dp)
                .clip(RoundedCornerShape(14.dp))
                .background(LeashInk)
                .clearAndSetSemantics {},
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
            text = stringResource(R.string.app_name),
            style = MaterialTheme.typography.headlineSmall.copy(fontWeight = FontWeight.Bold),
            color = LeashInk,
            modifier = Modifier.semantics { heading() },
        )

        Spacer(modifier = Modifier.height(32.dp))

        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(LeashCardOat)
                .border(1.dp, LeashControlBorder, RoundedCornerShape(16.dp))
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
                        imageVector = when {
                            state == UnlockState.NotEnrolled -> Icons.Outlined.Lock
                            isError -> Icons.Outlined.ErrorOutline
                            else -> Icons.Outlined.Fingerprint
                        },
                        contentDescription = null,
                        tint = if (isError) StatusRed else LeashInk,
                        modifier = Modifier.size(36.dp),
                    )
                }
            }

            Column(
                modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = when (state) {
                        UnlockState.Authenticating -> "Waiting for verification…"
                        UnlockState.Failed -> "Fingerprint not recognized"
                        UnlockState.LockedOut -> stringResource(R.string.lockout_temp_title)
                        UnlockState.LockedOutPermanent -> "Biometric unlock locked"
                        UnlockState.NotEnrolled -> stringResource(R.string.screen_lock_required_title)
                        UnlockState.Cancelled -> "Verification cancelled"
                        else -> stringResource(R.string.unlock_title)
                    },
                    style = MaterialTheme.typography.titleLarge,
                    color = LeashInk,
                    textAlign = TextAlign.Center,
                )

                Text(
                    text = when (state) {
                        UnlockState.LockedOut -> if (lockoutCountdown > 0) {
                            stringResource(R.string.lockout_temp_body, lockoutCountdown)
                        } else {
                            "You can try verifying again now."
                        }
                        UnlockState.LockedOutPermanent -> stringResource(R.string.lockout_permanent_body)
                        UnlockState.NotEnrolled -> stringResource(R.string.screen_lock_required_body)
                        UnlockState.Cancelled -> "Use your fingerprint or phone screen lock to continue."
                        UnlockState.Failed -> "Try again to unlock."
                        else -> "Use your fingerprint or phone screen lock."
                    },
                    style = MaterialTheme.typography.bodyMedium,
                    color = LeashMuted,
                    textAlign = TextAlign.Center,
                )
            }

            val canRetry = state != UnlockState.Authenticating &&
                !(state == UnlockState.LockedOut && lockoutCountdown > 0)

            if (state == UnlockState.NotEnrolled || state == UnlockState.LockedOutPermanent) {
                Button(
                    onClick = onOpenSecuritySettings,
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = 50.dp),
                    shape = RoundedCornerShape(10.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = LeashInk, contentColor = LeashCanvas),
                ) {
                    Text(stringResource(R.string.open_security_settings))
                }
                OutlinedButton(
                    onClick = { triggerUnlock() },
                    modifier = Modifier
                        .fillMaxWidth()
                        .heightIn(min = Spacing.minTouchTarget),
                    shape = RoundedCornerShape(10.dp),
                    border = BorderStroke(1.dp, LeashControlBorder),
                ) {
                    Text("Check again", color = LeashInk)
                }
            } else {
                Button(
                    onClick = { triggerUnlock() },
                    enabled = canRetry,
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
}
