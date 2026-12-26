package com.ardia.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.VectorConverter
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.dismiss
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.glass.GlassBackdrop
import com.ardia.android.glass.GlassLook
import com.ardia.android.glass.glass
import com.ardia.android.theme.GlassInk
import com.ardia.android.theme.MaterialType
import com.ardia.design.Corners
import com.ardia.design.LocalReduceMotion
import com.ardia.design.Radius
import com.ardia.design.Spacing
import kotlin.math.max
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

object GlassPanelSize {
    val list = 272.dp
    val create = 252.dp
    val pad = 10.dp
    val calloutGap = 10.dp
    const val TALLEST = 0.72f
    const val STIFFNESS = 340f
    const val DAMPING = 0.84f
}

private fun widthOf(panel: GlassPanel): Dp? = when (panel) {
    GlassPanel.Profiles, GlassPanel.Spaces -> GlassPanelSize.list
    GlassPanel.Create -> GlassPanelSize.create
    else -> null
}

private fun titleOf(panel: GlassPanel): String = when (panel) {
    GlassPanel.Profiles -> "Profiles"
    GlassPanel.Spaces -> "Spaces"
    GlassPanel.Address -> "Page"
    GlassPanel.Tabs -> "Tabs"
    GlassPanel.Create -> GlassBarWords.CREATE
    is GlassPanel.EditSpace -> if (panel.space == null) "New Space" else "Edit Space"
    is GlassPanel.EditProfile -> if (panel.profile == null) "New Profile" else "Edit Profile"
    is GlassPanel.NewFolder -> "New Folder"
}

@Composable
fun GlassPanels(browser: Browser, state: GlassBarState, backdrop: GlassBackdrop) {
    val dark = glassDark()
    val panel = state.panel
    var shown by remember { mutableStateOf<GlassPanel?>(null) }
    var height by remember { mutableIntStateOf(0) }
    val still = LocalReduceMotion.current
    val frame = remember { Animatable(Rect.Zero, Rect.VectorConverter) }
    val open = remember { Animatable(0f) }
    val leaving = remember { Animatable(1f) }
    val density = LocalDensity.current
    val ime = WindowInsets.ime.getBottom(density)
    val top = WindowInsets.statusBars.getTop(density)
    LaunchedEffect(panel) {
        if (panel != null) {
            leaving.snapTo(1f)
            if (shown == null) {
                state.frames[panel.part]?.let { frame.snapTo(it) }
                open.snapTo(0f)
                height = 0
            }
            shown = panel
            open.animateTo(1f, tween(if (still) 0 else 200))
        } else {
            val from = shown ?: return@LaunchedEffect
            val rest = state.frames[from.part]
            launch { open.animateTo(0f, tween(if (still) 0 else 160)) }
            launch { leaving.animateTo(0f, tween(if (still) 100 else 150, delayMillis = if (still) 0 else 110)) }
            if (rest != null && !still) frame.animateTo(rest, tween(260, easing = EmphasizedDecelerate))
            leaving.snapTo(0f)
            shown = null
        }
    }
    BackHandler(enabled = panel != null) { state.close() }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val stage = constraints
        val current = shown
        if (current != null) {
            val left = state.frames[GlassPart.Spaces]?.left ?: 0f
            val right = state.frames[GlassPart.Plus]?.right ?: stage.maxWidth.toFloat()
            val bottomAtRest = state.frames[current.part]?.bottom ?: stage.maxHeight.toFloat()
            val lifted = stage.maxHeight - ime - with(density) { GlassPanelSize.pad.toPx() }
            val bottom = if (ime > 0) minOf(bottomAtRest, lifted) else bottomAtRest
            val wide = right - left
            val width = widthOf(current)?.let { minOf(with(density) { it.toPx() }, wide) } ?: wide
            val x = if (current.part == GlassPart.Plus) right - width else left
            val tallest = minOf(stage.maxHeight * GlassPanelSize.TALLEST, bottom - top - with(density) { Spacing.tight.toPx() })
            val target = Rect(x, bottom - height, x + width, bottom)
            LaunchedEffect(target, height > 0, panel) {
                if (panel == null || height == 0) return@LaunchedEffect
                if (still) frame.snapTo(target) else frame.animateTo(target, spring(GlassPanelSize.DAMPING, GlassPanelSize.STIFFNESS))
            }
            if (panel != null && !state.held) {
                Box(
                    Modifier
                        .fillMaxSize()
                        .pointerInput(state) { detectTapGestures { state.close() } }
                        .semantics {
                            contentDescription = "Close"
                            onClick { state.close(); true }
                        },
                )
            }
            val look = {
                val p = open.value
                val tone = state.toneNow()
                GlassLook(lerp(GlassInk.fill(tone, dark, panel = false), GlassInk.fill(tone, dark, panel = true), p), dark, blur = 4.dp + 10.dp * p)
            }
            Box(
                Modifier
                    .layout { measurable, constraints ->
                        val at = frame.value
                        val placed = measurable.measure(Constraints.fixed(max(1, at.width.roundToInt()), max(1, at.height.roundToInt())))
                        layout(constraints.maxWidth, constraints.maxHeight) { placed.place(at.left.roundToInt(), at.top.roundToInt()) }
                    }
                    .graphicsLayer { alpha = leaving.value }
                    .dropShadow(Corners.of(Radius.panel), Shadow(radius = 24.dp, color = GlassInk.shadow, offset = DpOffset(0.dp, 8.dp)))
                    .glass(backdrop, look, Radius.panel)
                    .clip(Corners.panel)
                    .pointerInput(Unit) { detectTapGestures { } },
            ) {
                Box(
                    Modifier
                        .wrapContentSize(if (current.part == GlassPart.Plus) Alignment.BottomEnd else Alignment.BottomStart, unbounded = true)
                        .width(with(density) { width.toDp() })
                        .heightIn(max = with(density) { tallest.toDp() })
                        .onSizeChanged { height = it.height }
                        .graphicsLayer { alpha = ((open.value - 0.3f) / 0.7f).coerceIn(0f, 1f) }
                        .padding(GlassPanelSize.pad)
                        .semantics {
                            paneTitle = titleOf(current)
                            dismiss { state.close(); true }
                        },
                ) { PanelContent(browser, state, current, dark) }
            }
        }
        CalloutPill(state, dark, backdrop)
    }
}

@Composable
private fun PanelContent(browser: Browser, state: GlassBarState, panel: GlassPanel, dark: Boolean) {
    when (panel) {
        GlassPanel.Profiles -> ProfilesPanel(browser, state, dark)
        GlassPanel.Spaces -> SpacesPanel(browser, state, dark)
        GlassPanel.Address -> AddressPanel(browser, state, dark)
        GlassPanel.Tabs -> TabsPanel(browser, state, dark)
        GlassPanel.Create -> CreatePanel(browser, state, dark)
        is GlassPanel.EditSpace -> SpaceEditor(browser, state, panel, dark)
        is GlassPanel.EditProfile -> ProfileEditor(browser, state, panel, dark)
        is GlassPanel.NewFolder -> FolderEditor(browser, state, panel, dark)
    }
}

@Composable
private fun CalloutPill(state: GlassBarState, dark: Boolean, backdrop: GlassBackdrop) {
    val callout = state.callout
    var last by remember { mutableStateOf(callout) }
    if (callout != null) last = callout
    val told = last ?: return
    val anchor = state.frames[GlassPart.Spaces] ?: return
    val density = LocalDensity.current
    val gap = with(density) { GlassPanelSize.calloutGap.toPx() }
    val tall = with(density) { Bar.height.toPx() }
    AnimatedVisibility(
        visible = callout != null,
        modifier = Modifier.layout { measurable, constraints ->
            val placed = measurable.measure(constraints.copy(minWidth = 0, minHeight = 0))
            layout(constraints.maxWidth, constraints.maxHeight) { placed.place(anchor.left.roundToInt(), (anchor.top - gap - tall).roundToInt()) }
        },
        enter = fadeIn(tween(90)),
        exit = fadeOut(tween(180)),
    ) {
        Row(
            Modifier
                .height(Bar.height)
                .glass(backdrop, { GlassLook(GlassInk.fill(state.toneNow(), dark, panel = true), dark, blur = 6.dp) }, Radius.panel)
                .padding(start = 10.dp, end = 20.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(11.dp),
        ) {
            val space = told.space
            if (space != null) SpaceMark(space, dark) else ProfileBadge(told.profile)
            Column {
                Text(space?.name ?: told.profile.name, style = MaterialType.titleMedium, color = GlassInk.ink(dark), maxLines = 1)
                val under = when {
                    told.profile.id == Incognito.ID -> null
                    space != null -> told.profile.name
                    else -> GlassBarWords.spaceCount(told.profile.spaces.size)
                }
                if (under != null) Text(under, style = MaterialType.bodySmall, color = GlassInk.quietInk(dark), maxLines = 1)
            }
        }
    }
}

