package com.ardia.android.ui

import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.semantics.heading
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.browse.LibrarySection
import com.ardia.android.browse.TabGroupWords
import com.ardia.android.browse.tidyTabs
import com.ardia.android.browse.undoTidy
import com.ardia.android.browse.closeDuplicateTabs
import com.ardia.android.browse.duplicateTabIds
import com.ardia.android.browse.recentlyClosedTabs
import com.ardia.android.browse.reopenClosedTab
import com.ardia.android.browse.restoreClosedTabs
import com.ardia.android.theme.MaterialType
import com.ardia.design.ArdiaSymbols
import com.ardia.mobile.Tab
import com.ardia.mobile.TabGroup
import kotlinx.coroutines.launch
import com.ardia.android.glass.GlassTextButton
import com.ardia.android.glass.GlassSheet

object DeckMenuWords {
    const val recentlyClosed = "Recently Closed Tabs"
    const val nothingClosed = "Tabs you close appear here."
    const val undo = "Undo"
    const val search = "Search Tabs"
    const val closeTab = "Close Tab"
    const val closeAll = "Close All Tabs"
    const val closeIncognitoTabs = "Close Incognito Tabs"
    const val showIncognito = "Show Incognito Tabs"
    const val showRegular = "Show Regular Tabs"
    const val incognitoGone = "Incognito tabs can’t be reopened."

    fun title(count: Int, incognito: Boolean): String = if (incognito) "Incognito" else if (count == 0) "Tabs" else if (count == 1) "1 Tab" else "$count Tabs"

    fun closed(count: Int): String = if (count == 1) "Closed 1 tab" else "Closed $count tabs"

    fun closeIncognito(count: Int): String = if (count == 1) "Close 1 incognito tab?" else "Close $count incognito tabs?"

    fun closeDuplicates(count: Int): String = "Close Duplicate Tabs ($count)"

    fun closedDuplicates(count: Int): String = if (count == 1) "Closed 1 duplicate tab" else "Closed $count duplicate tabs"
}

@Composable
internal fun DeckTopBar(
    browser: Browser,
    incognito: Boolean,
    groups: List<TabGroup>,
    tabIds: List<String>,
    undo: SnackbarHostState,
    query: String,
    onQuery: (String) -> Unit,
    searching: Boolean,
    onEndSearch: () -> Unit,
    searchable: Boolean,
    onCloseAll: () -> Unit,
    onRenameGroup: (TabGroup) -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val scope = rememberCoroutineScope()
    val snapshot by browser.snapshot.collectAsState()
    var menu by remember { mutableStateOf(false) }
    var closedSheet by remember { mutableStateOf(false) }
    var groupsSheet by remember { mutableStateOf(false) }
    BackHandler(enabled = searching && searchable, onBack = onEndSearch)
    LaunchedEffect(groups.isEmpty()) { if (groups.isEmpty()) groupsSheet = false }
    val duplicates = remember(snapshot, menu) { if (menu && !incognito) browser.duplicateTabIds().size else 0 }
    Row(
        Modifier
            .fillMaxWidth()
            .windowInsetsPadding(WindowInsets.statusBars)
            .height(DeckGeometry.TOP.dp)
            .padding(horizontal = Bar.edge),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        if (searching) {
            GlassSearch(query, onQuery, DeckMenuWords.search, onEndSearch)
        } else {
            Text(
                DeckMenuWords.title(tabIds.size, incognito),
                modifier = Modifier.weight(1f).padding(start = 4.dp).semantics { heading() },
                style = MaterialType.titleLarge,
                fontWeight = FontWeight.SemiBold,
                color = scheme.onSurface,
                maxLines = 1,
            )
        }
        GlassCluster {
            Box {
                BarIconButton(ArdiaSymbols.ellipsis, "More", { menu = true }, modifier = Modifier.graphicsLayer { rotationZ = 90f }, tint = scheme.onSurface, width = 44.dp, size = 22.dp)
                ExpressiveMenu(expanded = menu, onDismissRequest = { menu = false }) {
                    if (tabIds.size > 1) {
                        menuItem(text = { Text(TabGroupWords.tidyTabs) }, leadingIcon = { Symbol(ArdiaSymbols.sparkles) }, onClick = {
                            menu = false
                            val grouped = browser.tidyTabs(tabIds)
                            scope.launch {
                                undo.currentSnackbarData?.dismiss()
                                if (grouped == null) {
                                    undo.showSnackbar(TabGroupWords.tidyFailed)
                                } else if (grouped.isEmpty()) {
                                    undo.showSnackbar(TabGroupWords.nothingToTidy)
                                } else {
                                    val result = undo.showSnackbar(TabGroupWords.grouped(grouped.size), DeckMenuWords.undo, duration = SnackbarDuration.Long)
                                    if (result == SnackbarResult.ActionPerformed) browser.undoTidy(grouped)
                                }
                            }
                        })
                    }
                    if (groups.isNotEmpty()) {
                        menuItem(text = { Text(TabGroupWords.tabGroups) }, leadingIcon = { Symbol(ArdiaSymbols.squareStack) }, onClick = { menu = false; groupsSheet = true })
                    }
                    if (tabIds.size > 1 || groups.isNotEmpty()) nextGroup()
                    if (!incognito) {
                        menuItem(text = { Text(DeckMenuWords.recentlyClosed) }, leadingIcon = { Symbol(ArdiaSymbols.arrowUturnBackward) }, onClick = { menu = false; closedSheet = true })
                        if (duplicates > 0) {
                            menuItem(text = { Text(DeckMenuWords.closeDuplicates(duplicates)) }, leadingIcon = { Symbol(ArdiaSymbols.squareOnSquare) }, onClick = {
                                menu = false
                                val closed = browser.closeDuplicateTabs()
                                if (closed.isNotEmpty()) {
                                    scope.launch {
                                        undo.currentSnackbarData?.dismiss()
                                        val result = undo.showSnackbar(DeckMenuWords.closedDuplicates(closed.size), DeckMenuWords.undo, duration = SnackbarDuration.Long)
                                        if (result == SnackbarResult.ActionPerformed) browser.restoreClosedTabs(closed)
                                    }
                                }
                            })
                        }
                        nextGroup()
                    }
                    menuItem(text = { Text("Archive") }, leadingIcon = { Symbol(ArdiaSymbols.archivebox) }, onClick = { menu = false; browser.openArchive() })
                    nextGroup()
                    menuItem(text = { Text("History") }, leadingIcon = { Symbol(ArdiaSymbols.clockArrowCirclepath) }, onClick = { menu = false; browser.openLibrary(LibrarySection.History) })
                    menuItem(text = { Text("Bookmarks") }, leadingIcon = { Symbol(ArdiaSymbols.folderFill) }, onClick = { menu = false; browser.openLibrary(LibrarySection.Bookmarks) })
                    menuItem(text = { Text("Downloads") }, leadingIcon = { Symbol(ArdiaSymbols.arrowDownCircleFill) }, onClick = { menu = false; browser.openLibrary(LibrarySection.Downloads) })
                    nextGroup()
                    menuItem(text = { Text("Settings") }, leadingIcon = { Symbol(ArdiaSymbols.gearshape) }, onClick = { menu = false; browser.openSettings() })
                    val privateCount = snapshot.privates.size
                    if (!browser.engine.separatesPrivatePages || !incognito && privateCount > 0) nextGroup()
                    if (!browser.engine.separatesPrivatePages) {
                        menuItem(text = { Text(if (incognito) DeckMenuWords.showRegular else DeckMenuWords.showIncognito) }, leadingIcon = { Symbol(ArdiaSymbols.eyes) }, onClick = { menu = false; browser.toggleDeckIncognito() })
                    }
                    if (!incognito && privateCount > 0) {
                        menuItem(text = { Text(DeckMenuWords.closeIncognitoTabs, color = scheme.error) }, leadingIcon = { Symbol(ArdiaSymbols.xmark, tint = scheme.error) }, onClick = { menu = false; browser.closeIncognito() })
                    }
                    if (tabIds.isNotEmpty()) {
                        nextGroup()
                        menuItem(text = { Text(DeckMenuWords.closeAll, color = scheme.error) }, leadingIcon = { Symbol(ArdiaSymbols.xmark, tint = scheme.error) }, onClick = { menu = false; onCloseAll() })
                    }
                }
            }
        }
    }
    if (closedSheet) {
        RecentlyClosedSheet(browser, onDismiss = { closedSheet = false })
    }
    if (groupsSheet && groups.isNotEmpty()) {
        TabGroupsSheet(browser, groups, onRename = { groupsSheet = false; onRenameGroup(it) }, onDismiss = { groupsSheet = false })
    }
}

@Composable
private fun RecentlyClosedSheet(browser: Browser, onDismiss: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val scope = rememberCoroutineScope()
    val closed = remember { browser.recentlyClosedTabs() }
    val reopen: (Tab) -> Unit = { tab ->
        onDismiss()
        browser.reopenClosedTab(tab.id)
    }
    GlassSheet(onDismissRequest = onDismiss) {
        Text(
            DeckMenuWords.recentlyClosed,
            modifier = Modifier.padding(start = 24.dp, end = 24.dp, bottom = 12.dp),
            style = MaterialType.titleMedium,
            color = scheme.onSurface,
        )
        if (closed.isEmpty()) {
            Text(
                DeckMenuWords.nothingClosed,
                modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 32.dp),
                style = MaterialType.bodyMedium,
                color = scheme.onSurfaceVariant,
                textAlign = TextAlign.Center,
            )
        } else {
            LazyColumn(
                modifier = Modifier.fillMaxWidth().heightIn(max = 480.dp).padding(horizontal = 16.dp),
            ) {
                items(closed.size, key = { closed[it].id }) { index ->
                    ClosedTabRow(closed[index], Modifier.glassSegment(index, closed.size, inset = 0.dp)) { reopen(closed[index]) }
                }
            }
        }
        Box(Modifier.height(24.dp))
    }
}

@Composable
private fun ClosedTabRow(tab: Tab, modifier: Modifier, onReopen: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val title = tab.title.ifBlank { shownHost(tab.url).ifBlank { "Untitled Tab" } }
    Row(
        modifier = modifier
            .fillMaxWidth()
            .clickable(onClickLabel = "Reopen", onClick = onReopen)
            .heightIn(min = 56.dp)
            .padding(horizontal = 16.dp, vertical = 8.dp)
            .semantics { contentDescription = "$title, ${shownHost(tab.url)}" },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Favicon(tab.faviconUrl, tab.url, 24.dp)
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialType.bodyLarge, color = scheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(shownHost(tab.url), style = MaterialType.bodyMedium, color = scheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Symbol(ArdiaSymbols.arrowUturnBackward, tint = scheme.onSurfaceVariant)
    }
}

@Composable
internal fun DeckEmpty(searching: Boolean, hasGroups: Boolean, incognito: Boolean, onArchive: () -> Unit, modifier: Modifier = Modifier) {
    val scheme = MaterialTheme.colorScheme
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(if (searching) "No Results" else if (hasGroups) "All Groups Collapsed" else if (incognito) "No Incognito Tabs" else "No Open Tabs", style = MaterialType.titleLarge, color = scheme.onSurface, textAlign = TextAlign.Center)
        if (!searching && hasGroups) {
            Text("Open Tab Groups to expand a group.", style = MaterialType.bodyMedium, color = scheme.onSurfaceVariant, textAlign = TextAlign.Center)
        } else if (!searching) {
            Text("Tabs you open appear here. Inactive tabs move to the Archive.", style = MaterialType.bodyMedium, color = scheme.onSurfaceVariant, textAlign = TextAlign.Center)
            if (!incognito) GlassTextButton(onClick = onArchive) { Text("Open Archive", style = MaterialType.labelLarge, color = scheme.primary) }
        }
    }
}
