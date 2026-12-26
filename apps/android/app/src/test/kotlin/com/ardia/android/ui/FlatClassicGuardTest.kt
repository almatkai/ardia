package com.ardia.android.ui

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Test

class FlatClassicGuardTest {
    private val deckCards = setOf("TabDeckCards.kt", "TabDeckGrid.kt", "DeckLift.kt")
    private val raised = Regex("""shadowElevation = (?!lift)|\.shadow\(""")

    @Test
    fun onlyDeckCardsRaiseThemselvesWithoutAskingTheStyle() {
        val root = File("src/main/kotlin/com/ardia/android")
        val own = root.walkTopDown().filter { it.extension == "kt" }.flatMap { file ->
            file.readLines().filterNot { file.name in deckCards }.filter(raised::containsMatchIn).map { "${file.name}: ${it.trim()}" }
        }.toList()
        assertEquals("Classic has no shadows. Use liftOf(...) or Modifier.lifted(...).", emptyList<String>(), own)
    }
}
