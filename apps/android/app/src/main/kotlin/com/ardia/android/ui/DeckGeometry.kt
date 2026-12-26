package com.ardia.android.ui

import androidx.compose.runtime.State
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min

data class DeckGeometry(
    val width: Float,
    val cardWidth: Float,
    val cardHeight: Float,
    val focusLeading: Float,
    val spacing: Float,
    val cardTop: Float,
    val railTop: Float,
) {
    fun backFrame(index: Int, count: Int, scroll: Float, lift: State<Float>?): DeckRect? {
        if (index !in 0 until count) return null
        val left = leading(index - scroll)
        if (!mounted(index - scroll)) return null
        return DeckRect(left, cardTop + (lift?.value ?: 0f), cardWidth, cardHeight)
    }

    fun leading(relative: Float): Float = focusLeading + spacing * relative

    fun mounted(relative: Float): Boolean = leading(relative).let { it < width && it + cardWidth > 0f }

    fun mountedIndices(scroll: Float, count: Int): IntRange {
        val reach = floor(width / spacing).toInt() + 2
        val near = floor(scroll).toInt()
        val range = (near - reach).coerceIn(0, count) until (near + reach + 1).coerceIn(0, count)
        val first = range.firstOrNull { mounted(it - scroll) } ?: return IntRange.EMPTY
        return first..range.last { mounted(it - scroll) }
    }

    companion object {
        const val CORNER = 30f
        const val HEADER = 44f
        const val HEADER_GAP = 8f
        const val RAIL = 60f
        const val TOP = 60f
        const val GAP = 18f
        const val CONTROLS = 56f
        const val CONTROLS_GAP = 12f
        private const val MOST = 0.65f
        private const val SHARE = 0.9f
        private const val BREATH = 12f

        fun on(width: Float, height: Float, status: Float, navigation: Float, playerRoom: Float, density: Float): DeckGeometry {
            val railTop = height - navigation - playerRoom - (CONTROLS + CONTROLS_GAP * 2 + RAIL) * density
            val top = status + (TOP + HEADER + HEADER_GAP) * density
            val band = max(railTop - BREATH * density - top, 120f)
            val shape = (height - status).coerceAtLeast(1f) / width.coerceAtLeast(1f)
            val cardWidth = min(width * MOST, band * SHARE / shape)
            val cardHeight = cardWidth * shape
            return DeckGeometry(
                width = width,
                cardWidth = cardWidth,
                cardHeight = cardHeight,
                focusLeading = (width - cardWidth) / 2f,
                spacing = cardWidth + GAP * density,
                cardTop = top + (band - cardHeight) / 2f,
                railTop = railTop,
            )
        }
    }
}
