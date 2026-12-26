package com.ardia.android.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventTimeoutCancellationException
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.browse.SearchOrigin
import com.ardia.android.glass.GlassLook
import com.ardia.android.glass.LocalGlassBackdrop
import com.ardia.android.glass.glass
import com.ardia.android.glass.glassTouch
import com.ardia.android.glass.rememberGlassTouch
import com.ardia.android.spaces.BarProfile
import com.ardia.android.spaces.BarSpace
import com.ardia.android.theme.GlassInk
import com.ardia.android.theme.LocalBarLook
import com.ardia.android.theme.MaterialType
import com.ardia.design.ArdiaSymbols
import com.ardia.design.Corners
import com.ardia.design.LocalReduceMotion
import com.ardia.design.Radius
import com.ardia.mobile.Tab
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

object GlassBarSize {
    val gap = 7.dp
    val left = 100.dp
    val reel = 44.dp
    val dots = 42.dp
    val side = 6.dp
    const val HOLD_MS = 380L
}

object GlassBarWords {
    const val NEW_TAB = "New Tab"
    const val NEW_INCOGNITO = "New Incognito Tab"
    const val CREATE = "Create"
    const val SEARCH = "Search or enter address"
    const val SEARCH_SHORT = "Search the web"

    fun tabs(count: Int): String = "Tabs, $count ${if (count == 1) "tab" else "tabs"}"

    fun tabCount(count: Int): String = if (count == 1) "1 tab" else "$count tabs"

    fun spaceCount(count: Int): String = if (count == 1) "1 space" else "$count spaces"
}

@Composable
fun glassDark(): Boolean = (LocalBarLook.current.scheme ?: MaterialTheme.colorScheme).surface.luminance() < 0.5f

data class BarPlaceNow(val profiles: List<BarProfile>, val profile: BarProfile, val space: BarSpace)

@Composable
fun rememberBarPlace(browser: Browser): BarPlaceNow {
    val lineup by browser.spaces.lineup.collectAsState()
    val snapshot by browser.snapshot.collectAsState()
    val incognito by browser.incognito.collectAsState()
    val separate = remember(browser) { browser.engine.separatesPrivatePages }
    return remember(lineup, snapshot.spaces.current, incognito, separate) {
        val space = if (incognito) Incognito.space else lineup.holding(snapshot.spaces.current)
        val profile = if (incognito) Incognito.profile else lineup.profileOf(space.id)
        BarPlaceNow(if (separate) lineup.profiles + Incognito.profile else lineup.profiles, profile, space)
    }
}

@Composable
fun GlassBar(browser: Browser, model: PageBarModel?, tabCount: Int, pager: TabSwipeController?, modifier: Modifier = Modifier, passing: Boolean = false) {
    val state = LocalGlassBar.current
    val dark = glassDark()
    val anchors = LocalSearchAnchors.current
    val lift = LocalDeckLift.current
    GlassBarRow(browser, if (model == null) SearchOrigin.Start else SearchOrigin.Page, passing, modifier) {
        if (model?.quick == true) Box(Modifier.matchParentSize().quickEdge(true, Radius.panel))
        if (model != null) LoadWash(model.progress, model.loading, Modifier.matchParentSize())
        Row(Modifier.fillMaxSize(), verticalAlignment = Alignment.CenterVertically) {
            AddressFace(browser, model, pager, dark, Modifier.weight(1f).fillMaxHeight()) {
                if (model != null) {
                    state.open(GlassPanel.Address)
                } else {
                    state.frames[GlassPart.Address]?.let { anchors.note(SearchOrigin.Start, it) }
                    browser.newTab()
                }
            }
            DotsButton(tabCount, dark, onTabs = { state.open(GlassPanel.Tabs) }, onDeck = { if (lift?.open() != true) browser.showDeck() })
        }
    }
}

@Composable
internal fun GlassBarRow(browser: Browser, origin: SearchOrigin, passing: Boolean, modifier: Modifier = Modifier, middle: @Composable BoxScope.() -> Unit) {
    val state = LocalGlassBar.current
    val dark = glassDark()
    Row(modifier.fillMaxWidth().height(Bar.height), horizontalArrangement = Arrangement.spacedBy(GlassBarSize.gap)) {
        SpacesPiece(browser, state, dark, passing)
        GlassPiece(GlassPart.Address, dark, vertical = false, passing, modifier = Modifier.weight(1f), content = middle)
        GlassPiece(GlassPart.Plus, dark, vertical = false, passing, modifier = Modifier.width(Bar.height)) {
            PlusButton(browser, state, dark, origin)
        }
    }
}

@Composable
private fun SpacesPiece(browser: Browser, state: GlassBarState, dark: Boolean, passing: Boolean) {
    val still = LocalReduceMotion.current
    val place = rememberBarPlace(browser)
    val spaces = place.profile.spaces
    val spaceIndex = spaces.indexOfFirst { it.id == place.space.id }.coerceAtLeast(0)
    val profileIndex = place.profiles.indexOfFirst { it.id == place.profile.id }.coerceAtLeast(0)
    val spaceReel = remember(place.profile.id) { ReelState(spaceIndex) }
    val profileReel = remember { ReelState(profileIndex) }
    if (!passing) SideEffect {
        state.spaceReel = spaceReel
        state.tones = spaces.map(::toneOf)
    }
    LaunchedEffect(place.space) { state.settleTone(toneOf(place.space), still) }
    GlassPiece(GlassPart.Spaces, dark, vertical = true, passing, modifier = Modifier.width(GlassBarSize.left)) {
        Row(Modifier.fillMaxSize().padding(horizontal = GlassBarSize.side)) {
            Reel(
                items = place.profiles,
                index = profileIndex,
                reel = profileReel,
                label = "Profile",
                nameOf = { it.name },
                onPeek = { state.say(Callout(it, null)) },
                onCommit = { to -> profileTarget(browser, place.profiles[to])?.let { state.goTo(browser, it, to > profileIndex, still, profileChange = true) } },
                onSettle = state::hush,
                onTap = { state.open(GlassPanel.Profiles) },
            ) { ProfileBadge(it) }
            Reel(
                items = spaces,
                index = spaceIndex,
                reel = spaceReel,
                label = "Space",
                nameOf = { it.name },
                onPeek = { state.say(Callout(place.profile, it)) },
                onCommit = { to -> state.goTo(browser, spaces[to], to > spaceIndex, still, profileChange = false) },
                onSettle = state::hush,
                onTap = { state.open(GlassPanel.Spaces) },
                beforeSettle = state::holdTone,
            ) { SpaceMark(it, dark) }
        }
    }
}

fun profileTarget(browser: Browser, profile: BarProfile): BarSpace? =
    if (profile.id == Incognito.ID) Incognito.space else browser.spaces.returningTo(profile.id)

@Composable
private fun GlassPiece(part: GlassPart, dark: Boolean, vertical: Boolean, passing: Boolean, modifier: Modifier, content: @Composable BoxScope.() -> Unit) {
    val state = LocalGlassBar.current
    val backdrop = LocalGlassBackdrop.current
    val touch = rememberGlassTouch()
    val still = LocalReduceMotion.current
    val opened = state.panel
    val covered = opened != null
    val mine = opened?.part == part
    val shown by animateFloatAsState(if (covered) 0f else 1f, if (mine) tween(0) else tween(if (covered || still) 120 else 180, delayMillis = if (covered) 0 else 90), label = "piece")
    Box(
        modifier
            .fillMaxHeight()
            .then(if (passing) Modifier else Modifier.onGloballyPositioned { state.frames[part] = it.rootRect() })
            .graphicsLayer { alpha = shown }
            .glassTouch(touch, still, vertical)
            .dropShadow(Corners.of(Radius.panel), Shadow(radius = 18.dp, color = GlassInk.shadow, offset = DpOffset(0.dp, 6.dp)))
            .glass(backdrop, { GlassLook(GlassInk.fill(state.toneNow(), dark, panel = false), dark) }, Radius.panel, touch)
            .clip(Corners.panel),
        contentAlignment = Alignment.Center,
        content = content,
    )
}

@Composable
private fun <T> Reel(
    items: List<T>,
    index: Int,
    reel: ReelState,
    label: String,
    nameOf: (T) -> String,
    onPeek: (T) -> Unit,
    onCommit: (Int) -> Unit,
    onSettle: () -> Unit,
    onTap: () -> Unit,
    beforeSettle: suspend () -> Unit = {},
    cell: @Composable (T) -> Unit,
) {
    val still = LocalReduceMotion.current
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val now by rememberUpdatedState(index)
    val all by rememberUpdatedState(items)
    val peek by rememberUpdatedState(onPeek)
    val commit by rememberUpdatedState(onCommit)
    val settle by rememberUpdatedState(onSettle)
    val tap by rememberUpdatedState(onTap)
    val before by rememberUpdatedState(beforeSettle)
    LaunchedEffect(reel, index, items.size) {
        if (reel.dragging) return@LaunchedEffect
        if (still) reel.position.snapTo(index.toFloat()) else reel.position.animateTo(index.toFloat(), tween(240, easing = EmphasizedDecelerate))
    }
    fun step(by: Int): Boolean {
        val to = now + by
        if (to !in all.indices) return false
        commit(to)
        return true
    }
    Box(
        Modifier
            .width(GlassBarSize.reel)
            .fillMaxHeight()
            .semantics(mergeDescendants = true) {
                role = Role.Button
                contentDescription = label
                stateDescription = items.getOrNull(index)?.let(nameOf).orEmpty()
                customActions = listOf(
                    CustomAccessibilityAction("Next $label") { step(1) },
                    CustomAccessibilityAction("Previous $label") { step(-1) },
                )
                onClick { tap(); true }
            }
            .pointerInput(reel) {
                val pitch = ReelMath.PITCH * density
                awaitEachGesture {
                    val down = awaitFirstDown()
                    val tracker = VelocityTracker()
                    var travelled = 0f
                    var start = reel.position.value
                    var moving = false
                    var last = now
                    while (true) {
                        val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id }
                        if (change == null || change.isConsumed) break
                        tracker.addPosition(change.uptimeMillis, change.position)
                        if (!change.pressed) {
                            change.consume()
                            if (!moving) tap()
                            break
                        }
                        travelled += change.positionChange().y
                        if (!moving && abs(travelled) > viewConfiguration.touchSlop) {
                            moving = true
                            start = reel.position.value
                            reel.dragging = true
                            travelled = 0f
                        }
                        if (!moving) continue
                        change.consume()
                        val at = ReelMath.rubber(start - travelled / pitch, all.size)
                        scope.launch { reel.position.snapTo(at) }
                        val near = at.roundToInt().coerceIn(0, all.lastIndex)
                        if (near != last) haptics.performHapticFeedback(HapticFeedbackType.SegmentTick)
                        last = near
                        peek(all[near])
                    }
                    if (moving) {
                        val to = ReelMath.landing(start - travelled / pitch, now, tracker.calculateVelocity().y / density, travelled, all.size)
                        peek(all[to])
                        settle()
                        scope.launch {
                            before()
                            reel.dragging = false
                            if (to != now) commit(to)
                            if (still) reel.position.snapTo(to.toFloat()) else reel.position.animateTo(to.toFloat(), tween(240, easing = EmphasizedDecelerate))
                        }
                    }
                }
            }
            .graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen)
            .drawWithContent {
                drawContent()
                drawRect(Brush.verticalGradient(0f to Color.Transparent, 0.2f to Color.Black, 0.8f to Color.Black, 1f to Color.Transparent), blendMode = BlendMode.DstIn)
            }
            .clipToBounds(),
        contentAlignment = Alignment.Center,
    ) {
        items.forEachIndexed { at, item ->
            Box(
                Modifier.clearAndSetSemantics {}.graphicsLayer {
                    val away = at - reel.position.value
                    translationY = away * ReelMath.PITCH * density
                    alpha = if (abs(away) < 1.4f) 1f else 0f
                },
            ) { cell(item) }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun AddressFace(browser: Browser, model: PageBarModel?, pager: TabSwipeController?, dark: Boolean, modifier: Modifier, onOpen: () -> Unit) {
    val haptics = LocalHapticFeedback.current
    var width by remember { mutableFloatStateOf(0f) }
    val lift = LocalDeckLift.current
    val swipe = if (pager != null) Modifier.tabSwipeGesture(pager, browser::step, browser::showDeck, lift) else Modifier
    val label = model?.let { "Address, ${it.host}" } ?: GlassBarWords.SEARCH
    fun shift(): Float = pager?.let { if (it.settlingTab != null || it.width <= 0f) 0f else it.offset.value / it.width * width } ?: 0f
    Box(
        modifier
            .onSizeChanged { width = it.width.toFloat() }
            .then(swipe)
            .combinedClickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                onLongClickLabel = if (model != null) "Page Menu" else null,
                onLongClick = if (model != null) ({
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    browser.openPageMenu()
                }) else null,
                role = Role.Button,
                onClick = onOpen,
            )
            .semantics { contentDescription = label }
            .clipToBounds(),
    ) {
        FaceLabel(dark, Modifier.graphicsLayer { translationX = shift() }, model?.host ?: GlassBarWords.SEARCH_SHORT) {
            if (model != null) AddressGlyph(model) else Symbol(ArdiaSymbols.magnifyingglass, size = Bar.fieldIcon, tint = GlassInk.quietInk(dark))
        }
        if (pager != null && pager.dragging || pager != null && pager.offset.isRunning) {
            pager.left?.let { NeighbourLabel(it, dark, Modifier.graphicsLayer { translationX = shift() - width }) }
            pager.right?.let { NeighbourLabel(it, dark, Modifier.graphicsLayer { translationX = shift() + width }) }
        }
    }
}

@Composable
private fun NeighbourLabel(tab: Tab, dark: Boolean, modifier: Modifier) {
    FaceLabel(dark, modifier, shownHost(tab.url).ifBlank { tab.title }) { Favicon(tab.faviconUrl, tab.url, Bar.fieldIcon, isPrivate = tab.isPrivate) }
}

@Composable
internal fun FaceLabel(dark: Boolean, modifier: Modifier, text: String, glyph: @Composable () -> Unit) {
    Row(
        modifier.fillMaxSize().padding(start = 14.dp, end = 4.dp).clearAndSetSemantics {},
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        glyph()
        Text(text, style = MaterialType.titleSmall, color = GlassInk.ink(dark), maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun DotsButton(tabCount: Int, dark: Boolean, onTabs: () -> Unit, onDeck: () -> Unit) {
    val haptics = LocalHapticFeedback.current
    val dot = rememberUpdateDot()
    Box(
        Modifier
            .width(GlassBarSize.dots)
            .fillMaxHeight()
            .combinedClickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
                role = Role.Button,
                onLongClickLabel = "Tab Deck",
                onLongClick = {
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    onDeck()
                },
                onClick = {
                    haptics.performHapticFeedback(HapticFeedbackType.VirtualKey)
                    onTabs()
                },
            )
            .semantics { contentDescription = GlassBarWords.tabs(tabCount) + if (dot) ", $UPDATE_DOT_WORDS" else "" },
        contentAlignment = Alignment.Center,
    ) {
        Symbol(ArdiaSymbols.ellipsis, size = Bar.icon, tint = GlassInk.ink(dark))
        if (dot) NoticeDot(Modifier.align(Alignment.TopEnd).offset(x = (-8).dp, y = 16.dp), described = false)
    }
}

@Composable
private fun PlusButton(browser: Browser, state: GlassBarState, dark: Boolean, searchOrigin: SearchOrigin) {
    val haptics = LocalHapticFeedback.current
    val anchors = LocalSearchAnchors.current
    val incognito by browser.incognito.collectAsState()
    val origin by rememberUpdatedState(searchOrigin)
    val search = search@{
        if (browser.search.value != null) {
            if (browser.makeSearchQuick()) haptics.performHapticFeedback(HapticFeedbackType.Confirm)
            return@search
        }
        browser.pictureShownTab()
        state.frames[GlassPart.Plus]?.let { anchors.note(origin, it) }
        browser.newTab()
    }
    var corner by remember { mutableStateOf(Offset.Zero) }
    Box(
        Modifier
            .size(Bar.height)
            .onGloballyPositioned { corner = it.rootRect().topLeft }
            .semantics(mergeDescendants = true) {
                role = Role.Button
                contentDescription = if (incognito) GlassBarWords.NEW_INCOGNITO else GlassBarWords.NEW_TAB
                onClick { search(); true }
                if (!incognito) customActions = listOf(CustomAccessibilityAction(QuickTab.NAME) { search(); browser.makeSearchQuick() })
                onLongClick(GlassBarWords.CREATE) { state.open(GlassPanel.Create); true }
            }
            .pointerInput(state) {
                val slack = 14.dp.toPx()
                awaitEachGesture {
                    val down = awaitFirstDown()
                    down.consume()
                    var travelled = Offset.Zero
                    var strayed = false
                    var heldMs = 0L
                    val lifted = try {
                        withTimeout(GlassBarSize.HOLD_MS) {
                            while (true) {
                                val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: return@withTimeout false
                                change.consume()
                                travelled += change.position - change.previousPosition
                                if (travelled.getDistance() > slack) strayed = true
                                heldMs = change.uptimeMillis - down.uptimeMillis
                                if (!change.pressed) return@withTimeout true
                            }
                            @Suppress("UNREACHABLE_CODE")
                            false
                        }
                    } catch (_: PointerEventTimeoutCancellationException) {
                        null
                    }
                    if (lifted != null) {
                        if (lifted && !strayed) {
                            haptics.performHapticFeedback(HapticFeedbackType.VirtualKey)
                            if (heldMs < GlassBarSize.HOLD_MS) search() else state.open(GlassPanel.Create)
                        }
                        return@awaitEachGesture
                    }
                    if (strayed) return@awaitEachGesture
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    state.open(GlassPanel.Create)
                    state.held = true
                    while (true) {
                        val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                        change.consume()
                        travelled += change.position - change.previousPosition
                        if (travelled.getDistance() > slack) {
                            val hit = state.rowAt(corner + down.position + travelled)
                            if (hit != state.hot && hit != null) haptics.performHapticFeedback(HapticFeedbackType.SegmentTick)
                            state.hot = hit
                        }
                        if (!change.pressed) break
                    }
                    state.held = false
                    state.hot?.let { state.rows[it] }?.run?.invoke()
                }
            },
        contentAlignment = Alignment.Center,
    ) { Symbol(ArdiaSymbols.plus, size = Bar.icon, tint = GlassInk.ink(dark)) }
}
