package com.ardia.android.ui

import androidx.compose.animation.core.AnimationSpec
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Stable
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.ardia.mobile.Tab
import kotlin.math.exp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import androidx.compose.animation.core.VisibilityThreshold

data class DeckStage(
    val tab: Tab,
    val pose: DeckTransitionPose,
    val cardElevationDp: Float,
)

object DeckLiftPhysics {
    private const val OVER_PROGRESS = 0.3f
    private const val OVER_FOLLOW = 0.45f
    private const val SIDE_FOLLOW = 0.6f
    private const val PROJECTION = 0.16f
    private const val LANDS_AT = 0.42f
    private const val REARMS_AT = 0.3f
    private const val FALLS = 0.6f
    private const val FLICK_DP = 260f
    private const val LEAST_TRAVEL = 0.18f
    private const val MOST_TRAVEL = 0.35f
    const val PICTURE_WAIT_MS = 500L

    fun travel(pose: DeckTransitionPose): Float {
        val page = pose.pageFrame
        return (page.bottom - pose.cardFrame.bottom).coerceIn(page.height * LEAST_TRAVEL, page.height * MOST_TRAVEL)
    }

    fun progress(pull: Float, travel: Float): Float {
        if (travel <= 0f) return 0f
        val share = pull / travel
        return when {
            share <= 0f -> 0f
            share <= 1f -> share
            else -> 1f + OVER_PROGRESS * (1f - exp(-(share - 1f)))
        }
    }

    fun offset(pull: Float, side: Float, travel: Float): Offset =
        Offset(side * SIDE_FOLLOW * progress(pull, travel).coerceAtMost(1f), -(pull - travel).coerceAtLeast(0f) * OVER_FOLLOW)

    fun pullAt(progress: Float, travel: Float): Float = progress.coerceIn(0f, 1f) * travel

    fun flicked(velocityY: Float, density: Float): Boolean = -velocityY > FLICK_DP * density

    fun lands(progress: Float, speed: Float, flicked: Boolean = false): Boolean =
        flicked || (speed > -FALLS && progress + speed * PROJECTION > LANDS_AT)

    fun thuds(progress: Float, thudded: Boolean): Boolean = if (thudded) progress > REARMS_AT else progress > LANDS_AT
}

@Stable
class DeckLift(
    private val scope: CoroutineScope,
    private val transition: DeckTransitionController,
    private val picture: () -> Job?,
    private val enter: () -> Unit,
) {
    var stage: () -> DeckStage? = { null }
    var thud: () -> Unit = {}
    private var thudded = false
    private var travel = 0f
    private var pull = 0f
    private var side = 0f
    private var taken: Job? = null
    private var motion: Job? = null
    private var pulling = false

    fun begin(): Boolean {
        val held = transition.active?.takeIf { it.phase == DeckTransitionPhase.Pulling }
        if (held == null) {
            val next = stage() ?: return false
            taken = picture()
            transition.beginPull(next)
            scope.launch(start = CoroutineStart.UNDISPATCHED) { transition.syncPull() }
        }
        motion?.cancel()
        val pose = transition.active?.pose ?: return false
        travel = DeckLiftPhysics.travel(pose)
        pull = if (held == null) 0f else DeckLiftPhysics.pullAt(transition.currentProgress(), travel)
        side = 0f
        thudded = DeckLiftPhysics.thuds(transition.currentProgress(), held != null)
        pulling = true
        return true
    }

    fun drag(dx: Float, dy: Float) {
        if (!pulling) return
        side += dx
        pull -= dy
        transition.active?.let { travel = DeckLiftPhysics.travel(it.pose) }
        val to = DeckLiftPhysics.progress(pull, travel)
        val at = DeckLiftPhysics.offset(pull, side, travel)
        val near = DeckLiftPhysics.thuds(to, thudded)
        if (near && !thudded) thud()
        thudded = near
        scope.launch { transition.progress.snapTo(to) }
        scope.launch { transition.offset.snapTo(at) }
    }

    fun end(velocity: Offset, flicked: Boolean) {
        if (!pulling) return
        pulling = false
        val speed = -velocity.y / travel
        if (DeckLiftPhysics.lands(DeckLiftPhysics.progress(pull, travel), speed, flicked)) {
            if (!thudded) thud()
            land(speed, velocity)
        } else {
            fall(speed)
        }
    }

    fun cancel() {
        if (!pulling) return
        pulling = false
        fall(0f)
    }

    fun open(): Boolean {
        if (transition.active != null || !begin()) return false
        pulling = false
        land(0f, Offset.Zero)
        return true
    }

    private fun land(speed: Float, velocity: Offset) {
        val serial = transition.active?.serial ?: return
        motion?.cancel()
        motion = scope.launch {
            launch {
                withTimeoutOrNull(DeckLiftPhysics.PICTURE_WAIT_MS) { taken?.join() }
                if (transition.land(serial)) enter()
            }
            launch { transition.offset.animateTo(Offset.Zero, sideSpec, velocity * 0.5f) }
            launch { transition.reveal.animateTo(1f, revealSpec) }
            launch { transition.progress.animateTo(1f, landSpec, speed.coerceIn(-MOST_SPEED, MOST_SPEED)) }
        }
        scope.launch {
            motion?.join()
            withTimeoutOrNull(DeckLiftPhysics.PICTURE_WAIT_MS) { snapshotFlow { transition.lifting }.first { !it } }
            if (transition.active?.phase == DeckTransitionPhase.EnteringDeck) transition.finish(serial)
        }
    }

    private fun fall(speed: Float) {
        val serial = transition.active?.serial ?: return
        motion?.cancel()
        motion = scope.launch {
            launch { transition.offset.animateTo(Offset.Zero, sideSpec) }
            launch { transition.reveal.animateTo(0f, revealSpec) }
            transition.progress.animateTo(0f, fallSpec, speed.coerceIn(-MOST_SPEED, MOST_SPEED))
            transition.finish(serial)
        }
    }

    companion object {
        private const val MOST_SPEED = 9f
        private val landSpec: AnimationSpec<Float> = spring(dampingRatio = 0.86f, stiffness = 260f, visibilityThreshold = 0.001f)
        private val fallSpec: AnimationSpec<Float> = spring(dampingRatio = 1f, stiffness = 420f, visibilityThreshold = 0.001f)
        private val revealSpec: AnimationSpec<Float> = tween(240, easing = EmphasizedDecelerate)
        private val sideSpec: AnimationSpec<Offset> = spring(dampingRatio = 0.9f, stiffness = 260f, visibilityThreshold = Offset.VisibilityThreshold)
    }
}

val LocalDeckLift = staticCompositionLocalOf<DeckLift?> { null }

private class LiftedShape(private val top: Float, private val height: Float, private val corner: Float) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density): Outline =
        Outline.Rounded(RoundRect(Rect(0f, top, size.width, top + height), CornerRadius(corner)))
}

fun Modifier.lifted(transition: DeckTransitionController, on: () -> Boolean, ground: () -> Color?): Modifier = this
    .graphicsLayer {
        val active = transition.active?.takeIf { on() } ?: return@graphicsLayer
        val progress = transition.currentProgress()
        val frame = transition.currentFrame() ?: return@graphicsLayer
        if (size.width <= 0f) return@graphicsLayer
        val scale = (frame.width / size.width).coerceAtLeast(0.01f)
        val hidden = active.pose.hiddenTop(progress)
        transformOrigin = TransformOrigin(0f, 0f)
        scaleX = scale
        scaleY = scale
        translationX = frame.left
        translationY = frame.top - hidden * scale
        shape = LiftedShape(hidden, frame.height / scale, active.pose.cornerDp(progress).dp.toPx() / scale)
        shadowElevation = active.pose.shadowElevationDp(progress, active.cardElevationDp).dp.toPx()
        clip = true
    }
    .drawBehind {
        val tone = ground()?.takeIf { on() } ?: return@drawBehind
        val pose = transition.active?.pose ?: return@drawBehind
        drawRect(tone, size = Size(size.width, maxOf(size.height, pose.pageFrame.height) + pose.statusPx))
    }

fun Modifier.unscaled(transition: DeckTransitionController): Modifier = graphicsLayer {
    val frame = transition.currentFrame() ?: return@graphicsLayer
    val page = transition.active?.pose?.pageFrame ?: return@graphicsLayer
    if (frame.width <= 0f) return@graphicsLayer
    scaleX = page.width / frame.width
    scaleY = page.width / frame.width
}

fun Modifier.zoomed(transition: DeckTransitionController): Modifier = graphicsLayer {
    val pose = transition.active?.pose ?: return@graphicsLayer
    val frame = transition.currentFrame() ?: return@graphicsLayer
    val card = pose.cardFrame
    if (card.width <= 0f) return@graphicsLayer
    val scale = frame.width / card.width
    transformOrigin = TransformOrigin(0f, 0f)
    scaleX = scale
    scaleY = scale
    translationX = frame.left - card.left * scale
    translationY = frame.bottom - card.bottom * scale
}
