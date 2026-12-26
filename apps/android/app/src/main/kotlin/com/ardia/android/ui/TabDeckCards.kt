package com.ardia.android.ui

import androidx.compose.ui.semantics.stateDescription
import com.ardia.android.glass.glassFade
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.browse.TabGroupWords
import com.ardia.android.browse.parseTone
import com.ardia.android.glass.glassPlate
import com.ardia.android.theme.GlassInk
import com.ardia.android.theme.MaterialType
import com.ardia.design.ArdiaSymbols
import com.ardia.design.Corners
import com.ardia.design.LocalArdiaDarkTheme
import com.ardia.design.LocalReduceMotion
import com.ardia.mobile.Tab
import com.ardia.mobile.TabGroup
import kotlin.math.roundToInt
import kotlinx.coroutines.launch

internal class DeckHand(
    val scroll: Animatable<Float, *>,
    val shift: DeckShift,
    val sweep: Animatable<Float, *>,
)

@Composable
internal fun DeckCards(
    browser: Browser,
    tabs: List<Tab>,
    g: DeckGeometry,
    hand: DeckHand,
    hiddenTabId: String?,
    exiting: Boolean,
    backEnabled: Boolean,
    onOpenTab: (Tab, DeckRect, Float, Float) -> Unit,
    pictureRevision: Long,
    groups: List<TabGroup>,
    groupNames: Map<String, String>,
    chrome: () -> Float,
    modifier: Modifier = Modifier,
    onNewGroup: (Tab) -> Unit,
    nextAfter: (Tab) -> String?,
) {
    val canClose by rememberUpdatedState(!exiting)
    val haptics = LocalHapticFeedback.current
    val reduceMotion = LocalReduceMotion.current
    val count = tabs.size
    val scroll = hand.scroll
    val shift = hand.shift
    val lifts = remember { mutableMapOf<String, State<Float>>() }
    val open = { tab: Tab, frame: DeckRect -> onOpenTab(tab, frame, DeckGeometry.CORNER, 10f) }
    BackHandler(enabled = backEnabled) {
        browser.back { tab ->
            val index = tabs.indexOfFirst { it.id == tab.id }
            val frame = g.backFrame(index, count, scroll.value, lifts[tab.id])
            if (frame == null) browser.showTab(tab.id) else open(tab, frame)
        }
    }
    val mounted by remember(count, g, shift) {
        derivedStateOf {
            val near = g.mountedIndices(scroll.value, count)
            if (shift.now == 0f) near else (near + g.mountedIndices(scroll.value - shift.now, count)).distinct()
        }
    }
    Box(modifier.fillMaxSize().deckScroll(scroll, g.spacing, count, reduceMotion)) {
        mounted.forEach { index ->
            val tab = tabs[index]
            key(tab.id) {
                val lift = remember { Animatable(0f) }
                LaunchedEffect(exiting) {
                    if (exiting) lift.snapTo(0f)
                }
                DisposableEffect(tab.id) {
                    lifts[tab.id] = lift.asState()
                    onDispose { lifts.remove(tab.id) }
                }
                DeckCard(
                    browser = browser,
                    tab = tab,
                    g = g,
                    left = { g.leading(index - scroll.value + shift.of(index)) },
                    lift = lift,
                    sweep = { hand.sweep.value },
                    pictureRevision = pictureRevision,
                    exiting = exiting,
                    hidden = tab.id == hiddenTabId,
                    shown = chrome,
                    groupName = groupNames[tab.id],
                    groups = groups,
                    onNewGroup = onNewGroup,
                    onOpen = { rect ->
                        if (!exiting) {
                            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                            open(tab, rect)
                        }
                    },
                    onClose = {
                        if (canClose) {
                            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                            browser.closeTab(tab.id, next = nextAfter(tab))
                        }
                    },
                )
            }
        }
    }
}

@Composable
private fun DeckCard(
    browser: Browser,
    tab: Tab,
    g: DeckGeometry,
    left: () -> Float,
    lift: Animatable<Float, *>,
    sweep: () -> Float,
    pictureRevision: Long,
    exiting: Boolean,
    hidden: Boolean,
    shown: () -> Float,
    groupName: String?,
    groups: List<TabGroup>,
    onNewGroup: (Tab) -> Unit,
    onOpen: (DeckRect) -> Unit,
    onClose: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()
    val haptics = LocalHapticFeedback.current
    val reduceMotion = LocalReduceMotion.current
    var menu by remember(tab.id) { mutableStateOf(false) }
    var picture by remember(tab.id) { mutableStateOf<ImageBitmap?>(browser.pictures.cached(tab.id)) }
    LaunchedEffect(tab.snapshotFile, pictureRevision) {
        picture = browser.pictures.load(tab.id, tab.snapshotFile) ?: picture
    }
    val cardWidth = with(density) { g.cardWidth.toDp() }
    val cardHeight = with(density) { g.cardHeight.toDp() }
    val away = g.cardTop + g.cardHeight
    val latestOpen by rememberUpdatedState { onOpen(DeckRect(left(), g.cardTop + lift.value, g.cardWidth, g.cardHeight)) }
    val latestClose by rememberUpdatedState(onClose)
    val close: () -> Unit = {
        scope.launch {
            if (!reduceMotion) lift.animateTo(-away, tween(200, easing = EmphasizedAccelerate))
            latestClose()
        }
    }
    val title = tab.title.ifBlank { shownHost(tab.url).ifBlank { "Untitled Tab" } }
    val tone = parseTone(tab.themeColor)?.let { Color(it) }
    val floor = pageFloor(browser, tab) ?: scheme.surface
    val headerFade = with(density) { DeckGeometry.HEADER.dp.toPx() }
    val header = (DeckGeometry.HEADER + DeckGeometry.HEADER_GAP).dp
    Column(
        Modifier
            .offset { IntOffset(left().roundToInt(), (g.cardTop + lift.value - away * sweep()).roundToInt() - header.roundToPx()) },
        verticalArrangement = Arrangement.spacedBy(DeckGeometry.HEADER_GAP.dp),
    ) {
        DeckHeader(browser, tab, title, cardWidth, { shown() * (1f + (lift.value - away * sweep()) / headerFade).coerceIn(0f, 1f) }, menu, { menu = it && !exiting }, groups, onNewGroup, close)
        Box(
            Modifier
                .size(cardWidth, cardHeight)
                .quickEdge(tab.isQuick, DeckGeometry.CORNER.dp, QuickTab.cardOutset, shown)
                .drawWithContent { if (!hidden) drawContent() }
                .graphicsLayer {
                    shadowElevation = 10.dp.toPx()
                    shape = Corners.of(DeckGeometry.CORNER.dp)
                    clip = true
                }
                .background(floor)
                .semantics {
                    contentDescription = "$title, ${shownHost(tab.url)}"
                    if (tab.isQuick) stateDescription = QuickTab.TAB
                    onClick(label = "Open") { latestOpen(); true }
                    onLongClick(label = TabGroupWords.groupMenu) { menu = !exiting; true }
                    customActions = listOf(CustomAccessibilityAction(DeckMenuWords.closeTab) { close(); true })
                }
                .pointerInput(tab.id, exiting) {
                    detectTapGestures(
                        onTap = { latestOpen() },
                        onLongPress = {
                            if (!exiting) {
                                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                menu = true
                            }
                        },
                    )
                }
                .pointerInput(tab.id, g, reduceMotion, exiting) {
                    if (exiting) return@pointerInput
                    val tracker = VelocityTracker()
                    var travelled = 0f
                    val back = { scope.launch { lift.animateTo(0f, BrowserMotion.returnSpec(reduceMotion)) } }
                    detectVerticalDragGestures(
                        onDragStart = {
                            tracker.resetTracking()
                            travelled = lift.value
                        },
                        onDragEnd = {
                            val velocity = tracker.calculateVelocity().y
                            if (DeckPhysics.liftCloses(travelled, velocity / density.density, g.cardHeight)) close() else back()
                        },
                        onDragCancel = { back() },
                        onVerticalDrag = { change, amount ->
                            change.consume()
                            travelled += amount
                            tracker.addPosition(change.uptimeMillis, Offset(0f, travelled))
                            val next = if (travelled > 0f) travelled * 0.25f else travelled
                            scope.launch { lift.snapTo(next) }
                        },
                    )
                },
        ) {
            val page = picture
            if (page != null) {
                PagePicture(page, Modifier.fillMaxSize())
            } else {
                TabFace(tab, title, tone)
            }
            groupName?.let { GroupBadge(it, Modifier.align(Alignment.BottomStart)) }
        }
    }
}

@Composable
private fun DeckHeader(
    browser: Browser,
    tab: Tab,
    title: String,
    width: Dp,
    shown: () -> Float,
    menu: Boolean,
    onMenu: (Boolean) -> Unit,
    groups: List<TabGroup>,
    onNewGroup: (Tab) -> Unit,
    onClose: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    Row(
        Modifier.width(width).height(DeckGeometry.HEADER.dp).glassFade(shown).padding(start = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        TabMark(tab, 32.dp, 20.dp)
        Text(
            title,
            modifier = Modifier.weight(1f).clearAndSetSemantics {},
            style = MaterialType.titleMedium,
            color = scheme.onSurface,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Box {
            BarIconButton(ArdiaSymbols.ellipsis, "More for $title", { onMenu(true) }, modifier = Modifier.graphicsLayer { rotationZ = 90f }, tint = scheme.onSurface, width = 44.dp, size = 22.dp)
            TabGroupMenu(menu, { onMenu(false) }, browser, tab, groups, onNewGroup, onClose)
        }
    }
}

@Composable
internal fun TabMark(tab: Tab, plate: Dp, glyph: Dp, modifier: Modifier = Modifier) {
    val scheme = MaterialTheme.colorScheme
    Box(modifier.size(plate).glassPlate(CircleShape, GlassInk.disc(LocalArdiaDarkTheme.current)), contentAlignment = Alignment.Center) {
        if (tab.isPrivate) IncognitoMark(glyph, scheme.onSurface, closed = true) else Favicon(tab.faviconUrl, tab.url, glyph, isPrivate = tab.isPrivate, bare = true)
    }
}
