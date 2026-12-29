package com.laptopcontrol.app.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

@Immutable
data class LaptopExtendedColors(
    val raisedSurface: Color,
    val outlineSubtle: Color,
    val controlBorder: Color,
    val success: Color,
    val successContainer: Color,
    val warning: Color,
    val warningContainer: Color,
    val danger: Color,
    val dangerContainer: Color,
    val textPrimary: Color,
    val textSecondary: Color,
    val textTertiary: Color,
)

private val LeashExtendedColors = LaptopExtendedColors(
    raisedSurface = LeashStrongSurface,
    outlineSubtle = LeashHairline,
    controlBorder = LeashControlBorder,
    success = StatusGreen,
    successContainer = LeashStrongSurface,
    warning = StatusAmber,
    warningContainer = LeashStrongSurface,
    danger = StatusRed,
    dangerContainer = LeashStrongSurface,
    textPrimary = LeashInk,
    textSecondary = LeashMuted,
    textTertiary = LeashMuted,
)

val LocalExtendedColors = staticCompositionLocalOf { LeashExtendedColors }

private val LeashColorScheme = lightColorScheme(
    primary = LeashInk,
    onPrimary = LeashCanvas,
    primaryContainer = LeashStrongSurface,
    onPrimaryContainer = LeashInk,
    secondary = LeashCharcoal,
    onSecondary = LeashCanvas,
    secondaryContainer = LeashStrongSurface,
    onSecondaryContainer = LeashInk,
    background = LeashCanvas,
    onBackground = LeashInk,
    surface = LeashCardOat,
    onSurface = LeashInk,
    surfaceVariant = LeashStrongSurface,
    onSurfaceVariant = LeashMuted,
    surfaceContainerLowest = LeashCanvas,
    surfaceContainerLow = LeashCanvas,
    surfaceContainer = LeashCardOat,
    surfaceContainerHigh = LeashStrongSurface,
    surfaceContainerHighest = LeashStrongSurface,
    outline = LeashControlBorder,
    outlineVariant = LeashHairline,
    error = StatusRed,
    onError = LeashCanvas,
    errorContainer = LeashStrongSurface,
    onErrorContainer = LeashInk,
)

private val LaptopShapes = Shapes(
    small = RoundedCornerShape(10.dp),
    medium = RoundedCornerShape(16.dp),
    large = RoundedCornerShape(16.dp),
    extraLarge = RoundedCornerShape(20.dp),
)

@Composable
fun LaptopControlTheme(
    content: @Composable () -> Unit,
) {
    CompositionLocalProvider(LocalExtendedColors provides LeashExtendedColors) {
        MaterialTheme(
            colorScheme = LeashColorScheme,
            typography = LaptopControlTypography,
            shapes = LaptopShapes,
            content = content,
        )
    }
}

object LaptopTheme {
    val colors: LaptopExtendedColors
        @Composable
        get() = LocalExtendedColors.current
}
