package com.laptopcontrol.app

import com.laptopcontrol.app.ui.components.HoldTimerMath
import com.laptopcontrol.app.ui.components.summarizeMetricPoints
import com.laptopcontrol.app.ui.theme.LeashCanvas
import com.laptopcontrol.app.ui.theme.LeashCardOat
import com.laptopcontrol.app.ui.theme.LeashControlBorder
import com.laptopcontrol.app.ui.theme.LeashInk
import com.laptopcontrol.app.ui.theme.LeashMuted
import com.laptopcontrol.app.ui.theme.LeashStrongSurface
import com.laptopcontrol.app.ui.theme.PendingBadgeAmber
import com.laptopcontrol.app.ui.theme.StatusAmber
import com.laptopcontrol.app.ui.theme.StatusGreen
import com.laptopcontrol.app.ui.theme.StatusRed
import androidx.compose.ui.graphics.Color
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.pow

class ColorContrastTest {
    private fun channelLuminance(c: Float): Double =
        if (c <= 0.04045f) c / 12.92 else ((c + 0.055) / 1.055).pow(2.4)

    private fun relativeLuminance(color: Color): Double =
        0.2126 * channelLuminance(color.red) +
            0.7152 * channelLuminance(color.green) +
            0.0722 * channelLuminance(color.blue)

    private fun contrastRatio(fg: Color, bg: Color): Double {
        val l1 = relativeLuminance(fg)
        val l2 = relativeLuminance(bg)
        val hi = maxOf(l1, l2)
        val lo = minOf(l1, l2)
        return (hi + 0.05) / (lo + 0.05)
    }

    @Test
    fun controlBorderMeetsWcagNonTextContrastOnAllLightSurfaces() {
        assertTrue(contrastRatio(LeashControlBorder, LeashCanvas) >= 3.0)
        assertTrue(contrastRatio(LeashControlBorder, LeashCardOat) >= 3.0)
        assertTrue(contrastRatio(LeashControlBorder, LeashStrongSurface) >= 3.0)
        assertTrue(contrastRatio(LeashControlBorder, Color.White) >= 3.0)
    }

    @Test
    fun textAndStatusTokensMeetWcagAaContrast() {
        assertTrue(contrastRatio(LeashInk, LeashCanvas) >= 4.5)
        assertTrue(contrastRatio(LeashMuted, LeashCardOat) >= 4.5)
        assertTrue(contrastRatio(LeashMuted, LeashStrongSurface) >= 4.5)
        assertTrue(contrastRatio(StatusGreen, LeashStrongSurface) >= 4.5)
        assertTrue(contrastRatio(StatusAmber, LeashStrongSurface) >= 4.5)
        assertTrue(contrastRatio(StatusRed, LeashStrongSurface) >= 4.5)
        assertTrue(contrastRatio(Color.White, StatusRed) >= 4.5)
        assertTrue(contrastRatio(Color.White, StatusAmber) >= 4.5)
        assertTrue(contrastRatio(PendingBadgeAmber, LeashInk) >= 7.0)
    }

    @Test
    fun holdTimerMathUsesMonotonicElapsedAndCannotBeShortened() {
        // Even if caller requests 0ms, minimum safety hold remains 1400ms.
        assertFalse(HoldTimerMath.isComplete(1000L, 1500L, 0L))
        assertFalse(HoldTimerMath.isComplete(1000L, 2399L, 0L))
        assertTrue(HoldTimerMath.isComplete(1000L, 2400L, 0L))
        assertEquals(0.5f, HoldTimerMath.progress(1000L, 1700L, 1400L), 0.001f)
        assertEquals(0f, HoldTimerMath.progress(1000L, 900L, 1400L), 0.001f)
        assertEquals(1f, HoldTimerMath.progress(1000L, 5000L, 1400L), 0.001f)
    }

    @Test
    fun summarizeMetricPointsComputesExpectedStats() {
        assertNull(summarizeMetricPoints(emptyList()))
        assertNull(summarizeMetricPoints(listOf(Float.NaN)))
        val summary = summarizeMetricPoints(listOf(10f, 30f, 50f))
        assertNotNull(summary)
        assertEquals(10f, summary!!.min, 0.001f)
        assertEquals(50f, summary.max, 0.001f)
        assertEquals(30f, summary.avg, 0.001f)
        assertEquals(50f, summary.latest, 0.001f)
        assertEquals(3, summary.count)
    }
}
