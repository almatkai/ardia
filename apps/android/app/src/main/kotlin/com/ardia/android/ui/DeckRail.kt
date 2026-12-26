package com.ardia.android.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import com.ardia.design.LocalReduceMotion
import com.ardia.mobile.Tab
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

object DeckRail {
    const val PITCH = 54f
    const val ICON = 42f
    const val GLYPH = 24f
    private const val REST_SCALE = 0.86f
    private const val REST_ALPHA = 0.7f

    fun shown(scroll: Float, count: Int, width: Float, pitch: Float): IntRange {
        val reach = (width / 2f / pitch).toInt() + 1
        val near = floor(scroll).toInt()
        return (near - reach).coerceIn(0, count) until (near + reach + 2).coerceIn(0, count)
    }

    fun focus(relative: Float): Float = 1f - abs(relative).coerceIn(0f, 1f)

    fun scale(relative: Float): Float = REST_SCALE + (1f - REST_SCALE) * focus(relative)

    fun alpha(relative: Float): Float = REST_ALPHA + (1f - REST_ALPHA) * focus(relative)
}

@Composable
internal fun DeckIcons(tabs: List<Tab>, g: DeckGeometry, hand: DeckHand, modifier: Modifier = Modifier, onOpen: (Int) -> Unit) {
    val density = LocalDensity.current
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val reduceMotion = LocalReduceMotion.current
    val pitch = with(density) { DeckRail.PITCH.dp.toPx() }
    val scroll = hand.scroll
    val shift = hand.shift
    val count = tabs.size
    val shown by remember(count, g, pitch) { derivedStateOf { DeckRail.shown(scroll.value, count, g.width, pitch) } }
    val tick = { haptics.performHapticFeedback(HapticFeedbackType.SegmentTick) }
    Box(
        modifier
            .offset { IntOffset(0, g.railTop.roundToInt()) }
            .fillMaxWidth()
            .height(DeckGeometry.RAIL.dp)
            .graphicsLayer {
                compositingStrategy = CompositingStrategy.Offscreen
                alpha = (1f - hand.sweep.value).coerceIn(0f, 1f)
            }
            .drawWithContent {
                drawContent()
                drawRect(Brush.horizontalGradient(0f to Color.Transparent, 0.1f to Color.Black, 0.9f to Color.Black, 1f to Color.Transparent), blendMode = BlendMode.DstIn)
            }
            .deckScroll(scroll, pitch, count, reduceMotion, tick),
    ) {
        shown.forEach { index ->
            val tab = tabs[index]
            key(tab.id) {
                val relative = { index - scroll.value + shift.of(index) }
                Box(
                    Modifier
                        .offset { IntOffset(((g.width - pitch) / 2f + relative() * pitch).roundToInt(), 0) }
                        .size(DeckRail.PITCH.dp, DeckGeometry.RAIL.dp)
                        .graphicsLayer {
                            val at = relative()
                            scaleX = DeckRail.scale(at)
                            scaleY = DeckRail.scale(at)
                            alpha = DeckRail.alpha(at)
                        }
                        .clickable(remember { MutableInteractionSource() }, null, role = Role.Tab) {
                            if (scroll.value.roundToInt() == index) {
                                onOpen(index)
                            } else {
                                tick()
                                scope.launch { scroll.animateTo(index.toFloat(), DeckPhysics.settleSpec(reduceMotion)) }
                            }
                        }
                        .semantics { contentDescription = tab.title.ifBlank { shownHost(tab.url).ifBlank { "Untitled Tab" } } },
                    contentAlignment = Alignment.Center,
                ) { TabMark(tab, DeckRail.ICON.dp, DeckRail.GLYPH.dp) }
            }
        }
    }
}
