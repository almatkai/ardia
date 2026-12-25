package com.ardia.android.glass

import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.border
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import com.ardia.android.theme.GlassInk
import com.ardia.design.Corners
import com.ardia.design.LocalArdiaDarkTheme

val LocalGlassTone = staticCompositionLocalOf<() -> Color> { { GlassInk.plain } }

fun ColorScheme.onGlass(dark: Boolean): ColorScheme = copy(
    onSurface = GlassInk.ink(dark),
    onBackground = GlassInk.ink(dark),
    onSurfaceVariant = GlassInk.quietInk(dark),
    outlineVariant = GlassInk.hairline(dark),
    error = GlassInk.danger(dark),
    surfaceBright = GlassInk.plate(dark),
    surfaceContainerLowest = GlassInk.plate(dark),
    surfaceContainerLow = GlassInk.plate(dark),
    surfaceContainer = GlassInk.plate(dark),
    surfaceContainerHigh = GlassInk.well(dark),
    surfaceContainerHighest = GlassInk.well(dark),
    secondaryContainer = primary.copy(alpha = if (dark) 0.3f else 0.18f),
    onSecondaryContainer = GlassInk.ink(dark),
)

@Composable
fun GlassTheme(content: @Composable () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val dark = LocalArdiaDarkTheme.current
    val glass = remember(scheme, dark) { scheme.onGlass(dark) }
    MaterialTheme(colorScheme = glass) {
        CompositionLocalProvider(LocalContentColor provides glass.onSurface, content = content)
    }
}

@Composable
fun Modifier.glassPanel(radius: Dp, blur: Dp = 14.dp, panel: Boolean = true, tint: Color? = null, touch: GlassTouch? = null): Modifier {
    val dark = LocalArdiaDarkTheme.current
    val tone = LocalGlassTone.current
    val shape = Corners.of(radius)
    return dropShadow(shape, Shadow(radius = if (panel) 24.dp else 16.dp, color = GlassInk.shadow, offset = DpOffset(0.dp, 6.dp)))
        .glass(LocalGlassBackdrop.current, { GlassLook(GlassInk.fill(tint ?: tone(), dark, panel), dark, blur) }, radius, touch)
        .clip(shape)
}

fun Modifier.glassFade(share: () -> Float): Modifier = graphicsLayer {
    alpha = share()
    compositingStrategy = CompositingStrategy.ModulateAlpha
}

@Composable
fun Modifier.glassPlate(shape: Shape, fill: Color = GlassInk.plate(LocalArdiaDarkTheme.current)): Modifier {
    val dark = LocalArdiaDarkTheme.current
    val rim = remember(dark) { GlassInk.rim(dark).let { Brush.verticalGradient(listOf(it, it.copy(alpha = it.alpha * 0.3f))) } }
    return clip(shape).drawBehind { drawRect(fill) }.border(0.75.dp, rim, shape)
}
