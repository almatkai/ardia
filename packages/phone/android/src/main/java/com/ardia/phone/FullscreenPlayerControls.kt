package com.ardia.phone

import android.graphics.RectF
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.GenericShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.ripple
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import com.ardia.browser.PageMediaSessionHub
import com.ardia.browser.VideoClock
import com.ardia.design.ArdiaSymbols
import com.ardia.design.ArdiaType
import com.ardia.design.Motion
import com.ardia.design.Spacing
import com.ardia.design.bold
import com.ardia.design.monospacedDigits
import com.ardia.design.semibold
import kotlin.math.roundToInt

internal val playerRed = Color(0xFFFF0033)
private val shade = Color.Black.copy(alpha = 0.5f)
private val plate = Color.Black.copy(alpha = 0.34f)
private val pill = Color.Black.copy(alpha = 0.6f)
private val rail = Color.White.copy(alpha = 0.3f)
private val loaded = Color.White.copy(alpha = 0.45f)
private val burstFill = Color.White.copy(alpha = 0.17f)

@Composable
internal fun VideoPlayerControls(state: VideoPlayerState, actions: VideoPlayerActions) {
    Box(
        Modifier
            .fillMaxSize()
            .pointerInput(Unit) {
                detectTapGestures(
                    onPress = {
                        tryAwaitRelease()
                        actions.released()
                    },
                    onLongPress = { actions.held() },
                    onTap = { actions.tapped(it.x / size.width.coerceAtLeast(1)) },
                )
            },
    ) {
        Burst(state, -1, Modifier.align(Alignment.CenterStart))
        Burst(state, 1, Modifier.align(Alignment.CenterEnd))
        Faded((state.chrome || state.scrub != null) && !state.locked) { Chrome(state, actions) }
        if (state.waiting && state.scrub == null && !state.ended) CircularProgressIndicator(Modifier.align(Alignment.Center).size(56.dp), color = Color.White, trackColor = rail, strokeWidth = 4.dp)
        Faded(state.fast, Modifier.align(Alignment.TopCenter)) {
            Pill { Text("2x", style = ArdiaType.footnote.bold, color = Color.White); Chevrons(Modifier.padding(start = Spacing.hairline)) }
        }
        val note = state.note
        Faded(note != null, Modifier.align(Alignment.TopCenter)) { Pill { Text(note.orEmpty(), style = ArdiaType.footnote.semibold, color = Color.White) } }
        Faded(state.locked && state.unlockShown, Modifier.align(Alignment.BottomCenter).safeDrawingPadding().padding(Spacing.large)) {
            Row(
                Modifier.clip(CircleShape).background(pill).clickable(role = Role.Button, onClick = actions::unlock).padding(horizontal = Spacing.medium, vertical = Spacing.small),
                horizontalArrangement = Arrangement.spacedBy(Spacing.tight),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(ArdiaSymbols.lockOpenFill, null, Modifier.size(18.dp), tint = Color.White)
                Text("Tap to unlock", style = ArdiaType.subheadline.semibold, color = Color.White)
            }
        }
        PlayerSettings(state, actions)
    }
}

@Composable
private fun Faded(shown: Boolean, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    AnimatedVisibility(shown, modifier, enter = fadeIn(Motion.surfaceFade.spec()), exit = fadeOut(Motion.surfaceFade.spec())) { content() }
}

@Composable
private fun Chrome(state: VideoPlayerState, actions: VideoPlayerActions) {
    val others by animateFloatAsState(if (state.scrub == null) 1f else 0f, tween(120), label = "others")
    Box(Modifier.fillMaxSize().background(shade)) {
        if (!state.waiting) CenterRow(state, actions, Modifier.align(Alignment.Center).alpha(others))
        Box(Modifier.fillMaxSize().safeDrawingPadding().padding(horizontal = Spacing.small, vertical = Spacing.tight)) {
            TopRow(state, actions, Modifier.align(Alignment.TopCenter).alpha(others))
            Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth().busy(state, "bottom")) {
                BottomRow(state, actions, Modifier.alpha(others))
                PlayerBar(state, actions)
            }
        }
    }
}

@Composable
private fun TopRow(state: VideoPlayerState, actions: VideoPlayerActions, modifier: Modifier) {
    val captions = state.clock?.captions ?: VideoClock.CAPTIONS_NONE
    Row(modifier.fillMaxWidth().busy(state, "top"), verticalAlignment = Alignment.CenterVertically) {
        PlayerButton(ArdiaSymbols.chevronDown, "Exit full screen", onClick = actions::leave)
        Text(
            state.clock?.title.orEmpty(),
            Modifier.weight(1f).padding(horizontal = Spacing.tight),
            style = ArdiaType.callout.semibold,
            color = Color.White,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        if (captions != VideoClock.CAPTIONS_NONE) {
            val on = captions == VideoClock.CAPTIONS_ON
            PlayerButton(PlayerIcons.captions, "Captions", Modifier.alpha(if (on) 1f else 0.6f).semantics { stateDescription = if (on) "On" else "Off" }, onClick = actions::captions)
        }
        if (state.canFloat) PlayerButton(ArdiaSymbols.pipEnter, "Picture in Picture", onClick = actions::float)
        PlayerButton(PlayerIcons.gear, "Settings") { actions.sheet(PlayerSheet.Settings) }
    }
}

@Composable
private fun CenterRow(state: VideoPlayerState, actions: VideoPlayerActions, modifier: Modifier) {
    val seekable = state.clock?.duration != null
    val (icon, label) = when {
        state.ended -> PlayerIcons.replay to "Replay"
        state.playing -> PlayerIcons.pause to "Pause"
        else -> PlayerIcons.play to "Play"
    }
    Row(modifier.busy(state, "center"), horizontalArrangement = Arrangement.spacedBy(56.dp), verticalAlignment = Alignment.CenterVertically) {
        if (seekable) StepButton(PlayerIcons.back, "Back ${PageMediaSessionHub.skipSeconds} seconds") { actions.skip(-1) }
        PlayerButton(icon, label, Modifier.background(plate, CircleShape), 72.dp, 42.dp, actions::toggle)
        if (seekable) StepButton(PlayerIcons.forward, "Forward ${PageMediaSessionHub.skipSeconds} seconds") { actions.skip(1) }
    }
}

@Composable
private fun StepButton(icon: ImageVector, label: String, onClick: () -> Unit) {
    Box(contentAlignment = Alignment.Center) {
        PlayerButton(icon, label, Modifier.background(plate, CircleShape), 54.dp, 34.dp, onClick)
        Text(PageMediaSessionHub.skipSeconds.toString(), Modifier.padding(top = Spacing.hairline), style = ArdiaType.caption2.bold.copy(fontSize = ArdiaType.caption2.fontSize * 0.85f), color = Color.White)
    }
}

@Composable
private fun BottomRow(state: VideoPlayerState, actions: VideoPlayerActions, modifier: Modifier) {
    val clock = state.clock
    val duration = clock?.duration
    Row(modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.clip(CircleShape).background(plate).padding(horizontal = Spacing.small, vertical = Spacing.hairline), verticalAlignment = Alignment.CenterVertically) {
            if (duration == null) Box(Modifier.padding(end = Spacing.hairline).size(7.dp).background(playerRed, CircleShape))
            val text = buildAnnotatedString {
                if (duration == null) append("LIVE") else {
                    append(VideoGestureMath.time(clock.position))
                    withStyle(SpanStyle(color = Color.White.copy(alpha = 0.72f))) { append(" / ${VideoGestureMath.time(duration)}") }
                }
            }
            Text(text, style = ArdiaType.footnote.semibold.monospacedDigits, color = Color.White)
        }
        PlayerButton(PlayerIcons.leaveFull, "Exit full screen", onClick = actions::leave)
    }
}

@Composable
private fun PlayerBar(state: VideoPlayerState, actions: VideoPlayerActions) {
    val clock = state.clock ?: return
    val duration = clock.duration ?: return
    var width by remember { mutableFloatStateOf(1f) }
    val scrubbing = state.scrub != null
    val at = state.scrub ?: (clock.position / duration).toFloat().coerceIn(0f, 1f)
    val thick by animateDpAsState(if (scrubbing) 7.dp else 3.dp, tween(120), label = "bar")
    val thumb by animateDpAsState(if (scrubbing) 22.dp else 14.dp, tween(120), label = "thumb")
    val density = LocalDensity.current
    Box(
        Modifier
            .fillMaxWidth()
            .height(32.dp)
            .onSizeChanged { width = it.width.toFloat().coerceAtLeast(1f) }
            .pointerInput(duration) {
                detectHorizontalDragGestures(
                    onDragStart = { actions.scrub(it.x / width) },
                    onDragEnd = { state.scrub?.let(actions::seek) },
                    onDragCancel = { state.scrub?.let(actions::seek) },
                ) { change, _ -> actions.scrub(change.position.x / width) }
            }
            .pointerInput(duration) { detectTapGestures { actions.seek((it.x / width).coerceIn(0f, 1f)) } }
            .semantics {
                contentDescription = "Video position"
                stateDescription = "${VideoGestureMath.time(duration * at)} of ${VideoGestureMath.time(duration)}"
                progressBarRangeInfo = ProgressBarRangeInfo(at, 0f..1f)
                setProgress { target -> actions.seek(target.coerceIn(0f, 1f)); true }
            },
        contentAlignment = Alignment.CenterStart,
    ) {
        val round = RoundedCornerShape(4.dp)
        Box(Modifier.fillMaxWidth().height(thick).clip(round).background(rail))
        Box(Modifier.fillMaxWidth((clock.buffered / duration).toFloat().coerceIn(0f, 1f)).height(thick).clip(round).background(loaded))
        Box(Modifier.fillMaxWidth(at).height(thick).clip(round).background(playerRed))
        Box(Modifier.offset { IntOffset((width * at - thumb.toPx() / 2).roundToInt(), 0) }.size(thumb).background(playerRed, CircleShape))
        if (scrubbing) {
            var tip by remember { mutableFloatStateOf(0f) }
            Text(
                VideoGestureMath.time(duration * at),
                Modifier
                    .offset { IntOffset((width * at - tip / 2).coerceIn(0f, (width - tip).coerceAtLeast(0f)).roundToInt(), with(density) { -40.dp.roundToPx() }) }
                    .onSizeChanged { tip = it.width.toFloat() }
                    .clip(RoundedCornerShape(9.dp))
                    .background(Color.Black.copy(alpha = 0.72f))
                    .padding(horizontal = Spacing.small, vertical = Spacing.hairline),
                style = ArdiaType.subheadline.bold.monospacedDigits,
                color = Color.White,
            )
        }
    }
}

private fun burstShape(side: Int) = GenericShape { size, _ ->
    val start = if (side < 0) -size.width else 0f
    addOval(Rect(start, -size.height * 0.45f, start + size.width * 2, size.height * 1.45f))
}

@Composable
private fun Burst(state: VideoPlayerState, side: Int, modifier: Modifier) {
    AnimatedVisibility(state.burstSide == side, modifier.fillMaxHeight().fillMaxWidth(0.4f), enter = fadeIn(tween(60)), exit = fadeOut(tween(220))) {
        Column(
            Modifier.fillMaxSize().clip(remember(side) { burstShape(side) }).background(burstFill),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(Spacing.tight, Alignment.CenterVertically),
        ) {
            Chevrons(Modifier.scale(if (side < 0) -1.7f else 1.7f, 1.7f))
            Text("${state.burstSeconds} seconds", style = ArdiaType.footnote.semibold, color = Color.White)
        }
    }
}

@Composable
private fun Chevrons(modifier: Modifier = Modifier) {
    val run = rememberInfiniteTransition(label = "chevrons")
    val at by run.animateFloat(0f, 3f, infiniteRepeatable(tween(600, easing = LinearEasing), RepeatMode.Restart), label = "at")
    Row(modifier) {
        repeat(3) { index -> Icon(PlayerIcons.chevron, null, Modifier.size(7.dp, 12.dp).alpha(if (at.toInt() == index) 1f else 0.5f), tint = Color.White) }
    }
}

@Composable
private fun Pill(content: @Composable () -> Unit) {
    Row(Modifier.safeDrawingPadding().padding(top = Spacing.page).clip(CircleShape).background(pill).padding(horizontal = Spacing.page, vertical = Spacing.tight), verticalAlignment = Alignment.CenterVertically) { content() }
}

@Composable
internal fun PlayerButton(icon: ImageVector, label: String, modifier: Modifier = Modifier, size: Dp = 48.dp, glyph: Dp = 26.dp, onClick: () -> Unit) {
    Box(
        modifier
            .size(size)
            .clip(CircleShape)
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = ripple(bounded = true, color = Color.White), role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, label, Modifier.size(glyph), tint = Color.White)
    }
}

private fun Modifier.busy(state: VideoPlayerState, key: String): Modifier = onGloballyPositioned { coordinates: LayoutCoordinates ->
    val bounds = coordinates.boundsInRoot()
    state.busy[key] = RectF(bounds.left, bounds.top, bounds.right, bounds.bottom)
}
