package com.ardia.android.ui

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.ardia.android.theme.GlassInk
import com.ardia.mobile.Tab
import com.ardia.mobile.TabOrigin

val Tab.isQuick: Boolean get() = origin == TabOrigin.QUICK

object QuickTab {
    const val NAME = "Quick Search"
    const val PLACEHOLDER = "Quick search, kept for a day"
    const val TAB = "Quick tab"
    const val DOUBLE_TAP_MS = 500L
    val cardOutset = 4.dp
    val tapSlack = 12.dp

    fun isSecondTap(at: Offset, plus: Rect?, openedMs: Long, nowMs: Long, windowMs: Long, slack: Float): Boolean =
        plus != null && nowMs - openedMs in 0..windowMs && plus.inflate(slack).contains(at)
}

@Composable
fun Modifier.quickEdge(quick: Boolean, corner: Dp, outset: Dp = 0.dp, shown: () -> Float = { 1f }): Modifier {
    if (!quick) return this
    val ink = GlassInk.ink(glassDark())
    return drawWithContent {
        drawContent()
        val line = 1.5.dp.toPx()
        val grow = outset.toPx() - line / 2f
        drawRoundRect(
            color = ink,
            topLeft = Offset(-grow, -grow),
            size = Size(size.width + grow * 2f, size.height + grow * 2f),
            cornerRadius = CornerRadius(corner.toPx() + grow),
            style = Stroke(line, pathEffect = PathEffect.dashPathEffect(floatArrayOf(6.dp.toPx(), 5.dp.toPx()))),
            alpha = 0.6f * shown().coerceIn(0f, 1f),
        )
    }
}
