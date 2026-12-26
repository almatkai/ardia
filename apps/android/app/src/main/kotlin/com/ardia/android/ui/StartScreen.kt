package com.ardia.android.ui

import com.ardia.android.theme.GlassInk
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import com.ardia.android.browse.Browser
import com.ardia.android.glass.LocalGlassBackdrop
import com.ardia.android.glass.glassSource
import com.ardia.android.theme.LocalAppDark
import com.ardia.android.theme.LocalBarLook
import com.ardia.android.theme.LocalShownTheme
import com.ardia.design.LocalProfileLook
import com.ardia.design.LocalReduceMotion
import com.ardia.design.LookRgb
import com.ardia.design.ProfileLook
import com.ardia.design.Spacing
import com.ardia.mobile.SettingKey
import com.ardia.mobile.SettingValue
import com.ardia.mobile.StoredTheme
import com.ardia.mobile.ViewProfile
import com.ardia.mobile.spaceTheme
import kotlinx.coroutines.launch

@Composable
fun StartScreen(browser: Browser, searchProgress: State<Float>) {
    val incognito by browser.incognito.collectAsState()
    val snapshot by browser.snapshot.collectAsState()
    val search by browser.search.collectAsState()
    val values by browser.store.settingValues.collectAsState()
    val everySpace = rememberShownSpaces(browser)
    val shownSpace = shownAmong(everySpace, snapshot.spaces.current)
    val spaces = remember(everySpace, shownSpace?.loginsOwner) { everySpace.filter { it.loginsOwner == shownSpace?.loginsOwner } }
    val colorChoice = (values[SettingKey.COLOR] as? SettingValue.Text)?.v1
    val appLook = LocalProfileLook.current
    val dark = LocalAppDark.current
    val scheme = MaterialTheme.colorScheme
    val shownTheme = LocalShownTheme.current
    val startStore = rememberStartPreferences()
    val startPreferences by startStore.current.collectAsState()
    val backdropLook = remember(startPreferences.backdropPreset) { startPreferences.backdropPreset?.let(ProfileLook::of) }
    val spaceThemes = remember(spaces, dark) { spaces.associate { space -> space.syncId to space.theme?.let { spaceTheme(it, dark) } } }
    val themeOf = { space: ViewProfile? ->
        when {
            incognito || backdropLook != null -> null
            colorChoice != null || space == null -> shownTheme
            else -> spaceThemes[space.syncId]
        }
    }
    val useBackdrop = !incognito && backdropLook != null
    val soft = !incognito && !useBackdrop
    val gradientOf = { look: ProfileLook, theme: StoredTheme? ->
        when {
            useBackdrop -> startGradient(look, dark, false)
            theme != null -> theme.backdrop.mapNotNull { LookRgb.parse(it)?.color }.let { if (it.size == 1) it + it else it }.ifEmpty { startGradient(look, dark, incognito) }
            else -> startGradient(look, dark, incognito)
        }
    }
    val reduceMotion = LocalReduceMotion.current
    val searching = search != null
    val tabCount = remember(snapshot, incognito) { browser.swipeLine(incognito).size }
    var spacesOpen by rememberSaveable { mutableStateOf(false) }
    var customizing by rememberSaveable { mutableStateOf(false) }
    var airTrafficOpen by rememberSaveable { mutableStateOf(false) }
    val spacesRequested by browser.syncedSpacesRequested.collectAsState()
    val showsOwnScreen = spacesRequested || spacesOpen || airTrafficOpen || customizing
    StartHomeEffect(browser, startPreferences, active = !incognito && !searching && !showsOwnScreen)
    DisposableEffect(browser, showsOwnScreen) {
        browser.startShowsOwnScreen = showsOwnScreen
        onDispose { browser.startShowsOwnScreen = false }
    }
    LaunchedEffect(spacesRequested) {
        if (spacesRequested) {
            spacesOpen = true
            browser.consumeSpacesRequest()
        }
    }
    val lookOf = { space: ViewProfile? -> backdropLook ?: space?.let { spaceLook(colorChoice, it) } ?: appLook }
    BoxWithConstraints(Modifier.fillMaxSize().testTag("startPage")) {
        val navigationInset = WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
        val barTop = maxHeight - navigationInset - Bar.inset - Bar.height
        val paged = spaces.size > 1
        val pager = key(shownSpace?.loginsOwner) { rememberPagerState(initialPage = spaces.indexOfFirst { it.syncId == shownSpace?.syncId }.coerceAtLeast(0)) { spaces.size } }
        val currentSpace = if (paged) spaces.getOrNull(pager.currentPage) else shownSpace
        val stops = gradientOf(lookOf(currentSpace), themeOf(currentSpace))
        val ground: @Composable (ViewProfile?) -> Unit = { space ->
            if (soft) {
                ClassicDeckBackdrop(lookOf(space), dark, themeOf(space), Modifier.fillMaxSize())
            } else {
                StartGradient(gradientOf(lookOf(space), themeOf(space)), Modifier.fillMaxSize())
            }
        }
        Box(Modifier.fillMaxSize().glassSource(LocalGlassBackdrop.current)) {
            if (paged) {
                key(pager) { SpacePager(browser, spaces, shownSpace, pager, searching) { ground(it) } }
            } else {
                ground(currentSpace)
            }
        }
        val plate = if (soft) GlassInk.plate(dark) else startPlate(stops, dark, incognito)
        val ink = if (soft) GlassInk.ink(dark) else startInk(dark, incognito)
        val obscured = searching || spacesOpen || airTrafficOpen
        val shelfMax = maxHeight * SHELF_SHARE
        Column(
            Modifier
                .fillMaxWidth()
                .height(barTop)
                .hiddenWhile(obscured)
                .graphicsLayer {
                    alpha = 1f - searchProgress.value
                    val scale = if (reduceMotion) 1f else StartLayout.CONTENT_SCALE + (1f - StartLayout.CONTENT_SCALE) * alpha
                    scaleX = scale
                    scaleY = scale
                },
        ) {
            Box(Modifier.fillMaxWidth().weight(1f), contentAlignment = Alignment.Center) {
                StartMark(
                    incognito = incognito,
                    ink = ink,
                    reduceMotion = reduceMotion,
                    enabled = !obscured,
                    onOpen = browser::newTab,
                )
            }
            if (!incognito) StartShelf(browser, startPreferences, shownSpace, plate, ink, Modifier.fillMaxWidth().heightIn(max = shelfMax).padding(bottom = Spacing.page))
        }
        if (!incognito) {
            StartCustomizeButton(
                plate,
                ink,
                Modifier.align(Alignment.TopEnd).windowInsetsPadding(WindowInsets.statusBars).padding(Spacing.page).hiddenWhile(obscured).graphicsLayer { alpha = 1f - searchProgress.value },
            ) { if (!obscured) customizing = true }
        }
        MaterialTheme(colorScheme = LocalBarLook.current.scheme ?: scheme) {
            BarPlace(Modifier.hiddenWhile(obscured).graphicsLayer { alpha = 1f - searchProgress.value }) {
                GlassBar(browser, model = null, tabCount = tabCount, pager = null)
            }
        }
        BrowserOverlay(visible = spacesOpen) {
            SyncedSpacesScreen(browser) { spacesOpen = false }
        }
        if (customizing) StartCustomizeSheet(startStore, onAirTraffic = { customizing = false; airTrafficOpen = true }) { customizing = false }
        BrowserOverlay(visible = airTrafficOpen) {
            AirTrafficPane(browser) { airTrafficOpen = false }
        }
    }
}

@Composable
private fun SpacePager(
    browser: Browser,
    spaces: List<ViewProfile>,
    shownSpace: ViewProfile?,
    pager: PagerState,
    searching: Boolean,
    ground: @Composable (ViewProfile) -> Unit,
) {
    val haptics = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    val shownIndex = spaces.indexOfFirst { it.syncId == shownSpace?.syncId }.coerceAtLeast(0)
    val currentSpaces by rememberUpdatedState(spaces)
    val currentShown by rememberUpdatedState(shownSpace?.syncId)
    LaunchedEffect(shownIndex, spaces.size) {
        if (!pager.isScrollInProgress && pager.currentPage != shownIndex) pager.scrollToPage(shownIndex)
    }
    LaunchedEffect(pager) {
        snapshotFlow { pager.settledPage }.collect { page ->
            val space = currentSpaces.getOrNull(page) ?: return@collect
            if (space.syncId == currentShown) return@collect
            haptics.performHapticFeedback(HapticFeedbackType.SegmentTick)
            browser.spaces.enter(space.syncId)
        }
    }
    val index = pager.currentPage.coerceIn(0, spaces.lastIndex)
    fun step(by: Int): Boolean {
        val to = index + by
        if (to !in spaces.indices) return false
        scope.launch { pager.animateScrollToPage(to) }
        return true
    }
    HorizontalPager(
        state = pager,
        modifier = Modifier
            .fillMaxSize()
            .semantics {
                contentDescription = "Space ${index + 1} of ${spaces.size}"
                stateDescription = spaces.getOrNull(index)?.name.orEmpty()
                customActions = listOf(
                    CustomAccessibilityAction("Next Space") { step(1) },
                    CustomAccessibilityAction("Previous Space") { step(-1) },
                )
            },
        key = { spaces[it].syncId },
        userScrollEnabled = !searching,
        beyondViewportPageCount = 1,
    ) { page ->
        ground(spaces[page])
    }
}

@Composable
private fun StartGradient(stops: List<Color>, modifier: Modifier) {
    Box(
        modifier.drawWithCache {
            val brush = startGradientBrush(stops, size)
            onDrawBehind { drawRect(brush) }
        },
    )
}

private const val SHELF_SHARE = 0.55f

private fun Modifier.hiddenWhile(hidden: Boolean): Modifier = if (hidden) clearAndSetSemantics { } else this

private fun spaceLook(colorChoice: String?, space: ViewProfile): ProfileLook =
    ProfileLook.forApp(colorChoice, syncEnabled = true, profileColor = space.color, profileThemeColors = space.theme?.colors.orEmpty(), profileDarkThemeColors = space.theme?.darkColors)
