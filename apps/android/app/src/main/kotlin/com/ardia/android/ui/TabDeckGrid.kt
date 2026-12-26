package com.ardia.android.ui

import androidx.compose.ui.semantics.stateDescription
import com.ardia.design.LocalArdiaDarkTheme
import com.ardia.android.theme.GlassInk
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.scrollBy
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.browse.TabGroupWords
import com.ardia.android.browse.parseTone
import com.ardia.android.theme.MaterialType
import com.ardia.design.ArdiaSymbols
import com.ardia.mobile.Tab
import com.ardia.mobile.TabGroup
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import com.ardia.design.Corners
import com.ardia.android.browse.SearchOrigin
import com.ardia.design.LocalReduceMotion

data class TabGridGeometry(val columns: Int, val columnWidth: Float, val faceHeight: Float, val corner: Float) {
    val rowHeight: Float get() = HEADER + CELL_SPACING + faceHeight
    val closeInset: Float get() = max(corner, CLOSE_PLATE / 2f + CLOSE_INSET_LEAST) - HEADER / 2f

    fun rowStart(index: Int): Int = (index - index % columns).coerceAtLeast(0)

    companion object {
        const val SIDE = 24f
        const val SPACING = 24f
        const val HEADER = 48f
        const val HEADER_SPACING = 6f
        const val TOP_FADE = 14f
        const val BELOW_HEADER = 8f
        const val CLOSE_PLATE = 24f
        const val CLOSE_GLYPH = 13.2f
        const val SELECTED_EDGE = 2.5f
        const val NEW_TAB_GLYPH = 28f
        private const val COLUMN_MIN = 150f
        private const val COLUMN_MAX = 260f
        private const val CLOSE_HIT_HEIGHT = 30f
        private const val CLOSE_INSET_LEAST = 6f
        private const val DISPLAY_CORNER = 39f
        private const val REACH = (HEADER - CLOSE_HIT_HEIGHT) / 2f
        val CELL_SPACING = max(0f, 8f - REACH)
        val ROW_SPACING = max(0f, 18f - REACH)
        val TOP_PADDING = max(0f, TOP_FADE - REACH)
        private const val FLICK = 500f
        private const val AGAINST = 250f
        private const val CLOSE_SHARE = 0.5f
        private const val FADE_TO = 0.35f

        fun of(width: Float, height: Float): TabGridGeometry {
            val available = width - SIDE * 2f
            val columns = max(1, ((available + SPACING) / (COLUMN_MIN + SPACING)).toInt())
            val columnWidth = min(COLUMN_MAX, max(0f, (available - SPACING * (columns - 1)) / columns))
            val faceHeight = columnWidth * height / max(width, 1f)
            val corner = min(max(DISPLAY_CORNER - SIDE, 0f), max(min(columnWidth, faceHeight) / 2f, 0f))
            return TabGridGeometry(columns, columnWidth, faceHeight, corner)
        }

        fun swipeCloses(dx: Float, vx: Float, width: Float): Boolean {
            if (dx == 0f) return false
            val along = if (dx > 0f) vx else -vx
            if (along >= FLICK) return true
            if (along <= -AGAINST) return false
            return abs(dx) >= width * CLOSE_SHARE
        }

        fun swipeFade(dx: Float, width: Float): Float = 1f - min(abs(dx) / max(width, 1f), 1f) * (1f - FADE_TO)
    }
}

@Composable
internal fun TabGrid(
    browser: Browser,
    tabs: List<Tab>,
    g: TabGridGeometry,
    selectedId: String?,
    hiddenTabId: String?,
    exiting: Boolean,
    backEnabled: Boolean,
    transition: DeckTransitionController,
    onOpenTab: (Tab, DeckRect, Float, Float) -> Unit,
    pictureRevision: Long,
    incognito: Boolean,
    top: Dp,
    bottom: Dp,
    groups: List<TabGroup>,
    groupNames: Map<String, String>,
    onNewGroup: (Tab) -> Unit,
) {
    val canClose by rememberUpdatedState(!exiting)
    val haptics = LocalHapticFeedback.current
    val density = LocalDensity.current
    val focus = tabs.indexOfFirst { it.id == selectedId }.takeIf { it >= 0 } ?: tabs.lastIndex
    val state = rememberLazyGridState(initialFirstVisibleItemIndex = g.rowStart(focus))
    val selectedFrameRef = remember(selectedId, g) { arrayOfNulls<DeckRect>(1) }
    BackHandler(enabled = backEnabled) {
        browser.back { tab ->
            val frame = selectedFrameRef[0]
            val visible = state.layoutInfo.visibleItemsInfo.any { it.key == tab.id }
            if (tab.id == selectedId && visible && frame != null) {
                onOpenTab(tab, frame, g.corner, 6f)
            } else {
                browser.showTab(tab.id)
            }
        }
    }
    LaunchedEffect(state) {
        val viewport = snapshotFlow { state.layoutInfo.viewportSize.height }.first { it > 0 }
        val placed = state.layoutInfo.visibleItemsInfo.firstOrNull { it.index == focus } ?: return@LaunchedEffect
        state.scrollBy(placed.offset.y - (viewport - with(density) { g.rowHeight.dp.toPx() }) / 2f)
    }
    val fade = with(density) { TabGridGeometry.TOP_FADE.dp.toPx() }
    val gridModifier = Modifier
        .fillMaxSize()
        .graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
        .drawWithCache {
            val mask = Brush.verticalGradient(0f to Color.Transparent, (fade / size.height).coerceIn(0f, 1f) to Color.Black)
            onDrawWithContent {
                drawContent()
                drawRect(mask, blendMode = BlendMode.DstIn)
            }
        }
    Box(Modifier.fillMaxSize().padding(top = top)) {
        LazyVerticalGrid(
            columns = GridCells.Fixed(g.columns),
            state = state,
            modifier = gridModifier,
            contentPadding = PaddingValues(start = TabGridGeometry.SIDE.dp, end = TabGridGeometry.SIDE.dp, top = TabGridGeometry.TOP_PADDING.dp, bottom = bottom),
            horizontalArrangement = Arrangement.spacedBy(TabGridGeometry.SPACING.dp),
            verticalArrangement = Arrangement.spacedBy(TabGridGeometry.ROW_SPACING.dp),
        ) {
            items(tabs, key = { it.id }) { tab ->
                GridTile(
                    browser = browser,
                    tab = tab,
                    g = g,
                    selected = tab.id == selectedId,
                    onSelectedFrame = { selectedFrameRef[0] = it },
                    hidden = tab.id == hiddenTabId,
                    exiting = exiting,
                    transition = transition,
                    onOpenTab = onOpenTab,
                    pictureRevision = pictureRevision,
                    groupName = groupNames[tab.id],
                    groups = groups,
                    onNewGroup = onNewGroup,
                    modifier = Modifier.animateItem(),
            ) {
                if (canClose) {
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    browser.closeTab(tab.id)
                }
            }
        }
            item(key = GRID_NEW_TAB) {
                GridNewTab(g, incognito, Modifier.animateItem()) {
                    haptics.performHapticFeedback(HapticFeedbackType.TextHandleMove)
                    if (incognito) browser.newIncognitoTab() else browser.newTab()
                }
            }
        }
    }
}

private const val GRID_NEW_TAB = "grid-new-tab"

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun GridTile(
    browser: Browser,
    tab: Tab,
    g: TabGridGeometry,
    selected: Boolean,
    onSelectedFrame: (DeckRect?) -> Unit,
    hidden: Boolean,
    exiting: Boolean,
    transition: DeckTransitionController,
    onOpenTab: (Tab, DeckRect, Float, Float) -> Unit,
    pictureRevision: Long,
    groupName: String?,
    groups: List<TabGroup>,
    onNewGroup: (Tab) -> Unit,
    modifier: Modifier,
    onClose: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    var menu by remember(tab.id) { mutableStateOf(false) }
    val swipe = remember(tab.id) { Animatable(0f) }
    val reduceMotion = LocalReduceMotion.current
    LaunchedEffect(exiting, swipe) {
        if (exiting) swipe.snapTo(0f)
    }
    val tileBoundsRef = remember(tab.id) { arrayOfNulls<DeckRect>(1) }
    var picture by remember(tab.id) { mutableStateOf<ImageBitmap?>(browser.pictures.cached(tab.id)) }
    LaunchedEffect(tab.snapshotFile, pictureRevision) {
        picture = browser.pictures.load(tab.id, tab.snapshotFile) ?: picture
    }
    val title = tab.title.ifBlank { shownHost(tab.url).ifBlank { "Untitled Tab" } }
    val tone = parseTone(tab.themeColor)?.let { Color(it) }
    val floor = pageFloor(browser, tab) ?: scheme.surfaceContainerLow
    val corner = Corners.of(g.corner.dp)
    Column(
        modifier
            .width(g.columnWidth.dp)
            .graphicsLayer {
                translationX = swipe.value
                alpha = if (hidden) 0f else TabGridGeometry.swipeFade(swipe.value / density, g.columnWidth)
            }
            .pointerInput(tab.id, g, reduceMotion, exiting) {
                if (exiting) return@pointerInput
                val tracker = VelocityTracker()
                var travelled = 0f
                detectHorizontalDragGestures(
                    onDragStart = {
                        tracker.resetTracking()
                        travelled = swipe.value
                    },
                    onDragEnd = {
                        val velocity = tracker.calculateVelocity().x
                        scope.launch {
                            if (TabGridGeometry.swipeCloses(swipe.value / density, velocity / density, g.columnWidth)) {
                                val away = (if (swipe.value > 0f) 1f else -1f) * (g.columnWidth.dp.toPx() * 2f + abs(swipe.value))
                                swipe.animateTo(away, tween(180, easing = EmphasizedAccelerate))
                                onClose()
                            } else {
                                swipe.animateTo(0f, BrowserMotion.returnSpec(reduceMotion))
                            }
                        }
                    },
                    onDragCancel = { scope.launch { swipe.animateTo(0f, BrowserMotion.returnSpec(reduceMotion)) } },
                    onHorizontalDrag = { change, amount ->
                        change.consume()
                        travelled += amount
                        tracker.addPosition(change.uptimeMillis, Offset(travelled, 0f))
                        scope.launch { swipe.snapTo(travelled) }
                    },
                )
            },
        verticalArrangement = Arrangement.spacedBy(TabGridGeometry.CELL_SPACING.dp),
    ) {
        Row(
            Modifier.fillMaxWidth().height(TabGridGeometry.HEADER.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(TabGridGeometry.HEADER_SPACING.dp),
        ) {
            if (tab.isPrivate) {
                Box(Modifier.size(16.dp).clip(CircleShape).background(scheme.surfaceContainerHighest), contentAlignment = Alignment.Center) {
                    Symbol(ArdiaSymbols.eyes, size = 12.dp, tint = scheme.onSurface)
                }
            } else {
                Favicon(tab.faviconUrl, tab.url, 16.dp)
            }
            Text(title, modifier = Modifier.weight(1f), style = MaterialType.labelLarge, color = scheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Box {
            Box(
                Modifier
                    .size(g.columnWidth.dp, g.faceHeight.dp)
                    .onGloballyPositioned { coords ->
                        val pos = coords.positionInRoot()
                        val rect = DeckRect(pos.x, pos.y, coords.size.width.toFloat(), coords.size.height.toFloat())
                        tileBoundsRef[0] = rect
                        if (selected) onSelectedFrame(rect.takeUnless { coords.boundsInRoot().isEmpty })
                        transition.retargetCard(tab.id, rect, g.corner)
                    }
                    .quickEdge(tab.isQuick, g.corner.dp, QuickTab.cardOutset)
                    .graphicsLayer {
                        shadowElevation = 6.dp.toPx()
                        shape = corner
                        clip = true
                    }
                    .background(floor)
                    .semantics {
                        contentDescription = "$title, ${shownHost(tab.url)}"
                        if (tab.isQuick) stateDescription = QuickTab.TAB
                        this.selected = selected
                    }
                    .combinedClickable(
                        onClickLabel = "Open",
                        onLongClickLabel = TabGroupWords.groupMenu,
                        onLongClick = {
                            if (!exiting) {
                                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                                menu = true
                            }
                        },
                    ) {
                        if (!exiting) {
                            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                            val rect = tileBoundsRef[0]
                            if (rect != null) onOpenTab(tab, rect, g.corner, 6f) else browser.showTab(tab.id)
                        }
                    },
            ) {
                val shown = picture
                if (shown != null) {
                    PagePicture(shown, Modifier.fillMaxSize())
                } else {
                    TabFace(tab, title, tone)
                }
                groupName?.let { GroupBadge(it, Modifier.align(Alignment.BottomStart)) }
                TabGroupMenu(menu, { menu = false }, browser, tab, groups, onNewGroup)
                Box(
                    Modifier
                        .fillMaxSize()
                        .border(if (selected) TabGridGeometry.SELECTED_EDGE.dp else 1.dp, if (selected) scheme.primary else scheme.outlineVariant, corner),
                )
            }
            Box(
                Modifier
                    .align(Alignment.TopEnd)
                    .offset(x = (-g.closeInset).dp, y = g.closeInset.dp)
                    .size(TabGridGeometry.HEADER.dp)
                    .clip(CircleShape)
                    .clickable(onClick = onClose)
                    .semantics { contentDescription = "Close Tab" },
                contentAlignment = Alignment.Center,
            ) {
                Box(Modifier.size(TabGridGeometry.CLOSE_PLATE.dp).clip(CircleShape).background(GlassInk.badge(LocalArdiaDarkTheme.current)), contentAlignment = Alignment.Center) {
                    Symbol(ArdiaSymbols.xmark, size = TabGridGeometry.CLOSE_GLYPH.dp, tint = scheme.onSurfaceVariant)
                }
            }
        }
    }
}

@Composable
private fun GridNewTab(g: TabGridGeometry, incognito: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val corner = Corners.of(g.corner.dp)
    Column(modifier.width(g.columnWidth.dp), verticalArrangement = Arrangement.spacedBy(TabGridGeometry.CELL_SPACING.dp)) {
        Spacer(Modifier.height(TabGridGeometry.HEADER.dp))
        Box(
            Modifier
                .size(g.columnWidth.dp, g.faceHeight.dp)
                .clip(corner)
                .background(scheme.surfaceContainerHigh)
                .border(1.dp, scheme.outlineVariant, corner)
                .searchAnchor(SearchOrigin.Deck)
                .clickable(onClick = onClick)
                .semantics { contentDescription = if (incognito) "New Incognito Tab" else "New Tab" },
            contentAlignment = Alignment.Center,
        ) {
            Symbol(ArdiaSymbols.plus, size = TabGridGeometry.NEW_TAB_GLYPH.dp, tint = scheme.onSurface)
        }
    }
}
