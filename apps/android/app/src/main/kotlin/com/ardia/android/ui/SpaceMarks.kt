package com.ardia.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.ardia.android.browse.Browser
import com.ardia.android.spaces.BarProfile
import com.ardia.android.spaces.BarSpace
import com.ardia.android.spaces.shownSpaces
import com.ardia.android.theme.GlassInk
import com.ardia.design.ArdiaSymbols
import com.ardia.mobile.ViewProfile

object SpaceIcons {
    private fun drawn(name: String, fill: String, stroke: String? = null, width: Float = 1f): ImageVector {
        val builder = ImageVector.Builder(name = name, defaultWidth = 24.dp, defaultHeight = 24.dp, viewportWidth = 16f, viewportHeight = 16f)
            .addPath(addPathNodes(fill), fill = SolidColor(Color.Black))
        if (stroke != null) {
            builder.addPath(addPathNodes(stroke), stroke = SolidColor(Color.Black), strokeLineWidth = width, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round)
        }
        return builder.build()
    }

    private val house by lazy { drawn("space.house", "M8 2 1.75 7.75H3.5v5.75h3.25v-3.75h2.5v3.75h3.25V7.75h1.75Z") }
    private val leaf by lazy {
        drawn(
            "space.leaf",
            "M14.25 1.75C6.75 1.75 2.5 4.6 2.5 9.2c0 1.25.35 2.3.95 3.1C5.1 9.2 7.6 7.1 10.6 5.8 7.8 7.6 5.6 9.85 4.3 13.1c.9.65 2 .95 3.35.95 4.75 0 6.6-4.4 6.6-12.3Z",
            "M4.3 13.1 2.2 14.6",
            1.3f,
        )
    }
    private val airplane by lazy {
        drawn("space.airplane", "M15 8c0-.65-.65-1.05-1.45-1.05H10.1L6.6 1.5H5.15l1.7 5.45H3.6L2.35 5.1H1.25L1.85 8l-.6 2.9h1.1l1.25-1.85h3.25l-1.7 5.45H6.6l3.5-5.45h3.45C14.35 9.05 15 8.65 15 8Z")
    }
    private val hammer by lazy {
        drawn("space.hammer", "M14.4 5.6 10.7 1.9c-1.4-.9-3.6-.9-5.4.4l1.4 1 -1.3 1.3 3.3 3.3 1.4-1.4 1.8 1.6Z", "M8.4 7.4l-5.9 6.1", 2.4f)
    }

    val person by lazy { drawn("profile.person", "M8 1.75a3.1 3.1 0 1 1 0 6.2a3.1 3.1 0 1 1 0-6.2ZM8 9.2c3.5 0 5.9 1.75 5.9 4.1 0 .6-.4.95-1 .95H3.1c-.6 0-1-.35-1-.95 0-2.35 2.4-4.1 5.9-4.1Z") }

    val choices = listOf("star.fill", "house.fill", "leaf.fill", "airplane", "hammer.fill", "paintpalette.fill", "folder.fill", "globe", "moon.fill", "sun.max.fill", "sparkles", "play.fill")

    fun named(name: String?): ImageVector? = when (name?.removeSuffix(".fill")) {
        null, "" -> null
        "house" -> house
        "leaf" -> leaf
        "airplane" -> airplane
        "hammer" -> hammer
        else -> ArdiaSymbols.named(name) ?: ArdiaSymbols.named("$name.fill")
    }
}

object Incognito {
    const val ID = "incognito"
    val space = BarSpace(ID, ID, "Incognito", null, "eyes", onPhone = false)
    val profile = BarProfile(ID, "Incognito", null, onPhone = false, listOf(space))
}

fun toneOf(space: BarSpace): Color = if (space.id == Incognito.ID) GlassInk.incognito else GlassInk.toneOf(space.color)

fun toneOf(profile: BarProfile): Color = if (profile.id == Incognito.ID) GlassInk.incognito else GlassInk.toneOf(profile.color)

private fun initialOf(name: String): String = name.firstOrNull { it.isLetterOrDigit() }?.uppercase() ?: "•"

@Composable
fun ProfileBadge(profile: BarProfile, size: Dp = 36.dp) {
    Box(Modifier.size(size).clip(CircleShape).background(toneOf(profile)), contentAlignment = Alignment.Center) {
        if (profile.id == Incognito.ID) {
            Symbol(ArdiaSymbols.eyes, size = size * 0.6f, tint = GlassInk.onBadge)
        } else {
            Text(initialOf(profile.name), color = GlassInk.onBadge, fontWeight = FontWeight.SemiBold, fontSize = (size.value * 0.47f).sp, lineHeight = (size.value * 0.5f).sp)
        }
    }
}

@Composable
fun SpaceMark(space: BarSpace, dark: Boolean, size: Dp = 36.dp) {
    val tone = toneOf(space)
    val ink = if (space.id == Incognito.ID) GlassInk.ink(dark) else GlassInk.symbolOn(tone, dark)
    Box(Modifier.size(size).clip(CircleShape).background(GlassInk.symbolWell(tone)), contentAlignment = Alignment.Center) {
        val icon = SpaceIcons.named(space.icon)
        if (icon != null) {
            Symbol(icon, size = size * 0.56f, tint = ink)
        } else {
            Text(initialOf(space.name), color = ink, fontWeight = FontWeight.SemiBold, fontSize = (size.value * 0.44f).sp, lineHeight = (size.value * 0.5f).sp)
        }
    }
}

@Composable
fun rememberShownSpaces(browser: Browser): List<ViewProfile> {
    val lineup by browser.spaces.lineup.collectAsState()
    val synced = syncedView(syncStateOf(rememberAndroidSync()))?.profiles.orEmpty()
    return remember(lineup, synced) { shownSpaces(lineup, synced) }
}

fun shownAmong(spaces: List<ViewProfile>, current: String?): ViewProfile? =
    spaces.firstOrNull { it.syncId == current } ?: spaces.firstOrNull { it.isDefault } ?: spaces.firstOrNull()

@Composable
fun NoteSyncedSpaces(browser: Browser) {
    val sync = rememberAndroidSync() ?: return
    val loaded by sync.loaded.collectAsState()
    val state = syncStateOf(sync) ?: return
    val profiles = state.view?.profiles
    LaunchedEffect(browser, loaded, state.isEnabled, profiles) {
        when {
            state.isEnabled && profiles != null -> browser.spaces.noteSynced(profiles)
            loaded && !state.isEnabled -> browser.spaces.noteSynced(emptyList())
        }
    }
}
