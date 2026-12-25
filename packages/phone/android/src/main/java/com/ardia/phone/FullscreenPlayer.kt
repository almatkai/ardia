package com.ardia.phone

import android.app.Activity
import android.content.pm.ActivityInfo
import android.content.res.Configuration
import android.graphics.RectF
import android.os.SystemClock
import android.view.View
import android.widget.FrameLayout
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.platform.ViewCompositionStrategy
import com.ardia.browser.FullscreenPlayback
import com.ardia.browser.PageMediaSessionHub
import com.ardia.browser.VideoClock
import com.ardia.design.LocalArdiaDarkTheme
import kotlinx.coroutines.delay
import kotlin.math.abs

internal object PlayerMath {
    val SPEEDS = listOf(0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0)
    const val FAST = 2.0
    const val SHOWN_MS = 3000L
    const val UNLOCK_SHOWN_MS = 2000L
    const val TWICE_MS = 300L
    const val BURST_MS = 700L
    const val WAIT_MS = 400L
    const val NOTE_MS = 900L
    const val TURNING_ASPECT = 1.05
    const val TABLET_WIDTH_DP = 600

    fun speedLabel(rate: Double): String = if (abs(rate - 1.0) < 0.01) "Normal" else "${"%.2f".format(java.util.Locale.ROOT, rate).trimEnd('0').trimEnd('.')}x"

    fun fillScale(frameWidth: Int, frameHeight: Int, aspect: Double): Float {
        if (frameWidth <= 0 || frameHeight <= 0 || !aspect.isFinite() || aspect <= 0) return 1f
        val frame = frameWidth.toDouble() / frameHeight
        return (if (frame > aspect) frame / aspect else aspect / frame).toFloat()
    }

    fun hidesChrome(shown: Boolean, playing: Boolean, scrubbing: Boolean, now: Long, shownAt: Long): Boolean =
        shown && playing && !scrubbing && now - shownAt > SHOWN_MS

    fun tapSide(share: Float): Int = if (share < 0.36f) -1 else if (share > 0.64f) 1 else 0

    fun turns(aspect: Double, smallestWidthDp: Int): Boolean = aspect > TURNING_ASPECT && smallestWidthDp < TABLET_WIDTH_DP
}

internal class PlayerTaps {
    enum class Answer { Toggle, ToggleSoon, Leap }

    private var side = 0
    private var at = Long.MIN_VALUE / 2
    private var burstUntil = Long.MIN_VALUE / 2

    var leaps = 0
        private set

    fun tap(next: Int, now: Long): Answer {
        val same = next != 0 && next == side
        if (same && now < burstUntil) return leap(now)
        if (same && now - at < PlayerMath.TWICE_MS) {
            leaps = 0
            return leap(now)
        }
        side = next
        at = now
        burstUntil = Long.MIN_VALUE / 2
        return if (next == 0) Answer.Toggle else Answer.ToggleSoon
    }

    private fun leap(now: Long): Answer {
        leaps += 1
        burstUntil = now + PlayerMath.BURST_MS
        return Answer.Leap
    }
}

internal enum class PlayerSheet { Settings, Speed }

internal class VideoPlayerState {
    var clock by mutableStateOf<VideoClock?>(null)
    var chrome by mutableStateOf(true)
    var locked by mutableStateOf(false)
    var unlockShown by mutableStateOf(false)
    var filled by mutableStateOf(false)
    var playing by mutableStateOf(true)
    var ended by mutableStateOf(false)
    var waiting by mutableStateOf(false)
    var fast by mutableStateOf(false)
    var scrub by mutableStateOf<Float?>(null)
    var sheet by mutableStateOf<PlayerSheet?>(null)
    var note by mutableStateOf<String?>(null)
    var burstSide by mutableIntStateOf(0)
    var burstSeconds by mutableIntStateOf(0)
    var canFloat by mutableStateOf(false)
    var shownAt by mutableLongStateOf(0L)
    var unlockAt by mutableLongStateOf(0L)
    val busy = HashMap<String, RectF>()
}

internal interface VideoPlayerActions {
    fun toggle()
    fun skip(direction: Int)
    fun speed(rate: Double)
    fun captions()
    fun zoom()
    fun rotate()
    fun lock()
    fun unlock()
    fun float()
    fun leave()
    fun sheet(next: PlayerSheet?)
    fun scrub(fraction: Float)
    fun seek(fraction: Float)
    fun tapped(share: Float)
    fun held()
    fun released()
}

internal class FullscreenPlayer(
    private val activity: Activity,
    private val frame: FrameLayout,
    private val video: View,
    private val playback: FullscreenPlayback,
    private val gestures: FullscreenGestures?,
    private val float: (() -> Boolean)?,
    private val exit: () -> Unit = {},
    private val used: () -> Unit = {},
    private var turned: Boolean = false,
) : VideoPlayerActions {
    private val state = VideoPlayerState()
    private val taps = PlayerTaps()
    private var rateBefore: Double? = null
    private var waitingSince = 0L
    private val toggleChrome = Runnable { flipChrome() }
    private val endBurst = Runnable { state.burstSide = 0 }
    private val endNote = Runnable { state.note = null }

    val view: ComposeView = ComposeView(activity).apply {
        setViewCompositionStrategy(ViewCompositionStrategy.DisposeOnDetachedFromWindow)
        setContent {
            CompositionLocalProvider(LocalArdiaDarkTheme provides true) {
                LaunchedEffect(Unit) {
                    while (true) {
                        refresh()
                        delay(if (state.chrome || state.scrub != null) QUICK_TICK_MS else TICK_MS)
                    }
                }
                VideoPlayerControls(state, this@FullscreenPlayer)
            }
        }
    }

    init {
        state.canFloat = float != null
        state.shownAt = SystemClock.uptimeMillis()
        gestures?.blocked = { x, y -> state.sheet != null || (state.chrome && !state.locked && state.busy.values.any { it.contains(x, y) }) }
        gestures?.player = object : FullscreenGestures.PlayerHooks {
            override fun scrubbed(fraction: Float) = scrub(fraction)

            override fun scrubDone(fraction: Float?) {
                if (fraction != null) seek(fraction) else state.scrub = null
            }

            override fun pulled(distance: Float) = pull(distance)

            override fun letGo(leaves: Boolean) {
                if (leaves) leave() else settle()
            }

            override fun pinched(fills: Boolean) {
                if (state.filled != fills) zoom()
            }
        }
        lab("player shown")
    }

    fun release() {
        listOf(toggleChrome, endBurst, endNote).forEach(frame::removeCallbacks)
        released()
        video.scaleX = 1f
        video.scaleY = 1f
        video.translationY = 0f
        gestures?.enabled = true
        gestures?.blocked = null
        gestures?.player = null
        (view.parent as? FrameLayout)?.removeView(view)
    }

    override fun tapped(share: Float) {
        if (state.locked) {
            state.unlockShown = true
            state.unlockAt = SystemClock.uptimeMillis()
            return
        }
        val side = if (state.clock?.duration == null) 0 else PlayerMath.tapSide(share)
        frame.removeCallbacks(toggleChrome)
        when (taps.tap(side, gestures?.touchedAt?.takeIf { it > 0 } ?: SystemClock.uptimeMillis())) {
            PlayerTaps.Answer.Toggle -> flipChrome()
            PlayerTaps.Answer.ToggleSoon -> frame.postDelayed(toggleChrome, PlayerMath.TWICE_MS)
            PlayerTaps.Answer.Leap -> {
                used()
                state.chrome = false
                move(side)
                state.burstSide = side
                state.burstSeconds = taps.leaps * PageMediaSessionHub.skipSeconds
                frame.removeCallbacks(endBurst)
                frame.postDelayed(endBurst, PlayerMath.BURST_MS)
            }
        }
    }

    private fun flipChrome() {
        state.chrome = !state.chrome
        if (state.chrome) keepShown()
    }

    override fun held() {
        if (state.locked || !state.playing || state.sheet != null) return
        used()
        rateBefore = state.clock?.rate ?: 1.0
        playback.setRate(PlayerMath.FAST)
        state.fast = true
        state.chrome = false
        gestures?.enabled = false
        lab("fast")
    }

    override fun released() {
        val before = rateBefore ?: return
        rateBefore = null
        playback.setRate(before)
        state.fast = false
        gestures?.enabled = true
    }

    override fun toggle() {
        used()
        if (state.ended) playback.seek(0.0)
        val sent = if (state.playing) playback.pause() else playback.play()
        if (sent) state.playing = !state.playing
        lab("toggle playing=${state.playing} sent=$sent")
        keepShown()
    }

    override fun skip(direction: Int) {
        used()
        move(direction)
        keepShown()
    }

    private fun move(direction: Int) {
        val clock = state.clock
        val seconds = (PageMediaSessionHub.skipSeconds * direction).toDouble()
        val sent = playback.skip(seconds)
        if (sent && clock != null) {
            val target = (clock.position + seconds).coerceAtLeast(0.0)
            state.clock = clock.copy(position = clock.duration?.let { target.coerceAtMost(it) } ?: target)
        }
        lab("skip ${seconds.toInt()} sent=$sent")
    }

    override fun speed(rate: Double) {
        used()
        val sent = playback.setRate(rate)
        if (sent) state.clock = state.clock?.copy(rate = rate)
        lab("speed $rate sent=$sent")
        sheet(null)
    }

    override fun captions() {
        used()
        val on = state.clock?.captions != VideoClock.CAPTIONS_ON
        val sent = playback.setCaptions(on)
        if (sent) state.clock = state.clock?.copy(captions = if (on) VideoClock.CAPTIONS_ON else VideoClock.CAPTIONS_OFF)
        lab("captions $on sent=$sent")
        keepShown()
    }

    override fun zoom() {
        used()
        state.filled = !state.filled
        applyZoom()
        note(if (state.filled) "Zoomed to fill" else "Original")
        lab("zoom ${if (state.filled) "fill" else "fit"}")
        keepShown()
    }

    override fun rotate() {
        used()
        val landscape = activity.resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE
        activity.requestedOrientation = if (landscape) ActivityInfo.SCREEN_ORIENTATION_PORTRAIT else ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        lab("rotate to ${if (landscape) "portrait" else "landscape"}")
        keepShown()
    }

    override fun lock() {
        used()
        state.locked = true
        state.unlockShown = true
        state.unlockAt = SystemClock.uptimeMillis()
        state.sheet = null
        gestures?.enabled = false
        lab("locked")
    }

    override fun unlock() {
        used()
        state.locked = false
        state.unlockShown = false
        gestures?.enabled = true
        state.chrome = true
        keepShown()
        lab("unlocked")
    }

    override fun float() {
        used()
        val sent = float?.invoke() == true
        lab("float sent=$sent")
    }

    override fun leave() {
        used()
        lab("leave")
        exit()
    }

    override fun sheet(next: PlayerSheet?) {
        state.sheet = next
        keepShown()
    }

    override fun scrub(fraction: Float) {
        state.scrub = fraction.coerceIn(0f, 1f)
        keepShown()
    }

    override fun seek(fraction: Float) {
        used()
        val clock = state.clock
        val duration = clock?.duration
        if (duration != null) {
            val target = duration * fraction
            if (playback.seek(target)) state.clock = clock.copy(position = target)
            lab("seek ${target.toInt()}")
        }
        state.scrub = null
        keepShown()
    }

    private fun pull(distance: Float) {
        val share = (distance / frame.height.coerceAtLeast(1)).coerceIn(0f, 1f)
        val scale = (if (state.filled) fillScale() else 1f) * (1f - share * PULLED_SHRINK)
        video.translationY = distance.coerceAtLeast(0f) * PULLED_FOLLOW
        video.scaleX = scale
        video.scaleY = scale
        state.chrome = false
    }

    private fun settle() {
        val scale = if (state.filled) fillScale() else 1f
        video.animate().translationY(0f).scaleX(scale).scaleY(scale).setDuration(SETTLE_MS).start()
    }

    private fun note(text: String) {
        state.note = text
        frame.removeCallbacks(endNote)
        frame.postDelayed(endNote, PlayerMath.NOTE_MS)
    }

    private fun keepShown() {
        state.shownAt = SystemClock.uptimeMillis()
    }

    private fun refresh() {
        view.visibility = if (activity.isInPictureInPictureMode) View.GONE else View.VISIBLE
        val now = playback.clock()
        val time = SystemClock.uptimeMillis()
        if (now != null) {
            if (now.playing != state.playing) state.playing = now.playing
            state.clock = now
            if (now.ended && !state.ended) state.chrome = true
            state.ended = now.ended
            if (!now.waiting) waitingSince = 0L else if (waitingSince == 0L) waitingSince = time
            state.waiting = waitingSince != 0L && time - waitingSince > PlayerMath.WAIT_MS
            turn(now.aspect)
        }
        val busy = state.scrub != null || state.sheet != null
        if (PlayerMath.hidesChrome(state.chrome, state.playing, busy, time, state.shownAt)) state.chrome = false
        if (state.unlockShown && state.locked && time - state.unlockAt > PlayerMath.UNLOCK_SHOWN_MS) state.unlockShown = false
        if (state.filled && video.translationY == 0f) applyZoom()
    }

    private fun turn(aspect: Double) {
        if (turned || aspect <= 0.0) return
        turned = true
        if (!PlayerMath.turns(aspect, activity.resources.configuration.smallestScreenWidthDp)) return
        activity.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        lab("turned to landscape")
    }

    private fun fillScale(): Float = PlayerMath.fillScale(frame.width, frame.height, state.clock?.aspect ?: 0.0)

    private fun applyZoom() {
        val scale = if (state.filled) fillScale() else 1f
        video.scaleX = scale
        video.scaleY = scale
    }

    private fun lab(line: String) {
        if (PhoneLab.isOn) android.util.Log.i("PAGELAB", "PAGELAB video $line")
    }

    private companion object {
        const val TICK_MS = 250L
        const val QUICK_TICK_MS = 100L
        const val SETTLE_MS = 180L
        const val PULLED_SHRINK = 0.35f
        const val PULLED_FOLLOW = 0.6f
    }
}

internal class FullscreenPlayerWatch(
    private val activity: Activity,
    private val frame: FrameLayout,
    private val video: View,
    private val playback: FullscreenPlayback?,
    private val gestures: FullscreenGestures?,
    private val float: (() -> Boolean)?,
    private val exit: () -> Unit = {},
    private val used: () -> Unit = {},
) {
    private var player: FullscreenPlayer? = null
    private var floated = false
    private var looks = 0
    private var shownBefore = false
    private var missed = 0
    private val look = object : Runnable {
        override fun run() {
            val clock = playback?.clock()
            if (player == null && playback != null && clock?.inPlayer == true) {
                player = FullscreenPlayer(activity, frame, video, playback, gestures, float, exit, used, shownBefore).also { frame.addView(it.view, frame.indexOfChild(video) + 1) }
                shownBefore = true
            }
            missed = if (player != null && clock?.inPlayer == false) missed + 1 else 0
            if (missed >= MOST_MISSED) {
                player?.release()
                player = null
                missed = 0
            }
            if (!floated && clock?.popOut == true && float != null) floated = float.invoke()
            looks += 1
            frame.postDelayed(this, if (looks < QUICK_LOOKS) QUICK_LOOK_MS else LOOK_MS)
        }
    }

    init {
        frame.post(look)
    }

    fun release() {
        frame.removeCallbacks(look)
        player?.release()
        player = null
    }

    private companion object {
        const val QUICK_LOOK_MS = 100L
        const val LOOK_MS = 250L
        const val QUICK_LOOKS = 50
        const val MOST_MISSED = 2
    }
}
