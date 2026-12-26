package com.ardia.android.spaces

import com.ardia.mobile.ViewPinned
import com.ardia.mobile.ViewProfile
import org.json.JSONArray
import org.json.JSONObject

data class PhoneProfile(val id: String, val name: String, val color: String)

data class PhoneSpace(val id: String, val profileId: String, val name: String, val color: String, val icon: String)

data class SyncedSpace(val id: String, val owner: String, val name: String, val color: String?, val icon: String?, val isDefault: Boolean)

data class SpaceBook(
    val profiles: List<PhoneProfile> = listOf(home),
    val spaces: List<PhoneSpace> = listOf(homeSpace),
    val synced: List<SyncedSpace> = emptyList(),
    val lastSpace: Map<String, String> = emptyMap(),
    val current: String? = null,
) {
    companion object {
        const val HOME_PROFILE = "phone-home"
        const val HOME_SPACE = "phone-home-space"
        const val MOST_NAME = 40
        val home = PhoneProfile(HOME_PROFILE, "Personal", "plum")
        val homeSpace = PhoneSpace(HOME_SPACE, HOME_PROFILE, "Home", "plum", "star.fill")
    }
}

data class BarSpace(val id: String, val profileId: String, val name: String, val color: String?, val icon: String?, val onPhone: Boolean)

data class BarProfile(val id: String, val name: String, val color: String?, val onPhone: Boolean, val spaces: List<BarSpace>)

data class Lineup(val profiles: List<BarProfile>, val defaultSpace: String) {
    val spaces: List<BarSpace> get() = profiles.flatMap { it.spaces }

    fun space(id: String?): BarSpace? = spaces.firstOrNull { it.id == id }

    fun holding(id: String?): BarSpace = space(id) ?: space(defaultSpace) ?: spaces.first()

    fun profileOf(spaceId: String?): BarProfile = holding(spaceId).let { space -> profiles.first { it.id == space.profileId } }
}

fun lineupOf(book: SpaceBook): Lineup {
    val fromMac = book.synced.groupBy { it.owner }.map { (owner, spaces) ->
        val named = spaces.firstOrNull { it.id == owner } ?: spaces.first()
        BarProfile(owner, named.name, named.color, onPhone = false, spaces.map { BarSpace(it.id, owner, it.name, it.color, it.icon, onPhone = false) })
    }
    val phoneProfiles = book.profiles.filter { fromMac.isEmpty() || it.id != SpaceBook.HOME_PROFILE }
    val phoneSpaces = book.spaces.filter { fromMac.isEmpty() || it.id != SpaceBook.HOME_SPACE }
    val bases = fromMac + phoneProfiles.map { BarProfile(it.id, it.name, it.color, onPhone = true, emptyList()) }
    val ids = bases.map { it.id }.toSet()
    val fallback = bases.firstOrNull()?.id
    val filled = bases.map { profile ->
        val own = phoneSpaces
            .filter { (if (it.profileId in ids) it.profileId else fallback) == profile.id }
            .map { BarSpace(it.id, profile.id, it.name, it.color, it.icon, onPhone = true) }
        profile.copy(spaces = profile.spaces + own)
    }.filter { it.spaces.isNotEmpty() }
    if (filled.isEmpty()) return lineupOf(SpaceBook())
    val default = book.synced.firstOrNull { it.isDefault }?.id ?: filled.first().spaces.first().id
    return Lineup(filled, default)
}

fun Lineup.returningTo(profileId: String, book: SpaceBook): BarSpace? {
    val profile = profiles.firstOrNull { it.id == profileId } ?: return null
    return profile.spaces.firstOrNull { it.id == book.lastSpace[profileId] } ?: profile.spaces.first()
}

fun SpaceBook.entering(space: BarSpace): SpaceBook = copy(current = space.id, lastSpace = lastSpace + (space.profileId to space.id))

fun SpaceBook.without(spaceId: String): SpaceBook = copy(
    spaces = spaces.filterNot { it.id == spaceId },
    lastSpace = lastSpace.filterValues { it != spaceId },
    current = current.takeIf { it != spaceId },
)

fun SpaceBook.withoutProfile(profileId: String): SpaceBook {
    val gone = spaces.filter { it.profileId == profileId }.map { it.id }.toSet()
    return copy(
        profiles = profiles.filterNot { it.id == profileId },
        spaces = spaces.filterNot { it.id in gone },
        lastSpace = lastSpace - profileId,
        current = current.takeIf { it !in gone },
    )
}

fun SpaceBook.webProfileOf(spaceId: String?): String? {
    val profile = lineupOf(this).profileOf(spaceId)
    return profile.id.takeIf { profile.onPhone && it != SpaceBook.HOME_PROFILE }
}

fun BarSpace.asViewProfile(): ViewProfile = ViewProfile(
    syncId = id,
    name = name,
    color = color,
    icon = icon,
    isDefault = false,
    theme = null,
    sendTargets = emptyList(),
    deviceTabs = emptyList(),
    pinned = ViewPinned(emptyList(), emptyList()),
    bookmarks = emptyList(),
    history = emptyList(),
    loginsOwner = profileId,
)

fun shownSpaces(lineup: Lineup, synced: List<ViewProfile>): List<ViewProfile> {
    val all = lineup.spaces
    if (all.none { it.onPhone && it.id != SpaceBook.HOME_SPACE }) return synced
    val byId = synced.associateBy { it.syncId }
    return all.map { byId[it.id] ?: it.asViewProfile() }
}

object SpaceBookFile {
    fun write(book: SpaceBook): String = JSONObject()
        .put("profiles", JSONArray(book.profiles.map { JSONObject().put("id", it.id).put("name", it.name).put("color", it.color) }))
        .put("spaces", JSONArray(book.spaces.map { JSONObject().put("id", it.id).put("profile", it.profileId).put("name", it.name).put("color", it.color).put("icon", it.icon) }))
        .put("synced", JSONArray(book.synced.map { JSONObject().put("id", it.id).put("owner", it.owner).put("name", it.name).putOpt("color", it.color).putOpt("icon", it.icon).put("default", it.isDefault) }))
        .put("last", JSONObject(book.lastSpace))
        .putOpt("current", book.current)
        .toString()

    fun read(text: String?): SpaceBook {
        val json = text?.let { runCatching { JSONObject(it) }.getOrNull() } ?: return SpaceBook()
        val profiles = json.items("profiles").mapNotNull { one ->
            PhoneProfile(one.words("id") ?: return@mapNotNull null, one.words("name") ?: return@mapNotNull null, one.words("color") ?: SpaceBook.home.color)
        }
        val spaces = json.items("spaces").mapNotNull { one ->
            PhoneSpace(
                one.words("id") ?: return@mapNotNull null,
                one.words("profile") ?: return@mapNotNull null,
                one.words("name") ?: return@mapNotNull null,
                one.words("color") ?: SpaceBook.homeSpace.color,
                one.words("icon") ?: SpaceBook.homeSpace.icon,
            )
        }
        val synced = json.items("synced").mapNotNull { one ->
            val id = one.words("id") ?: return@mapNotNull null
            SyncedSpace(id, one.words("owner") ?: id, one.words("name").orEmpty(), one.words("color"), one.words("icon"), one.optBoolean("default"))
        }
        val last = json.optJSONObject("last")
        return SpaceBook(
            profiles = profiles.ifEmpty { listOf(SpaceBook.home) },
            spaces = spaces.ifEmpty { listOf(SpaceBook.homeSpace) },
            synced = synced,
            lastSpace = last?.keys()?.asSequence()?.associateWith { last.optString(it) }.orEmpty(),
            current = json.words("current"),
        )
    }

    private fun JSONObject.items(key: String): List<JSONObject> = optJSONArray(key)?.let { list -> (0 until list.length()).mapNotNull(list::optJSONObject) }.orEmpty()

    private fun JSONObject.words(key: String): String? = if (isNull(key)) null else optString(key).ifBlank { null }
}
