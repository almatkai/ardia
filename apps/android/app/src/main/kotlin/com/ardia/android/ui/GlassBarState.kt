package com.ardia.android.ui

import androidx.compose.animation.Animatable as ColorAnimatable
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.tween
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.spaces.BarProfile
import com.ardia.android.spaces.BarSpace
import com.ardia.android.telemetry.Counted
import com.ardia.android.telemetry.NativeTelemetry
import com.ardia.mobile.Tab
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

enum class GlassPart { Spaces, Address, Plus }

sealed interface GlassPanel {
    val part: GlassPart

    data object Profiles : GlassPanel { override val part = GlassPart.Spaces }
    data object Spaces : GlassPanel { override val part = GlassPart.Spaces }
    data object Address : GlassPanel { override val part = GlassPart.Address }
    data object Tabs : GlassPanel { override val part = GlassPart.Address }
    data object Create : GlassPanel { override val part = GlassPart.Plus }
    data class EditSpace(val space: BarSpace?, override val part: GlassPart) : GlassPanel
    data class EditProfile(val profile: BarProfile?, override val part: GlassPart) : GlassPanel
    data class NewFolder(val tabId: String) : GlassPanel { override val part = GlassPart.Plus }
}

data class GlassRow(val rect: Rect, val run: () -> Unit)

data class Callout(val profile: BarProfile, val space: BarSpace?)

object ReelMath {
    const val PITCH = 48f
    const val SLACK = 0.28f
    const val FLICK = 300f

    fun rubber(position: Float, count: Int): Float {
        val last = (count - 1).coerceAtLeast(0).toFloat()
        return when {
            position < 0f -> position * SLACK
            position > last -> last + (position - last) * SLACK
            else -> position
        }
    }

    fun landing(position: Float, from: Int, velocity: Float, travelled: Float, count: Int): Int {
        val near = position.roundToInt()
        val flicked = near == from && abs(velocity) > FLICK && velocity * travelled > 0f
        val to = if (flicked) near + (if (travelled < 0f) 1 else -1) else near
        return to.coerceIn(0, (count - 1).coerceAtLeast(0))
    }
}

@Stable
class ReelState(index: Int) {
    val position = Animatable(index.toFloat())
    var dragging by mutableStateOf(false)
}

@Stable
class GlassBarState(private val scope: CoroutineScope) {
    var panel by mutableStateOf<GlassPanel?>(null)
        private set
    var held by mutableStateOf(false)
    val frames = mutableStateMapOf<GlassPart, Rect>()
    val rows = HashMap<String, GlassRow>()
    var hot by mutableStateOf<String?>(null)
    var callout by mutableStateOf<Callout?>(null)
        private set
    internal var spaceReel by mutableStateOf<ReelState?>(null)
    internal var tones by mutableStateOf<List<Color>>(emptyList())
    internal val tone = ColorAnimatable(Color.Gray)
    internal val slide = Animatable(0f)
    private var slideFrom = 1
    var arrival by mutableIntStateOf(0)
        private set
    var arriving: Tab? = null
        private set
    private var quieting: Job? = null

    fun open(next: GlassPanel) {
        rows.clear()
        hot = null
        callout = null
        panel = next
        NativeTelemetry.count(Counted.BarPanelsOpened)
    }

    fun close() {
        panel = null
        held = false
        hot = null
    }

    fun rowAt(point: Offset): String? = rows.entries.firstOrNull { it.value.rect.contains(point) }?.key

    fun say(next: Callout) {
        quieting?.cancel()
        callout = next
    }

    fun hush() {
        quieting?.cancel()
        quieting = scope.launch {
            delay(620)
            callout = null
        }
    }

    fun toneNow(): Color {
        val reel = spaceReel
        if (reel == null || !reel.dragging || tones.size < 2) return tone.value
        val at = reel.position.value.coerceIn(0f, tones.lastIndex.toFloat())
        val low = floor(at).toInt().coerceAtMost(tones.lastIndex - 1)
        return lerp(tones[low], tones[low + 1], at - low)
    }

    suspend fun settleTone(next: Color, still: Boolean) {
        if (still) tone.snapTo(next) else tone.animateTo(next, tween(240))
    }

    suspend fun holdTone() = tone.snapTo(toneNow())

    private fun arrive(tab: Tab?, down: Boolean, still: Boolean) {
        arriving = tab
        arrival += 1
        if (still) return
        slideFrom = if (down) 1 else -1
        scope.launch {
            slide.snapTo(1f)
            slide.animateTo(0f, tween(280, easing = CubicBezierEasing(0.2f, 0.8f, 0.2f, 1f)))
        }
    }

    fun goTo(browser: Browser, space: BarSpace, down: Boolean, still: Boolean, profileChange: Boolean) {
        browser.pictureShownTab()
        if (space.id == Incognito.ID) {
            arrive(browser.goIncognito(), down, still)
            return
        }
        NativeTelemetry.countPublic(if (profileChange) Counted.ProfilesSwitched else Counted.SpacesSwitched, browser.incognito.value)
        arrive(browser.goToSpace(space.id), down, still)
    }

    internal fun Modifier.slid(distance: Dp = 70.dp): Modifier = graphicsLayer {
        val away = slide.value
        if (away == 0f) return@graphicsLayer
        translationY = slideFrom * away * distance.toPx()
        alpha = 1f - 0.8f * away
    }
}

@Composable
fun rememberGlassBarState(): GlassBarState {
    val scope = rememberCoroutineScope()
    return remember(scope) { GlassBarState(scope) }
}

val LocalGlassBar = staticCompositionLocalOf<GlassBarState> { error("no glass bar") }
