package com.laptopcontrol.app.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.laptopcontrol.app.ui.theme.LaptopTheme
import com.laptopcontrol.app.ui.theme.Spacing
import com.laptopcontrol.app.ui.theme.tabular

@Composable
fun MetricLineChartCard(
    title: String,
    currentValue: String,
    unitLabel: String,
    points: List<Float>,
    minBound: Float,
    maxBound: Float,
    accentColor: Color,
    modifier: Modifier = Modifier,
) {
    val ext = LaptopTheme.colors
    val gridColor = ext.outlineSubtle

    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(Spacing.cardCorner))
            .background(MaterialTheme.colorScheme.surface)
            .padding(Spacing.cardPadding)
            .semantics {
                contentDescription = "$title history chart. Current value $currentValue"
            },
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.Bottom,
        ) {
            Column {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleSmall,
                    color = ext.textSecondary,
                )
                Text(
                    text = unitLabel,
                    style = MaterialTheme.typography.bodySmall,
                    color = ext.textTertiary,
                )
            }
            Text(
                text = currentValue,
                style = MaterialTheme.typography.titleLarge.tabular(),
                color = ext.textPrimary,
            )
        }

        if (points.size < 2) {
            Text(
                text = "Collecting data points…",
                style = MaterialTheme.typography.bodySmall,
                color = ext.textTertiary,
                modifier = Modifier.padding(vertical = 24.dp),
            )
        } else {
            Canvas(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(92.dp),
            ) {
                val w = size.width
                val h = size.height
                val span = (maxBound - minBound).coerceAtLeast(1f)

                // Horizontal subtle grid lines
                repeat(3) { idx ->
                    val y = h * (idx / 2f)
                    drawLine(
                        color = gridColor,
                        start = Offset(0f, y),
                        end = Offset(w, y),
                        strokeWidth = 1.dp.toPx(),
                    )
                }

                val stepX = w / (points.size - 1)
                val linePath = Path()
                val fillPath = Path()

                points.forEachIndexed { index, value ->
                    val x = index * stepX
                    val normalized = ((value - minBound) / span).coerceIn(0f, 1f)
                    val y = h - (normalized * (h - 6.dp.toPx())) - 3.dp.toPx()
                    if (index == 0) {
                        linePath.moveTo(x, y)
                        fillPath.moveTo(x, h)
                        fillPath.lineTo(x, y)
                    } else {
                        linePath.lineTo(x, y)
                        fillPath.lineTo(x, y)
                    }
                }
                fillPath.lineTo(w, h)
                fillPath.close()

                drawPath(
                    path = fillPath,
                    brush = Brush.verticalGradient(
                        colors = listOf(
                            accentColor.copy(alpha = 0.28f),
                            accentColor.copy(alpha = 0.0f),
                        ),
                    ),
                )
                drawPath(
                    path = linePath,
                    color = accentColor,
                    style = Stroke(
                        width = 2.5.dp.toPx(),
                        cap = StrokeCap.Round,
                        join = StrokeJoin.Round,
                    ),
                )
                val lastNorm = ((points.last() - minBound) / span).coerceIn(0f, 1f)
                val lastY = h - (lastNorm * (h - 6.dp.toPx())) - 3.dp.toPx()
                drawCircle(
                    color = accentColor,
                    radius = 4.dp.toPx(),
                    center = Offset(w, lastY),
                )
            }
        }
    }
}
