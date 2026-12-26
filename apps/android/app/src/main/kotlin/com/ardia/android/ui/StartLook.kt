package com.ardia.android.ui

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.unit.dp
import com.ardia.design.BrandPalette
import com.ardia.design.IncognitoPalette
import com.ardia.design.LookRgb
import com.ardia.design.ProfileLook
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

object StartLayout {
    val logoSide = 128.dp
    val dragReach = 180.dp
    const val LOGO_CORNER = 0.225f
    const val DRAG_FOLLOW = 0.72f
    const val DRAG_TILT = 10f
    const val DRAG_LIFT = 1.05f
    const val LOGO_PRESSED_ALPHA = 0.85f
    const val GLYPH_PRESSED_ALPHA = 0.35f
    const val CONTENT_SCALE = 0.96f
    const val REDUCED_MS = 200
    val logoFill = BrandPalette.iconCream
}

private data class StartTone(val hueShift: Double, val saturation: Double, val lightness: Double)

private val lightTones = listOf(StartTone(-0.05, 0.3, 0.7), StartTone(0.0, 0.28, 0.6), StartTone(0.05, 0.32, 0.5))

private val darkTones = listOf(StartTone(-0.06, 0.34, 0.15), StartTone(0.0, 0.3, 0.1), StartTone(0.05, 0.42, 0.19))

private const val NEUTRAL_SATURATION = 0.05
private const val NEUTRAL_THEME = 0.12
private const val PLATE_SATURATION_GAIN = 1.65
private const val PLATE_LIGHT_LIGHTNESS = 0.77
private const val PLATE_DARK_WHITE = 0.12f
private const val PLATE_UNDER_SHARE = 0.7f

private val incognitoStops = IncognitoPalette.startStops

private fun hslOf(color: Color) = LookRgb(color.red.toDouble(), color.green.toDouble(), color.blue.toDouble()).hsl

private fun toned(hue: Double, tone: StartTone, neutral: Boolean): Color {
    val turned = ((hue + tone.hueShift) % 1.0 + 1.0) % 1.0
    return LookRgb.fromHsl(turned, if (neutral) NEUTRAL_SATURATION else tone.saturation, tone.lightness).color
}

fun startGradient(look: ProfileLook, dark: Boolean, incognito: Boolean): List<Color> {
    if (incognito) return incognitoStops
    val tones = if (dark) darkTones else lightTones
    if (look.showsTheme(dark, themed = true)) {
        val theme = look.backdropColors(dark, themed = true)
        val picks = listOf(theme.first(), look.swatchColor, theme.last()).map(::hslOf)
        return picks.mapIndexed { at, hsl -> toned(hsl.hue, tones[at].copy(hueShift = 0.0), hsl.saturation < NEUTRAL_THEME) }
    }
    val hue = hslOf(look.swatchColor).hue
    return tones.map { toned(hue, it, look.isNeutral) }
}

fun startGradientBrush(stops: List<Color>, size: Size): Brush {
    val width = size.width
    val height = size.height
    if (width <= 0f || height <= 0f) return Brush.verticalGradient(stops)
    val angle = Math.PI - atan2(width.toDouble(), height.toDouble())
    val direction = Offset(sin(angle).toFloat(), -cos(angle).toFloat())
    val half = (abs(width * direction.x) + abs(height * direction.y)) / 2f
    val center = Offset(width / 2f, height / 2f)
    return Brush.linearGradient(stops, start = center - direction * half, end = center + direction * half)
}

fun startPlate(stops: List<Color>, dark: Boolean, incognito: Boolean): Color {
    val under = lerp(stops[1], stops.last(), PLATE_UNDER_SHARE)
    if (dark || incognito) return Color.White.copy(alpha = PLATE_DARK_WHITE).compositeOver(under)
    val hsl = hslOf(under)
    return LookRgb.fromHsl(hsl.hue, min(1.0, hsl.saturation * PLATE_SATURATION_GAIN), max(hsl.lightness, PLATE_LIGHT_LIGHTNESS)).color
}

fun startInk(dark: Boolean, incognito: Boolean): Color = if (dark || incognito) Color.White else Color.Black
