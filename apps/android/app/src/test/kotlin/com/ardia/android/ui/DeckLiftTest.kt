package com.ardia.android.ui

import androidx.compose.ui.geometry.Size
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class DeckLiftTest {
    private val travel = 500f

    @Test
    fun thePageFollowsTheFingerThenResists() {
        assertEquals(0f, DeckLiftPhysics.progress(-40f, travel), 0.001f)
        assertEquals(0.5f, DeckLiftPhysics.progress(250f, travel), 0.001f)
        assertEquals(1f, DeckLiftPhysics.progress(500f, travel), 0.001f)
        val far = DeckLiftPhysics.progress(1500f, travel)
        assertTrue(far > 1.1f && far < 1.3f)
        assertEquals(0f, DeckLiftPhysics.progress(200f, 0f), 0.001f)
    }

    @Test
    fun aPullIsNeverTooShortNorTooLongForAnyGridTile() {
        val page = DeckRect(0f, 0f, 1080f, 2400f)
        fun travel(bottom: Float) = DeckLiftPhysics.travel(DeckTransitionPose(page, DeckRect(60f, bottom - 1000f, 450f, 1000f), cardCornerDp = 15f))
        assertEquals(500f, travel(1900f), 0.01f)
        assertEquals(432f, travel(2700f), 0.01f)
        assertEquals(840f, travel(1100f), 0.01f)
    }

    @Test
    fun aNewPullPicksUpWhereThePageIs() {
        val pull = DeckLiftPhysics.pullAt(0.4f, travel)
        assertEquals(0.4f, DeckLiftPhysics.progress(pull, travel), 0.001f)
        assertEquals(travel, DeckLiftPhysics.pullAt(1.2f, travel), 0.001f)
    }

    @Test
    fun sidewaysFollowGrowsWithThePull() {
        assertEquals(0f, DeckLiftPhysics.offset(0f, 100f, travel).x, 0.001f)
        assertTrue(DeckLiftPhysics.offset(500f, 100f, travel).x > DeckLiftPhysics.offset(250f, 100f, travel).x)
        assertEquals(0f, DeckLiftPhysics.offset(400f, 0f, travel).y, 0.001f)
        assertTrue(DeckLiftPhysics.offset(700f, 0f, travel).y < 0f)
    }

    @Test
    fun aFlickOrALongPullLandsAndPullingBackDownFalls() {
        assertTrue(DeckLiftPhysics.lands(0.6f, 0f))
        assertTrue(DeckLiftPhysics.lands(0.1f, 3f))
        assertFalse(DeckLiftPhysics.lands(0.2f, 0f))
        assertFalse(DeckLiftPhysics.lands(0.9f, -2f))
    }

    @Test
    fun aFastFlickLandsHoweverShort() {
        assertTrue(DeckLiftPhysics.flicked(-900f, 2.625f))
        assertFalse(DeckLiftPhysics.flicked(-400f, 2.625f))
        assertFalse(DeckLiftPhysics.flicked(900f, 2.625f))
        assertFalse(DeckLiftPhysics.lands(0.05f, 1.5f))
        assertTrue(DeckLiftPhysics.lands(0.05f, 1.5f, flicked = true))
    }

    @Test
    fun aPullBuzzesOnceUntilItIsPulledWellBack() {
        assertFalse(DeckLiftPhysics.thuds(0.4f, thudded = false))
        assertTrue(DeckLiftPhysics.thuds(0.45f, thudded = false))
        assertTrue(DeckLiftPhysics.thuds(0.35f, thudded = true))
        assertFalse(DeckLiftPhysics.thuds(0.25f, thudded = true))
    }

    @Test
    fun aPageShortenedByABottomTrayIsNotZoomed() {
        val slot = Size(720f, 1500f)
        assertEquals(1.5f, PageScale.computeScaleFactor(Size(480f, 1000f), slot).scaleX, 0.001f)
        assertEquals(1.5f, PageScale.computeScaleFactor(Size(480f, 880f), slot).scaleX, 0.001f)
        assertEquals(5f, PageScale.computeScaleFactor(Size(640f, 300f), slot).scaleX, 0.001f)
    }
}
