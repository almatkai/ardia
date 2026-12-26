package com.ardia.android.ui

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class QuickTabTest {
    private val plus = Rect(900f, 2100f, 1050f, 2250f)

    private fun second(at: Offset, afterMs: Long, on: Rect? = plus) = QuickTab.isSecondTap(at, on, 1_000L, 1_000L + afterMs, 300L, 30f)

    @Test
    fun aSecondTapOnThePlusSoonAfterTheFirstCounts() {
        assertTrue(second(plus.center, 0))
        assertTrue(second(plus.center, 300))
        assertTrue("a finger lands a little off", second(Offset(880f, 2090f), 150))
    }

    @Test
    fun aLateTapOrOneElsewhereStaysAnOrdinaryTap() {
        assertFalse(second(plus.center, 301))
        assertFalse("before the search opened", second(plus.center, -1))
        assertFalse(second(Offset(500f, 2175f), 100))
        assertFalse(second(plus.center, 100, on = null))
    }
}
