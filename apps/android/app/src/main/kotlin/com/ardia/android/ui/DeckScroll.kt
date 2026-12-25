package com.ardia.android.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.semantics.selected
import kotlin.math.roundToInt
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch

internal class DeckShift(private val from: Int, val pulls: Boolean, private val amount: Animatable<Float, *>) {
    val now: Float get() = amount.value

    fun of(index: Int): Float = if (index >= from) amount.value else 0f

    suspend fun settle(reduceMotion: Boolean) {
        if (reduceMotion) amount.snapTo(0f) else amount.animateTo(0f, DeckPhysics.settleSpec(false))
    }

    companion object {
        fun between(before: List<String>, now: List<String>, scroll: Float): DeckShift {
            val closed = if (now.size == before.size - 1) before.indices.firstOrNull { now.getOrNull(it) != before[it] } else null
            val single = closed != null && now.subList(closed, now.size) == before.subList(closed + 1, before.size)
            if (closed == null || !single) return DeckShift(Int.MAX_VALUE, false, Animatable(0f))
            return DeckShift(closed, closed < scroll.roundToInt() || closed == now.size, Animatable(1f))
        }
    }
}

@Composable
internal fun rememberDeckShift(ids: List<String>, scroll: Animatable<Float, *>, selected: Int, reduceMotion: Boolean): DeckShift {
    val seen = remember { arrayOf(ids) }
    val grew = remember(ids) { seen[0].isEmpty() && ids.isNotEmpty() }
    val shift = remember(ids) { DeckShift.between(seen[0], ids, scroll.value).also { seen[0] = ids } }
    LaunchedEffect(shift) {
        val last = (ids.size - 1).coerceAtLeast(0).toFloat()
        if (grew) scroll.snapTo(selected.coerceIn(0, last.toInt()).toFloat())
        launch { shift.settle(reduceMotion) }
        val target = if (shift.pulls) (scroll.value.roundToInt() - 1f).coerceIn(0f, last) else scroll.value.coerceIn(0f, last)
        if (target != scroll.value) scroll.animateTo(target, DeckPhysics.settleSpec(reduceMotion))
    }
    return shift
}

internal fun Modifier.deckScroll(scroll: Animatable<Float, *>, pitch: Float, count: Int, reduceMotion: Boolean, onTick: (() -> Unit)? = null): Modifier = pointerInput(count, pitch, reduceMotion) {
    coroutineScope {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false)
            var dx = 0f
            val drag = awaitHorizontalTouchSlopOrCancellation(down.id) { change, over ->
                change.consume()
                dx = over
            } ?: return@awaitEachGesture
            val from = scroll.value
            var nearest = from.roundToInt()
            val tracker = VelocityTracker()
            val targets = Channel<Float>(Channel.CONFLATED)
            val follower = launch { for (target in targets) scroll.snapTo(target) }
            val follow = {
                val target = DeckPhysics.scrollDuringDrag(from, dx, pitch, count)
                if (target.roundToInt() != nearest) {
                    nearest = target.roundToInt()
                    onTick?.invoke()
                }
                targets.trySend(target)
            }
            tracker.addPosition(down.uptimeMillis, Offset.Zero)
            tracker.addPosition(drag.uptimeMillis, Offset(dx, 0f))
            follow()
            val finished = horizontalDrag(drag.id) { change ->
                dx += change.positionChange().x
                change.consume()
                tracker.addPosition(change.uptimeMillis, Offset(dx, 0f))
                follow()
            }
            targets.close()
            val velocity = if (finished) tracker.calculateVelocity().x else 0f
            launch {
                follower.join()
                val target = DeckPhysics.settleTarget(scroll.value, velocity, pitch, count).toFloat()
                val initial = if (reduceMotion) 0f else DeckPhysics.settleVelocity(velocity, pitch, target - scroll.value)
                scroll.animateTo(target, DeckPhysics.settleSpec(reduceMotion), initial)
            }
        }
    }
}
