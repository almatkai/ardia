package com.ardia.android.ui

import com.ardia.mobile.Tab
import com.ardia.mobile.TabOrigin
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class DeckTransitionTest {
    private val page = DeckRect(left = 0f, top = 0f, width = 1080f, height = 2400f)
    private val card = DeckRect(left = 162f, top = 360f, width = 751f, height = 1669f)
    private val pose = DeckTransitionPose(pageFrame = page, cardFrame = card, pageCornerDp = 0f, cardCornerDp = 24f)

    private fun tab(id: String) = Tab(
        id = id,
        url = "https://example.com/$id",
        title = "Tab $id",
        faviconUrl = null,
        themeColor = null,
        snapshotFile = null,
        isPrivate = false,
        pinnedKey = null,
        position = 0.0,
        createdMs = 0L,
        lastActiveMs = 0L,
        origin = TabOrigin.TYPED,
        archivedAtMs = null,
        spaceId = null,
        receivedKey = null,
        receivedFromDevice = null,
    )

    @Test
    fun poseInterpolatesFrameCornerAndShadowBetweenPageAndCard() {
        assertEquals(page, pose.frame(0f))
        val end = pose.frame(1f)
        assertEquals(card.left, end.left, 0.01f)
        assertEquals(card.top, end.top, 0.01f)
        assertEquals(card.width, end.width, 0.01f)
        assertEquals(card.height, end.height, 0.01f)
        val mid = pose.frame(0.5f)
        assertEquals(81f, mid.left, 0.01f)
        assertEquals(180f, mid.top, 0.01f)
        assertEquals(915.5f, mid.width, 0.01f)
        assertEquals(2034.5f, mid.height, 0.01f)

        assertEquals(0f, pose.cornerDp(0f), 0.001f)
        assertEquals(12f, pose.cornerDp(0.5f), 0.001f)
        assertEquals(24f, pose.cornerDp(1f), 0.001f)

        assertEquals(0f, pose.shadowElevationDp(0f, 10f), 0.001f)
        assertEquals(5f, pose.shadowElevationDp(0.5f, 10f), 0.001f)
        assertEquals(10f, pose.shadowElevationDp(1f, 10f), 0.001f)

        assertEquals(0f, pose.chromeAlpha(0f), 0.001f)
        assertEquals(0f, pose.chromeAlpha(0.35f), 0.001f)
        assertEquals(1f, pose.chromeAlpha(1f), 0.001f)

        assertEquals(0f, pose.backdropAlpha(0f), 0.001f)
        assertEquals(1f, pose.backdropAlpha(0.45f), 0.001f)
        assertEquals(1f, pose.backdropAlpha(1f), 0.001f)
    }

    @Test
    fun aLiftedPageKeepsItsShapeAndLosesOnlyItsStatusStrip() {
        val status = 136f
        val shrink = card.width / page.width
        val slot = card.copy(height = (page.height - status) * shrink)
        val lifted = DeckTransitionPose(pageFrame = page, cardFrame = slot, cardCornerDp = 30f, statusPx = status)
        listOf(0f, 0.3f, 0.7f, 1f).forEach { at ->
            val frame = lifted.frame(at)
            val scale = frame.width / page.width
            assertEquals((page.height - lifted.hiddenTop(at)) * scale, frame.height, 0.05f)
            assertEquals(page.bottom + (slot.bottom - page.bottom) * at, frame.bottom, 0.05f)
        }
        assertEquals(status, lifted.hiddenTop(1.2f), 0.001f)
    }

    @Test
    fun aPullShowsTheDeckUnderTheLivePageUntilTheDeckTakesOver() {
        val controller = DeckTransitionController()
        controller.beginPull(DeckStage(tab("t1"), pose, 10f))
        val serial = requireNotNull(controller.active).serial
        assertTrue(controller.lifting)
        assertTrue(controller.keepDeckVisible)
        assertEquals("t1", controller.hiddenTabId)
        assertFalse(controller.land(serial + 1))
        assertTrue(controller.land(serial))
        assertTrue(controller.isEnteringDeck)
        assertTrue(controller.lifting)
        assertFalse(controller.land(serial))
        controller.reachDeck()
        assertFalse(controller.keepDeckVisible)
        controller.finish(serial)
        assertFalse(controller.isActive)
    }

    @Test
    fun aNewPullStartsFromTheWholePageAfterAnyEarlierTrip(): Unit = runBlocking {
        val controller = DeckTransitionController()
        controller.prepareEnterDeck(tab("t1"), page, card, 24f, 10f)
        controller.syncTo(requireNotNull(controller.active))
        controller.progress.snapTo(1f)
        controller.cancel()
        controller.beginPull(DeckStage(tab("t2"), pose, 10f))
        assertEquals(0f, controller.currentProgress(), 0.001f)
        controller.syncPull()
        assertEquals(0f, controller.currentProgress(), 0.001f)
        assertEquals(page, controller.currentFrame())
    }

    @Test
    fun aPullThatFallsBackLeavesNothingBehind() {
        val controller = DeckTransitionController()
        controller.beginPull(DeckStage(tab("t1"), pose, 10f))
        controller.finish(requireNotNull(controller.active).serial)
        assertFalse(controller.isActive)
        assertFalse(controller.lifting)
        assertFalse(controller.keepDeckVisible)
    }

    @Test
    fun controllerTracksEnterDeckAndOpenTabPhasesAndHidesTargetCard() {
        val controller = DeckTransitionController()
        val first = tab("t1")
        assertFalse(controller.isActive)
        assertNull(controller.hiddenTabId)

        controller.prepareEnterDeck(first, page, card, 24f, 10f)
        assertTrue(controller.isActive)
        assertTrue(controller.isEnteringDeck)
        assertFalse(controller.keepDeckVisible)
        assertEquals("t1", controller.hiddenTabId)
        assertEquals(0f, controller.currentProgress(), 0.001f)
        assertEquals(1f, controller.currentOverlayAlpha(), 0.001f)

        val enterSerial = requireNotNull(controller.active).serial
        val retargeted = DeckRect(left = 48f, top = 420f, width = 460f, height = 1020f)
        controller.retargetCard("t1", retargeted, 15f)
        assertEquals(retargeted, controller.active?.pose?.cardFrame)
        assertEquals(15f, controller.active?.pose?.cardCornerDp ?: 0f, 0.001f)

        controller.finish(enterSerial)
        assertFalse(controller.isActive)
        assertNull(controller.hiddenTabId)

        controller.startOpenTab(first, page, card, 24f, 10f)
        assertTrue(controller.isOpeningTab)
        assertTrue(controller.keepDeckVisible)
        assertTrue(controller.isHandling("t1"))
        assertEquals("t1", controller.hiddenTabId)
        assertEquals(1f, controller.currentProgress(), 0.001f)

        val openSerial = requireNotNull(controller.active).serial
        controller.markExpanded(openSerial)
        assertTrue(controller.isSettlingTab)
        assertFalse(controller.keepDeckVisible)
        assertTrue(controller.isHandling("t1"))
        assertNull(controller.hiddenTabId)

        controller.finish(openSerial)
        assertFalse(controller.isActive)
        assertFalse(controller.isHandling("t1"))
    }
}
