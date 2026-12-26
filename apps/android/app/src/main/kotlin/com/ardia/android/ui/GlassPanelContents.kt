package com.ardia.android.ui

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.browse.GroupSlot
import com.ardia.android.browse.LibrarySection
import com.ardia.android.browse.SearchOrigin
import com.ardia.android.browse.TabGroupLayout
import com.ardia.android.browse.selected
import com.ardia.android.browse.setTabGroupCollapsed
import com.ardia.android.theme.GlassInk
import com.ardia.android.theme.MaterialType
import com.ardia.browser.PageState
import com.ardia.design.ArdiaSymbols
import com.ardia.design.Corners
import com.ardia.design.LocalReduceMotion
import com.ardia.design.Radius
import com.ardia.mobile.Tab
import com.ardia.mobile.TabGroup

private val rowShape = Corners.of(Radius.card)

@Composable
internal fun GlassRowItem(
    state: GlassBarState,
    id: String,
    text: String,
    dark: Boolean,
    onPress: () -> Unit,
    chosen: Boolean = false,
    note: String? = null,
    danger: Boolean = false,
    trailing: (@Composable () -> Unit)? = null,
    leading: @Composable () -> Unit,
) {
    val run by rememberUpdatedState(onPress)
    DisposableEffect(id) { onDispose { state.rows.remove(id) } }
    val lit = chosen || state.hot == id
    Row(
        Modifier
            .fillMaxWidth()
            .heightIn(min = 50.dp)
            .onGloballyPositioned { state.rows[id] = GlassRow(it.rootRect()) { run() } }
            .clip(rowShape)
            .background(if (lit) GlassInk.well(dark) else Color.Transparent)
            .clickable(role = Role.Button, onClick = onPress)
            .semantics { if (chosen) selected = true }
            .padding(start = 11.dp, end = if (trailing != null) 0.dp else 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(13.dp),
    ) {
        Box(Modifier.size(32.dp), contentAlignment = Alignment.Center) { leading() }
        Text(text, Modifier.weight(1f), style = MaterialType.bodyLarge, color = if (danger) GlassInk.danger(dark) else GlassInk.ink(dark), maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (note != null) Text(note, style = MaterialType.bodyMedium, color = GlassInk.quietInk(dark), maxLines = 1)
        trailing?.invoke()
    }
}

@Composable
internal fun GlassHairline(dark: Boolean) {
    Box(Modifier.fillMaxWidth().padding(horizontal = 11.dp, vertical = 7.dp).height(1.dp).background(GlassInk.hairline(dark)))
}

@Composable
internal fun GlassHeader(text: String, dark: Boolean, note: String? = null, leading: @Composable () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(start = 11.dp, end = 11.dp, top = 6.dp, bottom = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        leading()
        Text(text, Modifier.weight(1f).semantics { heading() }, style = MaterialType.titleMedium, color = GlassInk.ink(dark), maxLines = 1, overflow = TextOverflow.Ellipsis)
        if (note != null) Text(note, style = MaterialType.bodyMedium, color = GlassInk.quietInk(dark))
    }
}

@Composable
internal fun ProfilesPanel(browser: Browser, state: GlassBarState, dark: Boolean) {
    val place = rememberBarPlace(browser)
    val still = LocalReduceMotion.current
    val at = place.profiles.indexOfFirst { it.id == place.profile.id }
    Column(Modifier.verticalScroll(rememberScrollState())) {
        place.profiles.forEachIndexed { index, profile ->
            GlassRowItem(
                state, "profile:${profile.id}", profile.name, dark,
                onPress = {
                    state.close()
                    if (index != at) profileTarget(browser, profile)?.let { state.goTo(browser, it, index > at, still, profileChange = true) }
                },
                chosen = index == at,
                note = if (profile.id == Incognito.ID) null else GlassBarWords.spaceCount(profile.spaces.size),
                trailing = if (profile.onPhone) ({
                    BarIconButton(ArdiaSymbols.ellipsis, "Edit ${profile.name}", { state.open(GlassPanel.EditProfile(profile, GlassPart.Spaces)) }, tint = GlassInk.quietInk(dark), size = Bar.fieldIcon, width = 40.dp)
                }) else null,
            ) { ProfileBadge(profile, 32.dp) }
        }
        if (browser.engine.separatesPrivatePages) {
            GlassHairline(dark)
            GlassRowItem(state, "profile:new", "New profile", dark, onPress = { state.open(GlassPanel.EditProfile(null, GlassPart.Spaces)) }) {
                Symbol(ArdiaSymbols.plus, tint = GlassInk.ink(dark))
            }
        }
    }
}

@Composable
internal fun SpacesPanel(browser: Browser, state: GlassBarState, dark: Boolean) {
    val place = rememberBarPlace(browser)
    val snapshot by browser.snapshot.collectAsState()
    val still = LocalReduceMotion.current
    val incognito = place.space.id == Incognito.ID
    val at = place.profile.spaces.indexOfFirst { it.id == place.space.id }
    Column(Modifier.verticalScroll(rememberScrollState())) {
        GlassHeader(place.profile.name, dark) { ProfileBadge(place.profile, 26.dp) }
        place.profile.spaces.forEachIndexed { index, space ->
            val count = remember(snapshot, space) { if (incognito) snapshot.privates.size else browser.spaces.tabsIn(setOf(space.id)).size }
            GlassRowItem(
                state, "space:${space.id}", space.name, dark,
                onPress = {
                    state.close()
                    if (index != at) state.goTo(browser, space, index > at, still, profileChange = false)
                },
                chosen = index == at,
                note = GlassBarWords.tabCount(count),
                trailing = if (space.onPhone) ({
                    BarIconButton(ArdiaSymbols.ellipsis, "Edit ${space.name}", { state.open(GlassPanel.EditSpace(space, GlassPart.Spaces)) }, tint = GlassInk.quietInk(dark), size = Bar.fieldIcon, width = 40.dp)
                }) else null,
            ) { SpaceMark(space, dark, 32.dp) }
        }
        if (!incognito) {
            GlassHairline(dark)
            GlassRowItem(state, "space:new", "New space", dark, onPress = { state.open(GlassPanel.EditSpace(null, GlassPart.Spaces)) }) {
                Symbol(ArdiaSymbols.plus, tint = GlassInk.ink(dark))
            }
        }
    }
}

@Composable
internal fun GlassAction(icon: ImageVector, label: String, dark: Boolean, modifier: Modifier, enabled: Boolean = true, flipped: Boolean = false, dot: Boolean = false, onPress: () -> Unit) {
    val ink = GlassInk.ink(dark).let { if (enabled) it else it.copy(alpha = 0.38f) }
    Column(
        modifier
            .height(62.dp)
            .clip(rowShape)
            .background(GlassInk.well(dark))
            .clickable(enabled = enabled, role = Role.Button, onClick = onPress)
            .semantics(mergeDescendants = true) { if (dot) stateDescription = UPDATE_DOT_WORDS },
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(3.dp, Alignment.CenterVertically),
    ) {
        Box {
            Symbol(icon, size = 22.dp, tint = ink, flipped = flipped)
            if (dot) NoticeDot(Modifier.align(Alignment.TopEnd), described = false)
        }
        Text(label, style = MaterialType.labelMedium, color = ink, maxLines = 1)
    }
}

@Composable
internal fun AddressPanel(browser: Browser, state: GlassBarState, dark: Boolean) {
    val context = LocalContext.current
    val anchors = LocalSearchAnchors.current
    val snapshot by browser.snapshot.collectAsState()
    val tab = snapshot.selected() ?: return
    val page = browser.shownPage.collectAsState().value?.takeIf { it.id == tab.id }
    val live = page?.state?.collectAsState()?.value ?: PageState(url = tab.url, title = tab.title)
    val url = live.url ?: tab.url
    val title = live.title.ifBlank { tab.title }.ifBlank { shownHost(url) }
    var field by remember { mutableStateOf(androidx.compose.ui.geometry.Rect.Zero) }
    Column {
        GlassHeader(title, dark) { Favicon(live.faviconUrl ?: tab.faviconUrl, url, 24.dp, isPrivate = tab.isPrivate) }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            GlassAction(ArdiaSymbols.chevronLeft, "Back", dark, Modifier.weight(1f), enabled = live.canGoBack) { state.close(); page?.goBack() }
            GlassAction(ArdiaSymbols.chevronRight, "Forward", dark, Modifier.weight(1f), enabled = live.canGoForward) { state.close(); page?.goForward() }
            if (live.isLoading) {
                GlassAction(ArdiaSymbols.xmark, "Stop", dark, Modifier.weight(1f)) { state.close(); page?.stop() }
            } else {
                GlassAction(ArdiaSymbols.arrowClockwise, "Reload", dark, Modifier.weight(1f)) { state.close(); page?.reload() }
            }
            GlassAction(ArdiaSymbols.squareAndArrowUp, "Share", dark, Modifier.weight(1f)) { state.close(); runCatching { shareLink(context, url, title) } }
            GlassAction(ArdiaSymbols.ellipsis, "More", dark, Modifier.weight(1f)) { state.close(); browser.openPageMenu() }
        }
        Row(
            Modifier
                .padding(top = 10.dp)
                .fillMaxWidth()
                .height(52.dp)
                .onGloballyPositioned { field = it.rootRect() }
                .clip(Corners.pill)
                .background(GlassInk.well(dark))
                .clickable(role = Role.Button) {
                    anchors.note(SearchOrigin.Page, field)
                    state.close()
                    browser.editAddress()
                }
                .semantics { contentDescription = "Edit Address" }
                .padding(horizontal = 16.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Symbol(ArdiaSymbols.magnifyingglass, size = Bar.fieldIcon, tint = GlassInk.quietInk(dark))
            Text(url.removePrefix("https://").removePrefix("www.").trimEnd('/'), style = MaterialType.bodyLarge, color = GlassInk.ink(dark), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

private sealed interface TabsCell {
    data class Card(val tab: Tab) : TabsCell
    data class Folder(val group: TabGroup) : TabsCell
}

private fun cellsOf(slots: List<GroupSlot>): List<TabsCell> {
    val loose = slots.filter { it.group == null }.map { TabsCell.Card(it.tab) }
    val foldered = slots.filter { it.group != null }.groupBy { it.group!! }.flatMap { (group, members) ->
        listOf(TabsCell.Folder(group)) + if (group.collapsed) emptyList() else members.map { TabsCell.Card(it.tab) }
    }
    return loose + foldered
}

@Composable
internal fun TabsPanel(browser: Browser, state: GlassBarState, dark: Boolean) {
    val snapshot by browser.snapshot.collectAsState()
    val groups by browser.store.groups.collectAsState()
    LaunchedEffect(browser) { browser.pictureShownTab() }
    val place = rememberBarPlace(browser)
    val incognito = place.space.id == Incognito.ID
    val tabs = remember(snapshot, incognito, groups) { browser.swipeLine(incognito) }
    val cells = remember(tabs, groups) { cellsOf(TabGroupLayout.arranged(tabs, groups)) }
    val sync = syncStateOf(rememberAndroidSync())
    val pins = remember(sync, place.space) { syncedView(sync)?.profiles?.firstOrNull { it.syncId == place.space.id }?.pinned?.tiles.orEmpty().take(4) }
    val grid = rememberLazyGridState(initialFirstVisibleItemIndex = cells.indexOfFirst { it is TabsCell.Card && it.tab.id == snapshot.selectedId }.coerceAtLeast(0))
    Column {
        if (pins.isNotEmpty()) {
            Row(Modifier.fillMaxWidth().padding(bottom = 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                pins.forEach { tile ->
                    Box(
                        Modifier
                            .weight(1f)
                            .height(48.dp)
                            .clip(rowShape)
                            .background(GlassInk.well(dark))
                            .clickable(role = Role.Button) {
                                state.close()
                                if (!openSynced(browser, tile.tab.url, tile.tab.title, place.space.id, tile.tab.key)) browser.notice("This link can’t open here")
                            }
                            .semantics { contentDescription = tile.tab.title },
                        contentAlignment = Alignment.Center,
                    ) { Favicon(tile.tab.icon?.takeIf(::isWebUrl), tile.tab.url, 24.dp) }
                }
                repeat(4 - pins.size) { Spacer(Modifier.weight(1f)) }
            }
        }
        GlassHeader(place.space.name, dark, GlassBarWords.tabCount(tabs.size)) { SpaceMark(place.space, dark, 26.dp) }
        if (cells.isEmpty()) {
            Text("Tabs you open in ${place.space.name} appear here.", Modifier.padding(horizontal = 11.dp, vertical = 18.dp), style = MaterialType.bodyMedium, color = GlassInk.quietInk(dark))
        }
        LazyVerticalGrid(
            GridCells.Fixed(2),
            Modifier.weight(1f, fill = false).fillMaxWidth().clip(rowShape),
            state = grid,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            items(
                cells,
                key = { if (it is TabsCell.Card) "tab:${it.tab.id}" else "folder:${(it as TabsCell.Folder).group.id}" },
                span = { GridItemSpan(if (it is TabsCell.Folder) maxLineSpan else 1) },
            ) { cell ->
                when (cell) {
                    is TabsCell.Card -> TabCard(browser, cell.tab, cell.tab.id == snapshot.selectedId, dark, Modifier.animateItem()) {
                        state.close()
                        browser.showTab(cell.tab.id)
                    }
                    is TabsCell.Folder -> GlassRowItem(
                        state, "folder:${cell.group.id}", cell.group.name, dark,
                        onPress = { browser.setTabGroupCollapsed(cell.group.id, !cell.group.collapsed) },
                        note = GlassBarWords.tabCount(cell.group.tabIds.count { id -> tabs.any { it.id == id } }),
                    ) { Symbol(if (cell.group.collapsed) ArdiaSymbols.folderFill else ArdiaSymbols.chevronDown, size = 22.dp, tint = GlassInk.ink(dark)) }
                }
            }
        }
        Row(Modifier.fillMaxWidth().padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            GlassAction(ArdiaSymbols.squareStack, "Tab deck", dark, Modifier.weight(1f)) { state.close(); browser.showDeck() }
            GlassAction(ArdiaSymbols.clockArrowCirclepath, "Library", dark, Modifier.weight(1f)) { state.close(); browser.openLibrary(LibrarySection.History) }
            GlassAction(ArdiaSymbols.gearshape, "Settings", dark, Modifier.weight(1f), dot = rememberUpdateDot()) { state.close(); browser.openSettings() }
        }
    }
}

@Composable
private fun TabCard(browser: Browser, tab: Tab, current: Boolean, dark: Boolean, modifier: Modifier, onOpen: () -> Unit) {
    val revision by browser.pictures.revision.collectAsState()
    var picture by remember(tab.id) { mutableStateOf<ImageBitmap?>(browser.pictures.cached(tab.id)) }
    LaunchedEffect(tab.id, tab.snapshotFile, revision) { picture = browser.pictures.load(tab.id, tab.snapshotFile) ?: picture }
    val title = tab.title.ifBlank { shownHost(tab.url).ifBlank { "Untitled Tab" } }
    Column(modifier) {
        Box(
            Modifier
                .fillMaxWidth()
                .height(112.dp)
                .clip(rowShape)
                .background(GlassInk.well(dark))
                .then(if (current) Modifier.border(2.5.dp, GlassInk.ink(dark), rowShape) else Modifier)
                .clickable(role = Role.Button, onClick = onOpen)
                .semantics {
                    contentDescription = title
                    if (current) stateDescription = "Current tab"
                },
        ) {
            val shown = picture
            if (shown != null) {
                Image(shown, null, Modifier.fillMaxSize().padding(if (current) 2.dp else 0.dp).clip(rowShape), alignment = Alignment.TopCenter, contentScale = ContentScale.Crop)
            } else {
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { Favicon(tab.faviconUrl, tab.url, 32.dp, isPrivate = tab.isPrivate) }
            }
        }
        Row(Modifier.fillMaxWidth().height(40.dp).padding(start = 3.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(7.dp)) {
            Favicon(tab.faviconUrl, tab.url, 18.dp, isPrivate = tab.isPrivate)
            Text(title, Modifier.weight(1f), style = MaterialType.bodyMedium, color = GlassInk.ink(dark), maxLines = 1, overflow = TextOverflow.Ellipsis)
            BarIconButton(ArdiaSymbols.xmark, "Close $title", { browser.closeTab(tab.id) }, tint = GlassInk.quietInk(dark), size = 18.dp, width = 40.dp)
        }
    }
}

@Composable
internal fun CreatePanel(browser: Browser, state: GlassBarState, dark: Boolean) {
    val snapshot by browser.snapshot.collectAsState()
    val incognito by browser.incognito.collectAsState()
    val anchors = LocalSearchAnchors.current
    val still = LocalReduceMotion.current
    val separate = browser.engine.separatesPrivatePages
    val tab = snapshot.selected()?.takeIf { !it.isPrivate && !incognito }
    fun search(open: () -> Unit) {
        val plus = state.frames[GlassPart.Plus]
        if (plus != null) SearchOrigin.entries.forEach { anchors.note(it, plus) }
        state.close()
        open()
    }
    @Composable
    fun row(id: String, icon: ImageVector, text: String, onPress: () -> Unit) =
        GlassRowItem(state, "create:$id", text, dark, onPress) { Symbol(icon, size = 22.dp, tint = GlassInk.ink(dark)) }
    Column {
        if (separate) row("profile", SpaceIcons.person, "New profile") { state.open(GlassPanel.EditProfile(null, GlassPart.Plus)) }
        if (!incognito) row("space", ArdiaSymbols.squareOnSquareDashed, "New space") { state.open(GlassPanel.EditSpace(null, GlassPart.Plus)) }
        if (tab != null) row("folder", ArdiaSymbols.folderFill, "New folder") { state.open(GlassPanel.NewFolder(tab.id)) }
        if (snapshot.canReopen && !incognito) row("reopen", ArdiaSymbols.arrowUturnBackward, "Reopen closed tab") { state.close(); browser.reopenLastClosed() }
        if (separate) {
            row("incognito", ArdiaSymbols.eyes, "New incognito tab") {
                if (!incognito) state.goTo(browser, Incognito.space, down = true, still = still, profileChange = true)
                search(browser::newIncognitoTab)
            }
        }
        row("tab", ArdiaSymbols.plus, "New tab") {
            if (incognito) state.goTo(browser, browser.spaces.current, down = false, still = still, profileChange = true)
            search(browser::newRegularTab)
        }
    }
}

