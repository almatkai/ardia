package com.ardia.android.ui

import androidx.compose.ui.unit.dp
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class AdaptiveLayoutTest {
    @Test
    fun searchSuggestionsAndTabGridLeaveRoomForSearchFieldsAboveTheKeyboard() {
        val ui = File("src/main/kotlin/com/ardia/android/ui")
        val sheet = ui.resolve("SearchSheet.kt").readText()
        val suggestions = sheet.substringAfter("SuggestionList(", "").substringBefore("{ index, row ->", "")
        assertTrue("Suggestions must yield space to the field", ".weight(1f, fill = false)" in suggestions)
        assertTrue("The list must take the space it is given", "LazyColumn(modifier," in sheet)

        val deck = ui.resolve("TabDeck.kt").readText()
        assertFalse("The deck must not follow the live IME", Regex("""\bWindowInsets\s*\.\s*ime\b""").containsMatchIn(deck))
        assertTrue("val keyboard = WindowInsets.imeAnimationTarget" in deck)
        assertTrue("val navigation = WindowInsets.navigationBars" in deck)
        assertTrue("Reserve the bar and the final keyboard height", "bottom = maxOf(navigation + Bar.inset + Bar.height + 16.dp + playerRoom, keyboard + 16.dp)" in deck)
    }

    @Test
    fun libraryKeepsTabsInNarrowOrShortWindows() {
        assertFalse(useLibraryRail(839.dp, 900.dp))
        assertFalse(useLibraryRail(900.dp, 479.dp))
        assertTrue(useLibraryRail(840.dp, 480.dp))
        assertTrue(useLibraryRail(1200.dp, 800.dp))
    }

    @Test
    fun switchingCategoriesReplacesTheEntireDetailPath() {
        val stack = mutableListOf(SettingsPane.Root, SettingsPane.General, SettingsPane.About)
        stack.selectCategory(SettingsPane.Search)
        stack.selectCategory(SettingsPane.Search)
        assertEquals(listOf(SettingsPane.Root, SettingsPane.Search), stack)
    }

    @Test
    fun reselectingAParentReturnsToItsOverview() {
        val stack = mutableListOf(SettingsPane.Root, SettingsPane.Search, SettingsPane.SearchEngine)
        stack.selectCategory(SettingsPane.Search)
        assertEquals(listOf(SettingsPane.Root, SettingsPane.Search), stack)
    }
}
