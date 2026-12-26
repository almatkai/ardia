package com.ardia.android.ui

import androidx.compose.runtime.mutableFloatStateOf
import com.ardia.android.theme.SeededSchemes
import com.ardia.android.theme.ThemeChoice
import com.ardia.android.theme.appliedDark
import com.ardia.android.theme.materialYouOn
import com.ardia.android.theme.usesWallpaper
import com.ardia.mobile.SettingKey
import com.ardia.mobile.SettingValue
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class DeckGeometryTest {
    private val phone = DeckGeometry.on(width = 1080f, height = 2400f, status = 90f, navigation = 72f, playerRoom = 0f, density = 3f)

    @Test
    fun theMountWindowMatchesEveryVisibleCardEvenBetweenSlotsAndPastTheEdges() {
        val wide = DeckGeometry.on(2076f, 2152f, 120f, 60f, 0f, 2.4375f)
        val short = DeckGeometry.on(2400f, 1080f, 90f, 60f, 0f, 3f)
        for (deck in listOf(phone, wide, short)) {
            for (count in listOf(0, 1, 7, 16, 1000)) {
                for (scroll in listOf(-1.8f, -0.1f, 0f, 0.5f, 8.99f, 9f, 9.01f, 450.3f, count - 1f, count + 0.25f)) {
                    val expected = (0 until count).filter { deck.leading(it - scroll) < deck.width && deck.leading(it - scroll) + deck.cardWidth > 0f }
                    assertEquals(expected, deck.mountedIndices(scroll, count).toList())
                }
            }
        }
    }

    @Test
    fun backUsesTheScrolledCardAndSkipsFilteredOrOffscreenTabs() {
        val lift = mutableFloatStateOf(-12f)
        fun currentFrame() = requireNotNull(phone.backFrame(2, 12, 1.5f, lift))
        val frame = currentFrame()
        assertEquals(phone.leading(0.5f), frame.left, 0.01f)
        assertEquals(phone.cardTop - 12f, frame.top, 0.01f)
        lift.floatValue = -4f
        assertEquals(phone.cardTop - 4f, currentFrame().top, 0.01f)
        lift.floatValue = 0f
        assertEquals(phone.cardTop, currentFrame().top, 0.01f)
        assertEquals(null, phone.backFrame(-1, 12, 0f, null))
        assertEquals(null, phone.backFrame(11, 12, 0f, null))
        assertEquals(null, phone.backFrame(0, 12, 11f, null))
    }

    @Test
    fun unfoldedCardCentersTheWebViewportWithRoomForTheHeaderAndIcons() {
        val card = DeckGeometry.on(2076f, 2152f, 120f, 60f, 0f, 2.4375f)
        assertEquals(2032f / 2076f, card.cardHeight / card.cardWidth, 0.001f)
        assertEquals(2076f, 2f * card.focusLeading + card.cardWidth, 0.01f)
        assertTrue(card.cardTop >= 120f + 112f * 2.4375f)
        assertTrue(card.cardTop + card.cardHeight <= card.railTop)
    }

    @Test
    fun cardsStandSideBySideAroundTheCenteredOne() {
        assertEquals((1080f - phone.cardWidth) / 2f, phone.leading(0f), 0.01f)
        val gap = phone.leading(1f) - (phone.leading(0f) + phone.cardWidth)
        assertEquals(54f, gap, 0.01f)
        assertEquals(phone.leading(0f) - phone.leading(-1f), phone.leading(1f) - phone.leading(0f), 0.01f)
        assertTrue(phone.leading(1f) < 1080f)
        assertTrue(phone.leading(-1f) + phone.cardWidth > 0f)
    }

    @Test
    fun phoneCardsFitTheWebViewportBetweenTheHeaderAndTheIcons() {
        assertEquals(2310f / 1080f, phone.cardHeight / phone.cardWidth, 0.001f)
        assertTrue(phone.cardTop >= 90f + 112f * 3f)
        assertTrue(phone.cardTop + phone.cardHeight <= phone.railTop)
        assertTrue(phone.railTop + 60f * 3f <= 2400f - 72f - 56f * 3f)
    }

    @Test
    fun theMiniPlayerPushesTheIconsAndTheCardUp() {
        val playing = DeckGeometry.on(1080f, 2400f, 90f, 72f, 180f, 3f)
        assertEquals(phone.railTop - 180f, playing.railTop, 0.01f)
        assertTrue(playing.cardHeight < phone.cardHeight)
        assertTrue(playing.cardTop + playing.cardHeight <= playing.railTop)
    }

    @Test
    fun theIconRowHoldsEveryIconOnScreenAndGrowsTheFocusedOne() {
        val shown = DeckRail.shown(5.4f, 40, 1080f, 162f)
        val visible = (0 until 40).filter { kotlin.math.abs(it - 5.4f) * 162f < (1080f + 162f) / 2f }
        assertTrue(shown.toList().containsAll(visible))
        assertEquals(IntRange.EMPTY.toList(), DeckRail.shown(0f, 0, 1080f, 162f).toList())
        assertEquals(1f, DeckRail.scale(0f), 0.001f)
        assertEquals(1f, DeckRail.alpha(0f), 0.001f)
        assertEquals(DeckRail.scale(1f), DeckRail.scale(-7f), 0.001f)
        assertTrue(DeckRail.scale(0.5f) > DeckRail.scale(1f))
    }

    @Test
    fun closingATabMovesOnlyTheCardsAfterIt() {
        val middle = DeckShift.between(listOf("a", "b", "c", "d"), listOf("a", "c", "d"), 1f)
        assertEquals(listOf(0f, 1f, 1f), (0..2).map(middle::of))
        assertFalse(middle.pulls)
        assertTrue(DeckShift.between(listOf("a", "b", "c"), listOf("b", "c"), 1f).pulls)
        assertTrue(DeckShift.between(listOf("a", "b", "c"), listOf("a", "b"), 2f).pulls)
        for (now in listOf(listOf("a", "b", "c"), listOf("c", "a"), emptyList(), listOf("a", "b", "c", "d"))) {
            assertEquals(0f, DeckShift.between(listOf("a", "b", "c"), now, 1f).now, 0f)
        }
    }

    @Test
    fun softBackdropKeepsAFlatColorAndSpreadsASpot() {
        val flat = IntArray(18 * 38) { 0xFF336699.toInt() }
        assertTrue(SoftPicture.blurred(flat, 18, 38).all { it == 0xFF336699.toInt() })
        val spot = IntArray(18 * 38) { if (it == 18 * 19 + 9) 0xFFFFFFFF.toInt() else 0xFF000000.toInt() }
        val spread = SoftPicture.blurred(spot, 18, 38)
        assertTrue(spread[18 * 19 + 9] and 0xFF < 0x40)
    }

    @Test
    fun gridMatchesExposColumnsAndTileShape() {
        val portrait = TabGridGeometry.of(width = 411f, height = 914f)
        assertEquals(2, portrait.columns)
        assertEquals((411f - 48f - 24f) / 2f, portrait.columnWidth, 0.01f)
        assertEquals(914f / 411f, portrait.faceHeight / portrait.columnWidth, 0.001f)
        assertEquals(15f, portrait.corner, 0.01f)
        assertEquals(48f + portrait.faceHeight, portrait.rowHeight, 0.01f)
        assertEquals(-6f, portrait.closeInset, 0.01f)
        assertEquals(9f, TabGridGeometry.ROW_SPACING, 0.01f)
        assertEquals(5f, TabGridGeometry.TOP_PADDING, 0.01f)
        assertEquals(4, portrait.rowStart(5))
        assertEquals(5, TabGridGeometry.of(width = 914f, height = 411f).columns)
        assertEquals(1, TabGridGeometry.of(width = 300f, height = 640f).columns)
        val compact = TabGridGeometry.of(width = 360f, height = 800f, statusHeight = 36f)
        assertEquals(2, compact.columns)
        assertEquals((360f - 48f - 24f) / 2f, compact.columnWidth, 0.01f)
        assertEquals((800f - 36f) / 360f, compact.faceHeight / compact.columnWidth, 0.001f)
        assertEquals(24f, compact.side, 0.01f)
        val capped = TabGridGeometry.of(width = 340f, height = 800f)
        assertEquals(1, capped.columns)
        assertEquals(260f, capped.columnWidth, 0.01f)
        assertEquals(40f, capped.side, 0.01f)
    }

    @Test
    fun gridSwipeClosesPastHalfOrOnAFlick() {
        assertFalse(TabGridGeometry.swipeCloses(0f, 900f, 160f))
        assertTrue(TabGridGeometry.swipeCloses(-80f, 0f, 160f))
        assertFalse(TabGridGeometry.swipeCloses(79f, 0f, 160f))
        assertTrue(TabGridGeometry.swipeCloses(20f, 500f, 160f))
        assertFalse(TabGridGeometry.swipeCloses(120f, -250f, 160f))
        assertEquals(1f, TabGridGeometry.swipeFade(0f, 160f), 0.001f)
        assertEquals(0.35f, TabGridGeometry.swipeFade(-400f, 160f), 0.001f)
    }

    @Test
    fun gridWaitsForClassicLikeExposAndroidRule() {
        val classic = SettingValue.Text("classic")
        assertTrue(materialYouOn(emptyMap()))
        assertTrue(materialYouOn(mapOf(SettingKey.INTERFACE_STYLE to SettingValue.Text("glass"))))
        assertFalse(materialYouOn(mapOf(SettingKey.INTERFACE_STYLE to classic)))
        assertFalse(materialYouOn(mapOf(SettingKey.INTERFACE_STYLE to classic, SettingKey.MATERIAL_YOU to SettingValue.Bool(false))))
        assertTrue(materialYouOn(mapOf(SettingKey.INTERFACE_STYLE to classic, SettingKey.MATERIAL_YOU to SettingValue.Bool(true))))
    }

    @Test
    fun seededSchemesCarryEveryPresetAndTheFallback() {
        val names = listOf("ardia", "plum", "blue", "purple", "pink", "red", "orange", "yellow", "green", "neutral")
        assertEquals(names, SeededSchemes.all.keys.toList())
        SeededSchemes.all.values.forEach { scheme ->
            assertTrue(scheme.light.size >= 30)
            assertEquals(scheme.light.keys, scheme.dark.keys)
            assertTrue(scheme.light.getValue("surface") != scheme.dark.getValue("surface"))
        }
    }

    @Test
    fun wallpaperColorsFollowThePhonesRule() {
        assertTrue(ThemeChoice(color = null, wallpaperColors = null, scheme = "matchMac").usesWallpaper())
        assertFalse(ThemeChoice(color = "blue", wallpaperColors = null, scheme = "system").usesWallpaper())
        assertTrue(ThemeChoice(color = "blue", wallpaperColors = true, scheme = "system").usesWallpaper())
        assertFalse(ThemeChoice(color = null, wallpaperColors = false, scheme = "system").usesWallpaper())
        assertTrue(ThemeChoice(null, null, "dark").appliedDark(synced = null, systemDark = false))
        assertFalse(ThemeChoice(null, null, "light").appliedDark(synced = null, systemDark = true))
        assertTrue(ThemeChoice(null, null, "matchMac").appliedDark(synced = null, systemDark = true))
        assertEquals("system", com.ardia.android.theme.appearanceOf(emptyMap()).scheme)
        assertEquals("system", offeredScheme("matchMac", offersSync = false))
        assertEquals("matchMac", offeredScheme("matchMac", offersSync = true))
    }
}
