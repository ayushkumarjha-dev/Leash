package com.laptopcontrol.app.ui.components

import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.ui.theme.LaptopTheme
import com.laptopcontrol.app.ui.theme.Motion
import com.laptopcontrol.app.ui.theme.rememberReducedMotion
import com.laptopcontrol.app.ui.theme.tabular

@Composable
fun CircularGauge(
    label: String,
    valuePercent: Float,
    subtitle: String,
    accentColor: Color,
    modifier: Modifier = Modifier,
    size: Dp = 136.dp,
    strokeWidth: Dp = 12.dp,
) {
    val reducedMotion = rememberReducedMotion()
    val clamped = valuePercent.coerceIn(0f, 100f)
    val animated by animateFloatAsState(
        targetValue = clamped,
        animationSpec = if (reducedMotion) snap() else tween(Motion.EMPHASIZED_MS, easing = FastOutSlowInEasing),
        label = "gauge_$label",
    )
    val trackColor = LaptopTheme.colors.outlineSubtle

    Column(
        modifier = modifier.semantics {
            contentDescription = "$label usage ${clamped.toInt()} percent, $subtitle"
        },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Box(
            modifier = Modifier.size(size),
            contentAlignment = Alignment.Center,
        ) {
            Canvas(modifier = Modifier.size(size)) {
                val strokePx = strokeWidth.toPx()
                val arcSize = Size(this.size.width - strokePx, this.size.height - strokePx)
                val topLeft = Offset(strokePx / 2f, strokePx / 2f)
                val startAngle = 135f
                val maxSweep = 270f

                drawArc(
                    color = trackColor,
                    startAngle = startAngle,
                    sweepAngle = maxSweep,
                    useCenter = false,
                    topLeft = topLeft,
                    size = arcSize,
                    style = Stroke(width = strokePx, cap = StrokeCap.Round),
                )
                drawArc(
                    color = accentColor,
                    startAngle = startAngle,
                    sweepAngle = maxSweep * (animated / 100f),
                    useCenter = false,
                    topLeft = topLeft,
                    size = arcSize,
                    style = Stroke(width = strokePx, cap = StrokeCap.Round),
                )
            }
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                Text(
                    text = "${animated.toInt()}%",
                    style = MaterialTheme.typography.headlineMedium.tabular().copy(
                        fontWeight = FontWeight.Bold,
                    ),
                    color = LaptopTheme.colors.textPrimary,
                )
                Text(
                    text = label,
                    style = MaterialTheme.typography.labelMedium,
                    color = LaptopTheme.colors.textSecondary,
                )
            }
        }
        Text(
            text = subtitle,
            style = MaterialTheme.typography.bodySmall.tabular(),
            color = LaptopTheme.colors.textSecondary,
        )
    }
}
