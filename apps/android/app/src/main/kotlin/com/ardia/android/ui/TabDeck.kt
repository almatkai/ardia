package com.ardia.android.ui

import com.ardia.android.glass.glassFade
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.imeAnimationTarget
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import com.ardia.android.browse.Browser
import com.ardia.android.browse.StackOrder
import com.ardia.android.browse.SwipeLine
import com.ardia.android.browse.TabGroupLayout
import com.ardia.android.browse.restoreClosedTabs
import com.ardia.android.glass.GlassDialog
import com.ardia.android.glass.GlassNotices
import com.ardia.android.glass.GlassTextButton
import com.ardia.android.glass.GlassTheme
import com.ardia.android.glass.LocalGlassBackdrop
import com.ardia.android.glass.glassSource
import com.ardia.design.LocalReduceMotion
import com.ardia.mobile.SettingKey
import com.ardia.mobile.SettingValue
import com.ardia.mobile.Tab
import kotlinx.coroutines.launch

internal class DeckVisits {
    private var wasLeaving = true
    private var count = 0

    fun current(leaving: Boolean): Int {
        if (wasLeaving && !leaving) count += 1
        wasLeaving = leaving
        return count
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun TabDeck(
    browser: Browser,
    exiting: Boolean,
    overlayVisible: Boolean,
    playerRoom: Dp,
    transition: DeckTransitionController,
    onOpenTab: (Tab, DeckRect, Float, Float) -> Unit,
) {
    val incognito by browser.incognito.collectAsState()
    val snapshot by browser.snapshot.collectAsState()
    val values by browser.store.settingValues.collectAsState()
    val grid = (values[SettingKey.DECK_GRID] as? SettingValue.Bool)?.v1 == true
    val pictureRevision by browser.pictures.revision.collectAsState()
    var query by remember(incognito) { mutableStateOf("") }
    val visits = remember { DeckVisits() }
    val visit = visits.current(leaving = exiting)
    val stackOrders = remember { mapOf(false to StackOrder(), true to StackOrder()) }
    val allGroups by browser.store.groups.collectAsState()
    val byPlace = grid || SwipeLine.staysInPlace(values)
    var lastDeck by remember { mutableStateOf<Pair<List<Tab>, String?>?>(null) }
    val (all, selectedId) = if (exiting && lastDeck != null) {
        requireNotNull(lastDeck)
    } else {
        val current = remember(snapshot, incognito, byPlace, visit, allGroups) {
            val live = browser.visibleTabs(incognito)
            (if (byPlace) live else stackOrders.getValue(incognito).arrange(visit, live, allGroups)) to snapshot.selectedId
        }
        SideEffect { lastDeck = current }
        current
    }
    var naming by remember { mutableStateOf<GroupNaming?>(null) }
    var confirming by remember(incognito) { mutableStateOf(false) }
    val backEnabled = !exiting && !overlayVisible && naming == null
    val ordered = remember(all, byPlace) { if (byPlace) all.sortedBy { it.position } else all }
    val groups = remember(ordered, allGroups) { TabGroupLayout.scoped(allGroups, ordered.map { it.id }) }
    val slots = remember(ordered, groups, query, byPlace) { TabGroupLayout.deck(ordered, groups, query, atLastMember = !byPlace) }
    val tabs = remember(slots) { slots.map { it.tab } }
    val groupNames = remember(slots) { slots.mapNotNull { slot -> slot.group?.let { slot.tab.id to it.name } }.toMap() }
    val onNewGroup: (Tab) -> Unit = remember { { naming = GroupNaming.creating(it) } }
    val active = transition.active
    val progress = transition.currentProgress()
    val chromeAlpha = when (active?.phase) {
        DeckTransitionPhase.EnteringDeck, DeckTransitionPhase.OpeningTab -> active.pose.chromeAlpha(progress)
        DeckTransitionPhase.SettlingTab -> 0f
        null -> 1f
    }
    val cardsAlpha = when (active?.phase) {
        DeckTransitionPhase.EnteringDeck -> active.pose.backdropAlpha(progress)
        DeckTransitionPhase.OpeningTab -> 0.4f + 0.6f * progress.coerceIn(0f, 1f)
        DeckTransitionPhase.SettlingTab -> 0f
        null -> 1f
    }
    val density = LocalDensity.current
    val reduceMotion = LocalReduceMotion.current
    val scope = rememberCoroutineScope()
    val notices = remember { SnackbarHostState() }
    val status = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val navigation = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    val keyboard = WindowInsets.imeAnimationTarget.asPaddingValues().calculateBottomPadding()
    val selected = tabs.indexOfFirst { it.id == selectedId }.takeIf { it >= 0 } ?: tabs.lastIndex.coerceAtLeast(0)
    val scroll = remember(incognito) { Animatable(selected.toFloat()) }
    val sweep = remember { Animatable(0f) }
    LaunchedEffect(visit) { scroll.snapTo(selected.toFloat()) }
    val nextAfter: (Tab) -> String? = { closing ->
        if (byPlace) null else (tabs.lastOrNull { it.id != closing.id } ?: all.lastOrNull { it.id != closing.id })?.id
    }
    val shift = key(incognito) { rememberDeckShift(remember(tabs) { tabs.map { it.id } }, scroll, selected, reduceMotion) }
    val hand = remember(scroll, shift, sweep) { DeckHand(scroll, shift, sweep) }
    val closeAll: () -> Unit = {
        scope.launch {
            val ids = ordered.map { it.id }
            if (!reduceMotion && !grid) sweep.animateTo(1f, tween(260, easing = EmphasizedAccelerate))
            query = ""
            browser.closeAll()
            sweep.snapTo(0f)
            if (incognito) return@launch
            notices.currentSnackbarData?.dismiss()
            val result = notices.showSnackbar(DeckMenuWords.closed(ids.size), DeckMenuWords.undo, duration = SnackbarDuration.Long)
            if (result == SnackbarResult.ActionPerformed) browser.restoreClosedTabs(ids)
        }
    }
    val flying = active?.takeUnless { it.phase == DeckTransitionPhase.SettlingTab }
    GlassTheme {
        BoxWithConstraints(Modifier.fillMaxSize()) {
            val geometry = with(density) { DeckGeometry.on(maxWidth.toPx(), maxHeight.toPx(), status.toPx(), navigation.toPx(), playerRoom.toPx(), density.density) }
            val gridGeometry = remember(maxWidth, maxHeight, status) { TabGridGeometry.of(maxWidth.value, maxHeight.value, status.value) }
            Box(Modifier.fillMaxSize().glassSource(LocalGlassBackdrop.current)) {
                DeckBackdrop(browser, tabs, incognito, { scroll.value }, pictureRevision)
                Box(Modifier.fillMaxSize().graphicsLayer { alpha = cardsAlpha }) {
                    if (tabs.isEmpty()) {
                        DeckEmpty(
                            searching = query.isNotBlank(),
                            hasGroups = groups.isNotEmpty(),
                            incognito = incognito,
                            onArchive = browser::openArchive,
                            modifier = Modifier.align(Alignment.Center).padding(horizontal = 24.dp),
                        )
                    } else if (grid) {
                        TabGrid(
                            browser = browser,
                            tabs = tabs,
                            g = gridGeometry,
                            selectedId = selectedId,
                            hiddenTabId = transition.hiddenTabId,
                            exiting = exiting,
                            backEnabled = backEnabled,
                            transition = transition,
                            onOpenTab = onOpenTab,
                            pictureRevision = pictureRevision,
                            incognito = incognito,
                            top = status + DeckGeometry.TOP.dp,
                            bottom = maxOf(navigation + Bar.inset + Bar.height + 16.dp + playerRoom, keyboard + 16.dp),
                            groups = groups,
                            groupNames = groupNames,
                            onNewGroup = onNewGroup,
                        )
                    } else {
                        DeckCards(browser, tabs, geometry, hand, transition.hiddenTabId, exiting, backEnabled, onOpenTab, pictureRevision, groups, groupNames, onNewGroup, nextAfter)
                        DeckIcons(tabs, geometry, hand, Modifier.glassFade { chromeAlpha }) { index ->
                            if (!exiting) onOpenTab(tabs[index], DeckRect(geometry.focusLeading, geometry.cardTop, geometry.cardWidth, geometry.cardHeight), DeckGeometry.CORNER, 10f)
                        }
                    }
                }
                if (flying != null) {
                    DeckFlyingCard(
                        browser = browser,
                        transition = flying,
                        progress = progress,
                        statusBarHeightPx = WindowInsets.statusBars.getTop(density).toFloat(),
                        pictureRevision = pictureRevision,
                    )
                }
            }
            Box(Modifier.fillMaxSize().glassFade { chromeAlpha }) {
                DeckTopBar(browser, incognito, groups, ordered.map { it.id }, notices, query, { query = it }, searchable = !exiting && !overlayVisible) { group -> naming = GroupNaming.Rename(group.id, group.name) }
                GlassNotices(notices, Modifier.align(Alignment.BottomCenter).padding(bottom = navigation + playerRoom + if (grid) Bar.height + 18.dp else (DeckGeometry.CONTROLS + DeckGeometry.CONTROLS_GAP * 2 + DeckGeometry.RAIL).dp))
            }
            val controlsAlpha = if (flying == null) 1f else progress.coerceIn(0f, 1f)
            BarPlace {
                if (flying != null) {
                    DeckTransitionPageBar(
                        browser = browser,
                        tab = flying.tab,
                        modifier = if (exiting) Modifier.zIndex(1f).glassFade { 1f - controlsAlpha } else Modifier.clearAndSetSemantics {},
                    )
                }
                DeckControls(
                    browser = browser,
                    incognito = incognito,
                    closable = ordered.isNotEmpty() && !exiting,
                    privateCount = snapshot.privates.size,
                    canReopen = snapshot.canReopen,
                    onCloseAll = { if (incognito) confirming = true else closeAll() },
                    modifier = if (exiting) Modifier.clearAndSetSemantics {} else Modifier.glassFade { controlsAlpha },
                )
            }
        }
    }
    if (confirming) {
        GlassDialog(
            onDismissRequest = { confirming = false },
            confirmButton = { GlassTextButton(onClick = { confirming = false; closeAll() }, danger = true) { Text(DeckMenuWords.closeAll) } },
            dismissButton = { GlassTextButton(onClick = { confirming = false }) { Text("Cancel") } },
            title = { Text(DeckMenuWords.closeIncognito(ordered.size)) },
            text = { Text(DeckMenuWords.incognitoGone) },
        )
    }
    naming?.let { GroupNameDialog(browser, it) { naming = null } }
}
