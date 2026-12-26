package com.ardia.android.spaces

import android.content.Context
import com.ardia.android.core.CoreStore
import com.ardia.mobile.TabAction
import com.ardia.mobile.TabSpaces
import com.ardia.mobile.ViewProfile
import java.util.UUID
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

class SpaceKeeper(private val store: CoreStore, saved: String?, private val save: (String) -> Unit) {
    private val bookState = MutableStateFlow(SpaceBookFile.read(saved))
    val book: StateFlow<SpaceBook> = bookState.asStateFlow()

    private val lineupState = MutableStateFlow(lineupOf(bookState.value))
    val lineup: StateFlow<Lineup> = lineupState.asStateFlow()

    val current: BarSpace get() = lineupState.value.holding(store.snapshot.value.spaces.current ?: bookState.value.current)

    fun start() {
        val lineup = lineupState.value
        val selected = store.snapshot.value.let { snapshot -> snapshot.open.firstOrNull { it.id == snapshot.selectedId } }
        val opening = if (selected != null) lineup.holding(selected.spaceId) else lineup.holding(bookState.value.current)
        enter(opening.id)
    }

    fun noteSynced(profiles: List<ViewProfile>) {
        val synced = profiles.map { SyncedSpace(it.syncId, it.loginsOwner.ifEmpty { it.syncId }, it.name, it.color, it.icon, it.isDefault) }
        if (synced == bookState.value.synced) return
        change { it.copy(synced = synced) }
        enter(current.id)
    }

    fun enter(id: String): Boolean {
        val lineup = lineupState.value
        val space = lineup.space(id) ?: return false
        change { it.entering(space) }
        runCatching { store.tabs.setSpaces(TabSpaces(current = space.id, defaultId = lineup.defaultSpace, known = lineup.spaces.map { it.id })) }
        store.refreshTabs()
        return true
    }

    fun returningTo(profileId: String): BarSpace? = lineupState.value.returningTo(profileId, bookState.value)

    fun webProfileOf(spaceId: String?): String? = bookState.value.webProfileOf(spaceId)

    fun keptWebProfiles(): Set<String> = bookState.value.profiles.map { it.id }.toSet()

    fun nameOf(id: String): String? = lineupState.value.space(id)?.name?.ifBlank { null }

    fun createSpace(name: String, color: String, icon: String, profileId: String = current.profileId): String {
        val id = "phone-space-" + UUID.randomUUID()
        change { it.copy(spaces = it.spaces + PhoneSpace(id, profileId, tidy(name, "Space"), color, icon)) }
        return id
    }

    fun createProfile(name: String, color: String): String {
        val id = UUID.randomUUID().toString()
        change { it.copy(profiles = it.profiles + PhoneProfile(id, tidy(name, "Profile"), color)) }
        return createSpace("Home", color, SpaceBook.homeSpace.icon, id)
    }

    fun changeSpace(id: String, name: String, color: String, icon: String) =
        change { book -> book.copy(spaces = book.spaces.map { if (it.id == id) it.copy(name = tidy(name, it.name), color = color, icon = icon) else it }) }

    fun changeProfile(id: String, name: String, color: String) =
        change { book -> book.copy(profiles = book.profiles.map { if (it.id == id) it.copy(name = tidy(name, it.name), color = color) else it }) }

    fun canDelete(space: BarSpace): Boolean =
        space.onPhone && space.id != SpaceBook.HOME_SPACE && lineupState.value.profileOf(space.id).spaces.size > 1

    fun canDelete(profile: BarProfile): Boolean = profile.onPhone && profile.id != SpaceBook.HOME_PROFILE

    fun deleteSpace(space: BarSpace) {
        if (!canDelete(space)) return
        val shelter = lineupState.value.profileOf(space.id).spaces.first { it.id != space.id }
        val tabs = tabsIn(setOf(space.id))
        if (tabs.isNotEmpty()) store.apply(TabAction.MoveTabsToSpace(tabs, shelter.id))
        val leaving = current.id == space.id
        change { it.without(space.id) }
        enter(if (leaving) shelter.id else current.id)
    }

    fun deleteProfile(profile: BarProfile): List<String> {
        if (!canDelete(profile)) return emptyList()
        val tabs = tabsIn(profile.spaces.map { it.id }.toSet())
        val leaving = current.profileId == profile.id
        val next = lineupState.value.profiles.first { it.id != profile.id }
        if (leaving) returningTo(next.id)?.let { enter(it.id) }
        tabs.forEach { store.apply(TabAction.Close(it)) }
        change { it.withoutProfile(profile.id) }
        enter(current.id)
        return tabs
    }

    fun tabsIn(spaces: Set<String>): List<String> {
        val lineup = lineupState.value
        return store.snapshot.value.open.filter { !it.isPrivate && lineup.holding(it.spaceId).id in spaces }.map { it.id }
    }

    private fun tidy(name: String, fallback: String): String = name.trim().take(SpaceBook.MOST_NAME).ifEmpty { fallback }

    private fun change(edit: (SpaceBook) -> SpaceBook) {
        val next = edit(bookState.value)
        if (next == bookState.value) return
        bookState.value = next
        lineupState.value = lineupOf(next)
        save(SpaceBookFile.write(next))
    }

    companion object {
        internal const val PREFERENCES = "ardia.spaces"
        private const val KEY = "book"

        fun live(context: Context, store: CoreStore): SpaceKeeper {
            val file = context.applicationContext.getSharedPreferences(PREFERENCES, Context.MODE_PRIVATE)
            return SpaceKeeper(store, file.getString(KEY, null)) { file.edit().putString(KEY, it).apply() }
        }
    }
}
