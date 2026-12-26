package com.ardia.android.spaces

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SpaceBookTest {
    private val mac = listOf(
        SyncedSpace("home", "home", "Home", "plum", "house.fill", true),
        SyncedSpace("read", "home", "Reading", "green", null, false),
        SyncedSpace("work", "work", "Work", "blue", null, false),
    )
    private val school = PhoneProfile("school", "School", "yellow")
    private val notes = PhoneSpace("notes", "school", "Notes", "yellow", "star.fill")

    @Test
    fun `a phone without sync has one profile with one space`() {
        val lineup = lineupOf(SpaceBook())
        assertEquals(listOf("Personal"), lineup.profiles.map { it.name })
        assertEquals(SpaceBook.HOME_SPACE, lineup.defaultSpace)
    }

    @Test
    fun `spaces that share logins sit in one profile`() {
        val lineup = lineupOf(SpaceBook(synced = mac))
        assertEquals(listOf(listOf("home", "read"), listOf("work")), lineup.profiles.map { one -> one.spaces.map { it.id } })
        assertEquals("home", lineup.defaultSpace)
    }

    @Test
    fun `phone profiles follow the Mac's and the phone's first space gives way`() {
        val lineup = lineupOf(SpaceBook(SpaceBook().profiles + school, SpaceBook().spaces + notes, mac))
        assertEquals(listOf("home", "work", "school"), lineup.profiles.map { it.id })
        assertNull(lineup.space(SpaceBook.HOME_SPACE))
    }

    @Test
    fun `a phone space whose Mac profile is gone stays reachable`() {
        val kept = notes.copy(profileId = "work")
        val lineup = lineupOf(SpaceBook(spaces = SpaceBook().spaces + kept))
        assertEquals(listOf(SpaceBook.HOME_SPACE, "notes"), lineup.profiles.single().spaces.map { it.id })
    }

    @Test
    fun `coming back to a profile opens the space it was left in`() {
        val book = SpaceBook(synced = mac)
        val lineup = lineupOf(book)
        val moved = book.entering(lineup.space("read")!!).entering(lineup.space("work")!!)
        assertEquals("read", lineup.returningTo("home", moved)?.id)
        assertEquals("work", moved.current)
        assertEquals("home", lineup.returningTo("home", book)?.id)
    }

    @Test
    fun `tabs with an unknown space belong to the default one`() {
        val lineup = lineupOf(SpaceBook(synced = mac))
        assertEquals("home", lineup.holding(null).id)
        assertEquals("home", lineup.holding("gone").id)
    }

    @Test
    fun `only profiles made on the phone keep their own logins`() {
        val book = SpaceBook(SpaceBook().profiles + school, SpaceBook().spaces + notes, mac)
        assertEquals("school", book.webProfileOf("notes"))
        assertNull(book.webProfileOf("work"))
        assertNull(SpaceBook().webProfileOf(null))
    }

    @Test
    fun `deleting a profile takes its spaces along`() {
        val book = SpaceBook(SpaceBook().profiles + school, SpaceBook().spaces + notes, lastSpace = mapOf("school" to "notes"), current = "notes")
        val after = book.withoutProfile("school")
        assertEquals(SpaceBook(), after)
        assertEquals(1, lineupOf(after).profiles.size)
    }

    @Test
    fun `the book survives a round trip and damage`() {
        val book = SpaceBook(SpaceBook().profiles + school, SpaceBook().spaces + notes, mac, mapOf("school" to "notes"), "notes")
        assertEquals(book, SpaceBookFile.read(SpaceBookFile.write(book)))
        assertEquals(SpaceBook(), SpaceBookFile.read("{broken"))
        assertEquals(SpaceBook(), SpaceBookFile.read(null))
    }

    @Test
    fun `the start page keeps the Mac's own spaces until the phone adds one`() {
        assertTrue(shownSpaces(lineupOf(SpaceBook()), emptyList()).isEmpty())
        val mixed = shownSpaces(lineupOf(SpaceBook(SpaceBook().profiles + school, SpaceBook().spaces + notes)), emptyList())
        assertEquals(listOf(SpaceBook.HOME_SPACE, "notes"), mixed.map { it.syncId })
    }
}
