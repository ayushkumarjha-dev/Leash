package com.laptopcontrol.app.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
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
    val glassFill: Color,
    val glassBorder: Color,
    val glowViolet: Color,
    val glowCyan: Color,
    val outlineSubtle: Color,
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

private val DarkExtendedColors = LaptopExtendedColors(
    raisedSurface = DarkRaisedSurface,
    glassFill = GlassFill,
    glassBorder = DarkOutline,
    glowViolet = LeashViolet,
    glowCyan = LeashCyan,
    outlineSubtle = DarkOutlineSubtle,
    success = DarkSuccess,
    successContainer = DarkSuccessContainer,
    warning = DarkWarning,
    warningContainer = DarkWarningContainer,
    danger = DarkDanger,
    dangerContainer = DarkDangerContainer,
    textPrimary = DarkTextPrimary,
    textSecondary = DarkTextSecondary,
    textTertiary = DarkTextTertiary,
)

private val LightExtendedColors = LaptopExtendedColors(
    raisedSurface = LightRaisedSurface,
    glassFill = Color(0xCCFFFFFF),
    glassBorder = LightOutline,
    glowViolet = LightPrimary,
    glowCyan = Color(0xFF0EA5C6),
    outlineSubtle = LightOutlineSubtle,
    success = LightSuccess,
    successContainer = LightSuccessContainer,
    warning = LightWarning,
    warningContainer = LightWarningContainer,
    danger = LightDanger,
    dangerContainer = LightDangerContainer,
    textPrimary = LightTextPrimary,
    textSecondary = LightTextSecondary,
    textTertiary = LightTextTertiary,
)

val LocalExtendedColors = staticCompositionLocalOf { DarkExtendedColors }

private val DarkColorScheme = darkColorScheme(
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
    outline = LeashStrongHairline,
    outlineVariant = LeashHairline,
    error = StatusRed,
    onError = LeashCanvas,
    errorContainer = LeashStrongSurface,
    onErrorContainer = LeashInk,
)

private val LightColorScheme = lightColorScheme(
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
    outline = LeashStrongHairline,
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

enum class ThemeMode { Dark, Light, System }

@Composable
fun LaptopControlTheme(
    themeMode: ThemeMode = ThemeMode.Dark,
    content: @Composable () -> Unit,
) {
    val useDark = when (themeMode) {
        ThemeMode.Dark -> true
        ThemeMode.Light -> false
        ThemeMode.System -> isSystemInDarkTheme()
    }
    val colorScheme = if (useDark) DarkColorScheme else LightColorScheme
    val extendedColors = if (useDark) DarkExtendedColors else LightExtendedColors

    CompositionLocalProvider(LocalExtendedColors provides extendedColors) {
        MaterialTheme(
            colorScheme = colorScheme,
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
