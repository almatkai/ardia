package com.ardia.phone

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.ardia.browser.VideoClock
import com.ardia.design.ArdiaSymbols
import com.ardia.design.ArdiaType
import com.ardia.design.Spacing
import com.ardia.design.semibold
import kotlin.math.abs

private val sheetFill = Color(0xFF212121)
private val quiet = Color(0xFFAAAAAA)

internal object PlayerIcons {
    val play = icon("play", "M8 5.1v13.8a.9.9 0 0 0 1.4.75l10.7-6.9a.9.9 0 0 0 0-1.5L9.4 4.35A.9.9 0 0 0 8 5.1z")
    val pause = icon("pause", "M6.5 4.5h3.2c.5 0 .8.3.8.8v13.4c0 .5-.3.8-.8.8H6.5c-.5 0-.8-.3-.8-.8V5.3c0-.5.3-.8.8-.8zM14.3 4.5h3.2c.5 0 .8.3.8.8v13.4c0 .5-.3.8-.8.8h-3.2c-.5 0-.8-.3-.8-.8V5.3c0-.5.3-.8.8-.8z")
    val replay = icon("replay", "M12 5V1.6L6.8 6.4 12 11.2V7.4a5.8 5.8 0 1 1-5.8 5.8H3.8A8.2 8.2 0 1 0 12 5z")
    val back = replay
    val forward = icon("forward", "M12 5V1.6l5.2 4.8L12 11.2V7.4a5.8 5.8 0 1 0 5.8 5.8h2.4A8.2 8.2 0 1 1 12 5z")
    val leaveFull = icon("leaveFull", "M8 4h2v6H4V8h4zM14 4h2v4h4v2h-6zM4 14h6v6H8v-4H4zM14 14h6v2h-4v4h-2z")
    val captions = icon(
        "captions",
        "M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zm0 2v12h14V6zm2 4.2c0-.7.5-1.2 1.2-1.2h1.6c.7 0 1.2.5 1.2 1.2v.6H9.6v-.4H8.4v3.2h1.2v-.4H11v.6c0 .7-.5 1.2-1.2 1.2H8.2c-.7 0-1.2-.5-1.2-1.2zm6 0c0-.7.5-1.2 1.2-1.2h1.6c.7 0 1.2.5 1.2 1.2v.6h-1.4v-.4h-1.2v3.2h1.2v-.4H17v.6c0 .7-.5 1.2-1.2 1.2h-1.6c-.7 0-1.2-.5-1.2-1.2z",
    )
    val gear = icon(
        "gear",
        "M10.3 2h3.4l.5 2.7c.6.2 1.2.6 1.7 1l2.6-.9 1.7 3-2.1 1.7a7.6 7.6 0 0 1 0 2l2.1 1.8-1.7 2.9-2.6-.9c-.5.5-1.1.8-1.7 1l-.5 2.7h-3.4l-.5-2.7c-.6-.2-1.2-.5-1.7-1l-2.6.9-1.7-2.9 2.1-1.8a7.6 7.6 0 0 1 0-2L3.8 7.8l1.7-3 2.6.9c.5-.4 1.1-.8 1.7-1zM12 7.8a2.7 2.7 0 1 0 0 5.4 2.7 2.7 0 0 0 0-5.4z",
    )
    val speed = icon("speed", "M12 4a9 9 0 0 1 7.8 13.5l-1.7-1A7 7 0 1 0 5.9 16.5l-1.7 1A9 9 0 0 1 12 4zm4.6 4.6-3.1 5.6a1.7 1.7 0 1 1-2.3-2.3z")
    val chevron = icon("chevron", "M0 0v24l14-12z", 14f)

    private fun icon(name: String, path: String, width: Float = 24f): ImageVector = ImageVector.Builder(name, width.dp, 24.dp, width, 24f)
        .addPath(addPathNodes(path), pathFillType = PathFillType.EvenOdd, fill = SolidColor(Color.White))
        .build()
}

@Composable
internal fun BoxScope.PlayerSettings(state: VideoPlayerState, actions: VideoPlayerActions) {
    AnimatedVisibility(state.sheet != null, enter = fadeIn(tween(150)), exit = fadeOut(tween(150))) {
        Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = 0.45f)).pointerInput(Unit) { detectTapGestures { actions.sheet(null) } })
    }
    var last by remember { mutableStateOf(PlayerSheet.Settings) }
    state.sheet?.let { last = it }
    AnimatedVisibility(
        state.sheet != null,
        Modifier.align(Alignment.BottomCenter),
        enter = slideInVertically(tween(180)) { it / 3 } + fadeIn(tween(150)),
        exit = slideOutVertically(tween(150)) { it / 3 } + fadeOut(tween(120)),
    ) {
        Column(
            Modifier
                .safeDrawingPadding()
                .padding(Spacing.tight)
                .widthIn(max = 420.dp)
                .fillMaxWidth()
                .clip(RoundedCornerShape(18.dp))
                .background(sheetFill)
                .pointerInput(Unit) { detectTapGestures { } }
                .verticalScroll(rememberScrollState())
                .padding(vertical = Spacing.tight),
        ) {
            if (last == PlayerSheet.Speed) SpeedRows(state, actions) else SettingRows(state, actions)
        }
    }
}

@Composable
private fun SettingRows(state: VideoPlayerState, actions: VideoPlayerActions) {
    val clock = state.clock
    val then: (() -> Unit) -> () -> Unit = { act -> { actions.sheet(null); act() } }
    SheetRow(PlayerIcons.speed, "Playback speed", PlayerMath.speedLabel(clock?.rate ?: 1.0)) { actions.sheet(PlayerSheet.Speed) }
    if (clock != null && clock.captions != VideoClock.CAPTIONS_NONE) {
        SheetRow(PlayerIcons.captions, "Captions", if (clock.captions == VideoClock.CAPTIONS_ON) "On" else "Off", onClick = then(actions::captions))
    }
    SheetRow(ArdiaSymbols.arrowUpLeftAndArrowDownRight, "Zoom to fill", if (state.filled) "On" else "Off", onClick = then(actions::zoom))
    SheetRow(ArdiaSymbols.rotateRight, "Rotate screen", onClick = then(actions::rotate))
    SheetRow(ArdiaSymbols.lockFill, "Lock screen", onClick = actions::lock)
}

@Composable
private fun SpeedRows(state: VideoPlayerState, actions: VideoPlayerActions) {
    val rate = state.clock?.rate ?: 1.0
    SheetRow(ArdiaSymbols.chevronLeft, "Playback speed", heading = true) { actions.sheet(PlayerSheet.Settings) }
    PlayerMath.SPEEDS.forEach { speed ->
        val chosen = abs(speed - rate) < 0.01
        SheetRow(if (chosen) ArdiaSymbols.checkmark else null, PlayerMath.speedLabel(speed), chosen = chosen) { actions.speed(speed) }
    }
}

@Composable
private fun SheetRow(icon: ImageVector?, label: String, value: String = "", heading: Boolean = false, chosen: Boolean = false, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp).semantics { selected = chosen }.clickable(role = Role.Button, onClick = onClick).padding(horizontal = Spacing.medium),
        horizontalArrangement = Arrangement.spacedBy(Spacing.medium),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) Icon(icon, null, Modifier.size(22.dp), tint = Color.White) else Spacer(Modifier.size(22.dp))
        Text(label, Modifier.weight(1f), style = if (heading) ArdiaType.subheadline.semibold else ArdiaType.subheadline, color = Color.White)
        if (value.isNotEmpty()) Text(value, style = ArdiaType.subheadline, color = quiet)
    }
}
