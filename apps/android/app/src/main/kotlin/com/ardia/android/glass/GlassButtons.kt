package com.ardia.android.glass

import androidx.compose.material3.SliderState
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.Canvas
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.foundation.LocalIndication
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import com.ardia.android.theme.GlassInk
import com.ardia.android.theme.MaterialType
import com.ardia.design.Corners
import com.ardia.design.LocalArdiaDarkTheme
import com.ardia.design.LocalReduceMotion

enum class GlassFill { Strong, Danger, Soft, Plain }

object GlassControlSize {
    val button = 46.dp
    val track = 50.dp
    val trackHeight = 30.dp
    val thumb = 28.dp
    val inset = 3.dp
}

@Composable
fun Modifier.glassPress(source: InteractionSource, squeeze: Float = 0.96f): Modifier {
    val pressed by source.collectIsPressedAsState()
    val still = LocalReduceMotion.current
    val scale by animateFloatAsState(if (pressed && !still) squeeze else 1f, spring(dampingRatio = 0.55f, stiffness = 700f), label = "press")
    return graphicsLayer {
        scaleX = scale
        scaleY = scale
    }
}

@Composable
fun GlassButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    fill: GlassFill = GlassFill.Soft,
    shape: Shape = Corners.pill,
    contentPadding: PaddingValues = PaddingValues(horizontal = 18.dp, vertical = 8.dp),
    content: @Composable RowScope.() -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val dark = LocalArdiaDarkTheme.current
    val source = remember { MutableInteractionSource() }
    val surface = when (fill) {
        GlassFill.Strong -> Modifier.glassPlate(shape, scheme.primary)
        GlassFill.Danger -> Modifier.glassPlate(shape, scheme.error)
        GlassFill.Soft -> Modifier.glassPlate(shape, GlassInk.well(dark))
        GlassFill.Plain -> Modifier.clip(shape)
    }
    val ink = when (fill) {
        GlassFill.Strong -> scheme.onPrimary
        GlassFill.Danger -> scheme.onError
        GlassFill.Soft -> scheme.onSurface
        GlassFill.Plain -> scheme.primary
    }
    CompositionLocalProvider(LocalContentColor provides ink, LocalTextStyle provides MaterialType.labelLarge.copy(textAlign = TextAlign.Center)) {
        Row(
            modifier
                .glassPress(source)
                .alpha(if (enabled) 1f else 0.4f)
                .then(surface)
                .clickable(source, LocalIndication.current, enabled = enabled, role = Role.Button, onClick = onClick)
                .defaultMinSize(minHeight = GlassControlSize.button)
                .padding(contentPadding),
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
            verticalAlignment = Alignment.CenterVertically,
            content = content,
        )
    }
}

@Composable
fun GlassTextButton(onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, danger: Boolean = false, content: @Composable RowScope.() -> Unit) {
    val fill = when (LocalGlassSlot.current) {
        GlassSlot.Confirm -> if (danger) GlassFill.Danger else GlassFill.Strong
        GlassSlot.Dismiss -> GlassFill.Soft
        GlassSlot.None -> GlassFill.Plain
    }
    val inset = if (fill == GlassFill.Plain) 12.dp else 18.dp
    GlassButton(onClick, modifier, enabled, fill, contentPadding = PaddingValues(horizontal = inset, vertical = 8.dp)) {
        if (danger && fill == GlassFill.Plain) {
            CompositionLocalProvider(LocalContentColor provides MaterialTheme.colorScheme.error) { content() }
        } else {
            content()
        }
    }
}

@Composable
fun GlassSwitch(checked: Boolean, onCheckedChange: ((Boolean) -> Unit)?, modifier: Modifier = Modifier, enabled: Boolean = true) {
    val scheme = MaterialTheme.colorScheme
    val dark = LocalArdiaDarkTheme.current
    val still = LocalReduceMotion.current
    val travel = GlassControlSize.track - GlassControlSize.thumb - GlassControlSize.inset * 2
    val at by animateDpAsState(if (checked) travel else 0.dp, if (still) spring(stiffness = 4000f) else spring(dampingRatio = 0.72f, stiffness = 520f), label = "thumb")
    val track by animateColorAsState(if (checked) scheme.primary else GlassInk.well(dark), label = "track")
    Box(
        modifier
            .then(if (onCheckedChange != null) Modifier.toggleable(checked, enabled = enabled, role = Role.Switch, onValueChange = onCheckedChange) else Modifier)
            .alpha(if (enabled) 1f else 0.4f)
            .size(GlassControlSize.track, GlassControlSize.trackHeight)
            .glassPlate(Corners.pill, track),
        contentAlignment = Alignment.CenterStart,
    ) {
        Box(
            Modifier
                .offset(x = GlassControlSize.inset + at)
                .size(GlassControlSize.thumb, GlassControlSize.trackHeight - GlassControlSize.inset * 2)
                .dropShadow(Corners.pill, Shadow(radius = 5.dp, color = GlassInk.shadow, offset = DpOffset(0.dp, 1.dp)))
                .clip(Corners.pill)
                .background(GlassInk.onBadge),
        )
    }
}

@Composable
fun GlassRadio(selected: Boolean, modifier: Modifier = Modifier, enabled: Boolean = true) {
    val scheme = MaterialTheme.colorScheme
    val dot by animateFloatAsState(if (selected) 1f else 0f, spring(dampingRatio = 0.65f, stiffness = 600f), label = "dot")
    val fill by animateColorAsState(if (selected) scheme.primary else GlassInk.well(LocalArdiaDarkTheme.current), label = "radio")
    Box(modifier.alpha(if (enabled) 1f else 0.4f).size(24.dp).glassPlate(Corners.pill, fill), contentAlignment = Alignment.Center) {
        Box(
            Modifier
                .size(10.dp)
                .graphicsLayer {
                    scaleX = dot
                    scaleY = dot
                }
                .clip(Corners.pill)
                .background(scheme.onPrimary),
        )
    }
}

@Composable
fun GlassChip(selected: Boolean, onClick: () -> Unit, label: @Composable () -> Unit, modifier: Modifier = Modifier) {
    val scheme = MaterialTheme.colorScheme
    val source = remember { MutableInteractionSource() }
    val fill by animateColorAsState(if (selected) scheme.primary else GlassInk.well(LocalArdiaDarkTheme.current), label = "chip")
    CompositionLocalProvider(LocalContentColor provides if (selected) scheme.onPrimary else scheme.onSurface, LocalTextStyle provides MaterialType.labelLarge) {
        Box(
            modifier
                .glassPress(source)
                .glassPlate(Corners.pill, fill)
                .selectable(selected, source, LocalIndication.current, role = Role.RadioButton, onClick = onClick)
                .defaultMinSize(minHeight = 38.dp)
                .padding(horizontal = 16.dp, vertical = 6.dp),
            contentAlignment = Alignment.Center,
        ) { label() }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun GlassSlider(
    value: Float,
    onValueChange: (Float) -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    valueRange: ClosedFloatingPointRange<Float> = 0f..1f,
    steps: Int = 0,
    onValueChangeFinished: (() -> Unit)? = null,
    bare: Boolean = false,
) {
    val scheme = MaterialTheme.colorScheme
    val well = GlassInk.well(LocalArdiaDarkTheme.current)
    val state = remember(steps, valueRange) { SliderState(value = value, steps = steps, trackRange = valueRange) }
    state.value = value
    Slider(
        state = state,
        onValueChange = onValueChange,
        modifier = modifier,
        enabled = enabled,
        onValueChangeFinished = onValueChangeFinished,
        thumb = {
            Box(
                Modifier
                    .size(34.dp, 24.dp)
                    .dropShadow(Corners.pill, Shadow(radius = 6.dp, color = GlassInk.shadow, offset = DpOffset(0.dp, 2.dp)))
                    .clip(Corners.pill)
                    .background(GlassInk.onBadge),
            )
        },
        track = { if (!bare) GlassTrack((value - valueRange.start) / (valueRange.endInclusive - valueRange.start), scheme.primary, well) },
    )
}

@Composable
private fun GlassTrack(share: Float, full: Color, rest: Color, height: Dp = 6.dp) {
    Canvas(Modifier.fillMaxWidth().height(height)) {
        val radius = CornerRadius(size.height / 2f)
        drawRoundRect(rest, cornerRadius = radius)
        drawRoundRect(full, size = size.copy(width = size.width * share.coerceIn(0f, 1f)), cornerRadius = radius)
    }
}
