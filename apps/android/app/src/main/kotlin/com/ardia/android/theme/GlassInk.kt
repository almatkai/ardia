package com.ardia.android.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import com.ardia.design.ProfileLook

object GlassInk {
    const val FROSTED_ALPHA = 0.94f
    const val DARK_HIGHLIGHT = 0.8f
    const val LIGHT_HIGHLIGHT = 1f
    private const val REST_DARK = 0.7f
    private const val REST_LIGHT = 0.6f
    private const val PANEL_DARK = 0.82f
    private const val PANEL_LIGHT = 0.82f
    private const val COLOR_DARK = 0.28f
    private const val COLOR_LIGHT = 0.14f
    private val night = Color(0xFF17161A)
    private val day = Color(0xFFFDFCFE)
    val incognito = Color(0xFF5B5B63)
    val onBadge = Color(0xFFFFFFFF)
    val swatches: List<String> = ProfileLook.Preset.entries.map { it.key }

    fun toneOf(color: String?): Color = ProfileLook.forApp(null, syncEnabled = true, profileColor = color).swatchColor

    fun fill(tone: Color, dark: Boolean, panel: Boolean): Color {
        val base = lerp(if (dark) night else day, tone, if (dark) COLOR_DARK else COLOR_LIGHT)
        return base.copy(alpha = if (panel) (if (dark) PANEL_DARK else PANEL_LIGHT) else if (dark) REST_DARK else REST_LIGHT)
    }

    fun ink(dark: Boolean): Color = if (dark) Color(0xFFF6F4F8) else Color(0xFF1C1B1F)

    fun quietInk(dark: Boolean): Color = if (dark) Color(0xFFCBC7D1) else Color(0xFF55525B)

    fun well(dark: Boolean): Color = if (dark) Color(0x24FFFFFF) else Color(0x14000000)

    fun plate(dark: Boolean): Color = if (dark) Color(0x1AFFFFFF) else Color(0x9EFFFFFF)

    fun veil(dark: Boolean): Color = if (dark) Color(0xA8101014) else Color(0xA8F6F5F9)

    fun badge(dark: Boolean): Color = if (dark) Color(0xE62B2A30) else Color(0xEBFFFFFF)

    fun disc(dark: Boolean): Color = if (dark) Color(0x33FFFFFF) else Color(0xD9FFFFFF)

    fun hairline(dark: Boolean): Color = if (dark) Color(0x26FFFFFF) else Color(0x1F000000)

    fun danger(dark: Boolean): Color = if (dark) Color(0xFFFFB4AB) else Color(0xFFB3261E)

    fun symbolOn(tone: Color, dark: Boolean): Color = if (dark) lerp(tone, Color.White, 0.45f) else lerp(tone, Color.Black, 0.28f)

    fun symbolWell(tone: Color): Color = tone.copy(alpha = 0.34f)

    fun sheen(dark: Boolean): Color = Color.White.copy(alpha = if (dark) 0.12f else 0.5f)

    fun rim(dark: Boolean): Color = Color.White.copy(alpha = if (dark) 0.24f else 0.8f)

    val shadow = Color(0x40000000)
    val deep = Color(0xFF141318)
    val scrim = Color(0x47000000)
    val plain = Color(0xFF8A8F9C)
}
