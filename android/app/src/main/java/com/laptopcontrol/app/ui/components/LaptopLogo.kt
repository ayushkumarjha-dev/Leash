package com.laptopcontrol.app.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.ui.theme.LaptopTheme

@Composable
fun LaptopLogo(
    size: Dp = 56.dp,
    modifier: Modifier = Modifier,
) {
    val primary = MaterialTheme.colorScheme.primary
    val success = LaptopTheme.colors.success
    val container = LaptopTheme.colors.raisedSurface

    Box(
        modifier = modifier
            .size(size)
            .clip(RoundedCornerShape(size * 0.28f))
            .background(container)
            .semantics { contentDescription = "LaptopControl logo" },
        contentAlignment = Alignment.Center,
    ) {
        Canvas(modifier = Modifier.size(size * 0.62f)) {
            val w = this.size.width
            val h = this.size.height
            val stroke = w * 0.08f
            // Laptop screen
            drawRoundRect(
                color = primary,
                topLeft = Offset(w * 0.1f, h * 0.16f),
                size = Size(w * 0.8f, h * 0.52f),
                cornerRadius = CornerRadius(w * 0.08f, w * 0.08f),
                style = Stroke(width = stroke),
            )
            // Status dot inside screen
            drawCircle(
                color = success,
                radius = w * 0.075f,
                center = Offset(w * 0.34f, h * 0.42f),
            )
            // Signal bar
            drawLine(
                color = primary,
                start = Offset(w * 0.52f, h * 0.42f),
                end = Offset(w * 0.72f, h * 0.42f),
                strokeWidth = stroke * 0.9f,
                cap = StrokeCap.Round,
            )
            // Base
            drawLine(
                color = primary,
                start = Offset(w * 0.04f, h * 0.82f),
                end = Offset(w * 0.96f, h * 0.82f),
                strokeWidth = stroke,
                cap = StrokeCap.Round,
            )
        }
    }
}
