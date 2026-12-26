package com.ardia.android.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.VectorConverter
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.platform.LocalDensity
import com.ardia.android.browse.Browser
import com.ardia.android.browse.parseTone
import com.ardia.browser.PageState
import com.ardia.mobile.Tab
import com.ardia.android.theme.LocalBarLook
import kotlin.math.max

data class DeckRect(
    val left: Float,
    val top: Float,
    val width: Float,
    val height: Float,
) {
    val bottom: Float get() = top + height
}

data class DeckTransitionPose(
    val pageFrame: DeckRect,
    val cardFrame: DeckRect,
    val pageCornerDp: Float = 0f,
    val cardCornerDp: Float,
    val statusPx: Float = 0f,
) {
    fun frame(progress: Float): DeckRect {
        val t = if (progress.isFinite()) progress else 0f
        val width = max(pageFrame.width + (cardFrame.width - pageFrame.width) * t, 0f)
        val shrink = if (pageFrame.width > 0f) width / pageFrame.width else 1f
        val full = if (pageFrame.width > 0f) cardFrame.width / pageFrame.width * (pageFrame.height - statusPx) else cardFrame.height
        val height = max(shrink * (pageFrame.height - hiddenTop(t)) + (cardFrame.height - full) * t, 0f)
        val bottom = pageFrame.bottom + (cardFrame.bottom - pageFrame.bottom) * t
        return DeckRect(left = pageFrame.left + (cardFrame.left - pageFrame.left) * t, top = bottom - height, width = width, height = height)
    }

    fun hiddenTop(progress: Float): Float = if (progress.isFinite()) statusPx * progress.coerceIn(0f, 1f) else 0f

    fun cornerDp(progress: Float): Float {
        val t = if (progress.isFinite()) progress else 0f
        return max(pageCornerDp + (cardCornerDp - pageCornerDp) * t, 0f)
    }

    fun chromeAlpha(progress: Float): Float =
        ((progress - CHROME_START) / (1f - CHROME_START)).coerceIn(0f, 1f)

    fun pageBarAlpha(progress: Float): Float = 1f - controlsAlpha(progress)

    fun controlsAlpha(progress: Float): Float =
        ((progress - CONTROLS_START) / (CONTROLS_END - CONTROLS_START)).coerceIn(0f, 1f)

    fun backdropAlpha(progress: Float): Float =
        (progress / BACKDROP_END).coerceIn(0f, 1f)

    fun shadowElevationDp(progress: Float, cardElevationDp: Float): Float =
        (cardElevationDp * progress.coerceIn(0f, 1f)).coerceAtLeast(0f)

    companion object {
        private const val CHROME_START = 0.5f
        private const val BACKDROP_END = 0.45f
        private const val CONTROLS_START = 0.15f
        private const val CONTROLS_END = 0.7f
        const val CHROME_RISE = 18f
    }
}

enum class DeckTransitionPhase {
    Pulling,
    EnteringDeck,
    OpeningTab,
    SettlingTab,
}

data class ActiveDeckTransition(
    val serial: Long,
    val phase: DeckTransitionPhase,
    val tab: Tab,
    val pose: DeckTransitionPose,
    val cardElevationDp: Float,
    val initialProgress: Float,
)

@Stable
class DeckTransitionController {
    var active by mutableStateOf<ActiveDeckTransition?>(null)
        private set
    val progress = Animatable(0f)
    val offset = Animatable(Offset.Zero, Offset.VectorConverter)
    val reveal = Animatable(1f)
    val overlayAlpha = Animatable(1f)
    var lifting by mutableStateOf(false)
        private set
    private var serial by mutableLongStateOf(0L)
    private var syncedSerial by mutableLongStateOf(0L)

    val isActive: Boolean get() = active != null

    fun currentProgress(): Float {
        val current = active ?: return 0f
        return if (syncedSerial == current.serial) progress.value else current.initialProgress
    }

    fun currentFrame(): DeckRect? {
        val frame = active?.pose?.frame(currentProgress()) ?: return null
        val away = offset.value
        return if (away == Offset.Zero) frame else frame.copy(left = frame.left + away.x, top = frame.top + away.y)
    }

    fun beginPull(stage: DeckStage) {
        serial += 1L
        lifting = true
        active = ActiveDeckTransition(
            serial = serial,
            phase = DeckTransitionPhase.Pulling,
            tab = stage.tab,
            pose = stage.pose,
            cardElevationDp = stage.cardElevationDp,
            initialProgress = 0f,
        )
    }

    suspend fun syncPull() {
        val current = active?.takeIf { it.phase == DeckTransitionPhase.Pulling } ?: return
        progress.snapTo(current.initialProgress)
        offset.snapTo(Offset.Zero)
        reveal.snapTo(0f)
        syncedSerial = current.serial
    }

    fun land(expectedSerial: Long): Boolean {
        val current = active ?: return false
        if (current.serial != expectedSerial || current.phase != DeckTransitionPhase.Pulling) return false
        active = current.copy(phase = DeckTransitionPhase.EnteringDeck)
        return true
    }

    fun reachDeck() {
        lifting = false
    }

    fun currentOverlayAlpha(): Float {
        val current = active ?: return 0f
        return if (syncedSerial == current.serial) overlayAlpha.value else 1f
    }

    suspend fun syncTo(transition: ActiveDeckTransition) {
        progress.snapTo(transition.initialProgress)
        offset.snapTo(Offset.Zero)
        reveal.snapTo(1f)
        overlayAlpha.snapTo(1f)
        syncedSerial = transition.serial
    }

    val isEnteringDeck: Boolean get() = active?.phase == DeckTransitionPhase.EnteringDeck

    val isOpeningTab: Boolean get() = active?.phase == DeckTransitionPhase.OpeningTab

    val isSettlingTab: Boolean get() = active?.phase == DeckTransitionPhase.SettlingTab

    val keepDeckVisible: Boolean
        get() = lifting || active?.phase == DeckTransitionPhase.OpeningTab

    val hiddenTabId: String?
        get() = when (active?.phase) {
            DeckTransitionPhase.Pulling, DeckTransitionPhase.EnteringDeck, DeckTransitionPhase.OpeningTab -> active?.tab?.id
            DeckTransitionPhase.SettlingTab, null -> null
        }

    fun isHandling(tabId: String?): Boolean {
        val current = active ?: return false
        return tabId != null && current.tab.id == tabId &&
            (current.phase == DeckTransitionPhase.OpeningTab || current.phase == DeckTransitionPhase.SettlingTab)
    }

    fun prepareEnterDeck(
        tab: Tab,
        pageFrame: DeckRect,
        cardFrame: DeckRect,
        cardCornerDp: Float,
        cardElevationDp: Float,
        statusPx: Float = 0f,
    ) {
        val continuing = active?.let { it.tab.id == tab.id && it.phase == DeckTransitionPhase.OpeningTab } == true
        val start = if (continuing) progress.value.coerceIn(0f, 1f) else 0f
        serial += 1L
        active = ActiveDeckTransition(
            serial = serial,
            phase = DeckTransitionPhase.EnteringDeck,
            tab = tab,
            pose = DeckTransitionPose(
                pageFrame = pageFrame,
                cardFrame = cardFrame,
                pageCornerDp = 0f,
                cardCornerDp = cardCornerDp,
                statusPx = statusPx,
            ),
            cardElevationDp = cardElevationDp,
            initialProgress = start,
        )
    }

    fun startOpenTab(
        tab: Tab,
        pageFrame: DeckRect,
        cardFrame: DeckRect,
        cardCornerDp: Float,
        cardElevationDp: Float,
        statusPx: Float = 0f,
    ) {
        val continuing = active?.let { it.tab.id == tab.id && it.phase == DeckTransitionPhase.EnteringDeck } == true
        val start = if (continuing) progress.value.coerceIn(0f, 1f) else 1f
        serial += 1L
        active = ActiveDeckTransition(
            serial = serial,
            phase = DeckTransitionPhase.OpeningTab,
            tab = tab,
            pose = DeckTransitionPose(
                pageFrame = pageFrame,
                cardFrame = cardFrame,
                pageCornerDp = 0f,
                cardCornerDp = cardCornerDp,
                statusPx = statusPx,
            ),
            cardElevationDp = cardElevationDp,
            initialProgress = start,
        )
    }

    fun retargetCard(tabId: String, cardFrame: DeckRect, cardCornerDp: Float) {
        val current = active ?: return
        if ((current.phase != DeckTransitionPhase.EnteringDeck && current.phase != DeckTransitionPhase.Pulling) || current.tab.id != tabId) return
        if (current.pose.cardFrame == cardFrame && current.pose.cardCornerDp == cardCornerDp) return
        active = current.copy(
            pose = current.pose.copy(cardFrame = cardFrame, cardCornerDp = cardCornerDp),
        )
    }

    fun markExpanded(expectedSerial: Long) {
        val current = active ?: return
        if (current.serial != expectedSerial || current.phase != DeckTransitionPhase.OpeningTab) return
        active = current.copy(phase = DeckTransitionPhase.SettlingTab)
    }

    fun finish(expectedSerial: Long) {
        if (active?.serial == expectedSerial) cancel()
    }

    fun cancel() {
        if (active != null) active = null
        if (lifting) lifting = false
    }

    companion object {
        val MotionSpring = spring<Float>(
            dampingRatio = Spring.DampingRatioNoBouncy,
            stiffness = 420f,
            visibilityThreshold = 0.005f,
        )
        val SettleFade = tween<Float>(durationMillis = 50)
    }
}

@Composable
fun rememberDeckTransitionController(): DeckTransitionController = remember { DeckTransitionController() }

@Composable
fun DeckFlyingCard(
    browser: Browser,
    transition: ActiveDeckTransition,
    controller: DeckTransitionController,
    pictureRevision: Long,
) {
    val scheme = MaterialTheme.colorScheme
    val density = LocalDensity.current
    val tab = transition.tab
    var picture by remember(tab.id) { mutableStateOf<ImageBitmap?>(browser.pictures.cached(tab.id)) }
    LaunchedEffect(tab.id, tab.snapshotFile, pictureRevision) {
        picture = browser.pictures.load(tab.id, tab.snapshotFile) ?: picture
    }
    val title = tab.title.ifBlank { shownHost(tab.url).ifBlank { "Untitled Tab" } }
    val liveState = browser.pageOf(tab.id)?.state?.collectAsState()?.value
    val tone = (liveState?.let { it.themeColor ?: it.backgroundColor } ?: parseTone(tab.themeColor))?.let { Color(it) }
    val floor = pageFloor(browser, tab) ?: scheme.surface
    val status = with(density) { transition.pose.statusPx.toDp() }
    Column(Modifier.fillMaxSize().lifted(controller, { true }, { floor })) {
        Box(Modifier.fillMaxWidth().height(status).background(tone ?: scheme.surface))
        Box(Modifier.fillMaxWidth().weight(1f)) {
            val shown = picture
            if (shown != null) {
                PagePicture(shown, Modifier.fillMaxSize())
            } else {
                Box(Modifier.fillMaxSize().unscaled(controller)) { TabFace(tab, title, tone) }
            }
        }
    }
}

@Composable
fun DeckTransitionPageBar(browser: Browser, tab: Tab, modifier: Modifier) {
    val snapshot by browser.snapshot.collectAsState()
    val page by browser.shownPage.collectAsState()
    val matchingPage = page?.takeIf { it.id == tab.id }
    val state = matchingPage?.state?.collectAsState()?.value ?: PageState(url = tab.url, title = tab.title)
    val line = remember(snapshot, tab.isPrivate) { browser.swipeLine(tab.isPrivate) }
    val model = barModel(browser, state, tab.url, tab.faviconUrl, tab.isPrivate, line.size, tab.isQuick)
    MaterialTheme(colorScheme = LocalBarLook.current.scheme ?: MaterialTheme.colorScheme) {
        GlassBar(browser, model, line.size, pager = null, modifier = modifier, passing = true)
    }
}
