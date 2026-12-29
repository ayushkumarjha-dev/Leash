package com.laptopcontrol.app.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.withStyle
import com.laptopcontrol.app.ui.theme.LeashCanvas
import com.laptopcontrol.app.ui.theme.LeashInk

/**
 * Editorial warm-ivory canvas (#faf9f5). Flat, no gradients or blur.
 */
@Composable
fun LeashBackground(
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    Box(
        modifier = modifier
            .fillMaxSize()
            .background(LeashCanvas),
        content = content,
    )
}

/**
 * Editorial page heading: bold sans phrase followed by serif sentence at the same size.
 */
@Composable
fun LeashEditorialHeading(
    leadBold: String,
    statementSerif: String,
    modifier: Modifier = Modifier,
) {
    val style = MaterialTheme.typography.headlineMedium
    Text(
        text = buildAnnotatedString {
            withStyle(SpanStyle(fontWeight = FontWeight.Bold, color = LeashInk)) {
                append(leadBold)
            }
            append(" ")
            withStyle(
                SpanStyle(
                    fontFamily = FontFamily.Serif,
                    fontWeight = FontWeight.Normal,
                    color = LeashInk,
                ),
            ) {
                append(statementSerif)
            }
        },
        style = style,
        modifier = modifier.semantics { heading() },
    )
}
