package com.ardia.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.browse.createTabGroup
import com.ardia.android.spaces.BarProfile
import com.ardia.android.spaces.BarSpace
import com.ardia.android.spaces.SpaceBook
import com.ardia.android.telemetry.Counted
import com.ardia.android.telemetry.NativeTelemetry
import com.ardia.android.theme.GlassInk
import com.ardia.android.theme.MaterialType
import com.ardia.design.Corners
import com.ardia.design.LocalReduceMotion
import com.ardia.design.Radius

@Composable
private fun NameField(value: String, label: String, dark: Boolean, onDone: () -> Unit, onChange: (String) -> Unit) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    Box(
        Modifier.fillMaxWidth().height(52.dp).clip(Corners.pill).background(GlassInk.well(dark)).padding(horizontal = 18.dp),
        contentAlignment = Alignment.CenterStart,
    ) {
        if (value.isEmpty()) Text(label, style = MaterialType.bodyLarge, color = GlassInk.quietInk(dark))
        BasicTextField(
            value = value,
            onValueChange = { onChange(it.take(SpaceBook.MOST_NAME)) },
            singleLine = true,
            textStyle = MaterialType.bodyLarge.copy(color = GlassInk.ink(dark)),
            cursorBrush = SolidColor(GlassInk.ink(dark)),
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Words, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { onDone() }),
            modifier = Modifier.fillMaxWidth().focusRequester(focus),
            decorationBox = fieldLabel(label),
        )
    }
}

@Composable
private fun Swatches(chosen: String, dark: Boolean, onChoose: (String) -> Unit) {
    Row(Modifier.fillMaxWidth().padding(vertical = 10.dp), horizontalArrangement = Arrangement.SpaceBetween) {
        GlassInk.swatches.forEach { key ->
            val on = key == chosen
            Box(
                Modifier
                    .weight(1f)
                    .height(44.dp)
                    .clickable(role = Role.RadioButton) { onChoose(key) }
                    .semantics {
                        contentDescription = key.replaceFirstChar(Char::uppercase)
                        selected = on
                    },
                contentAlignment = Alignment.Center,
            ) {
                Box(
                    Modifier
                        .size(32.dp)
                        .then(if (on) Modifier.border(2.dp, GlassInk.ink(dark), CircleShape) else Modifier)
                        .padding(if (on) 4.dp else 2.dp)
                        .clip(CircleShape)
                        .background(GlassInk.toneOf(key)),
                )
            }
        }
    }
}

@Composable
private fun IconChoices(chosen: String, color: String, dark: Boolean, onChoose: (String) -> Unit) {
    val tone = GlassInk.toneOf(color)
    SpaceIcons.choices.chunked(6).forEach { line ->
        Row(Modifier.fillMaxWidth()) {
            line.forEach { name ->
                val icon = SpaceIcons.named(name) ?: return@forEach
                val on = name == chosen
                Box(
                    Modifier
                        .weight(1f)
                        .height(48.dp)
                        .clickable(role = Role.RadioButton) { onChoose(name) }
                        .semantics {
                            contentDescription = name.removeSuffix(".fill").replace('.', ' ').replaceFirstChar(Char::uppercase)
                            selected = on
                        },
                    contentAlignment = Alignment.Center,
                ) {
                    Box(Modifier.size(40.dp).clip(CircleShape).background(if (on) GlassInk.symbolWell(tone) else Color.Transparent), contentAlignment = Alignment.Center) {
                        Symbol(icon, size = 22.dp, tint = if (on) GlassInk.symbolOn(tone, dark) else GlassInk.quietInk(dark))
                    }
                }
            }
        }
    }
}

@Composable
private fun WideButton(text: String, dark: Boolean, modifier: Modifier, danger: Boolean = false, strong: Boolean = false, onPress: () -> Unit) {
    val ink = when {
        danger -> GlassInk.danger(dark)
        strong -> GlassInk.ink(!dark)
        else -> GlassInk.ink(dark)
    }
    Box(
        modifier
            .heightIn(min = 50.dp)
            .clip(Corners.of(Radius.panel))
            .background(if (strong) GlassInk.ink(dark) else GlassInk.well(dark))
            .clickable(role = Role.Button, onClick = onPress)
            .padding(horizontal = 14.dp, vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) { Text(text, style = MaterialType.titleSmall, color = ink, textAlign = TextAlign.Center) }
}

@Composable
private fun EditorButtons(dark: Boolean, done: String, onDone: () -> Unit, onCancel: () -> Unit, deleteWarning: String?, onDelete: () -> Unit) {
    var sure by remember { mutableStateOf(false) }
    if (sure && deleteWarning != null) {
        Text(deleteWarning, Modifier.fillMaxWidth().padding(start = 11.dp, end = 11.dp, top = 12.dp), style = MaterialType.bodyMedium, color = GlassInk.ink(dark))
    }
    Row(Modifier.fillMaxWidth().padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        if (sure) {
            WideButton("Keep", dark, Modifier.weight(1f)) { sure = false }
            WideButton("Delete", dark, Modifier.weight(1f), danger = true, onPress = onDelete)
        } else {
            if (deleteWarning != null) WideButton("Delete", dark, Modifier.weight(1f), danger = true) { sure = true } else WideButton("Cancel", dark, Modifier.weight(1f), onPress = onCancel)
            WideButton(done, dark, Modifier.weight(1f), strong = true, onPress = onDone)
        }
    }
}

private fun warningFor(browser: Browser, space: BarSpace): String? {
    if (!browser.spaces.canDelete(space)) return null
    val count = browser.spaces.tabsIn(setOf(space.id)).size
    val shelter = browser.spaces.lineup.value.profileOf(space.id).spaces.first { it.id != space.id }.name
    return if (count == 0) "Delete ${space.name}?" else "Delete ${space.name}? Its ${GlassBarWords.tabCount(count)} will move to $shelter."
}

private fun warningFor(browser: Browser, profile: BarProfile): String? {
    if (!browser.spaces.canDelete(profile)) return null
    val count = browser.spaces.tabsIn(profile.spaces.map { it.id }.toSet()).size
    val tabs = if (count == 0) "" else " its ${GlassBarWords.tabCount(count)},"
    return "Delete ${profile.name}? This removes its spaces,$tabs and signs you out of its sites."
}

@Composable
internal fun SpaceEditor(browser: Browser, state: GlassBarState, panel: GlassPanel.EditSpace, dark: Boolean) {
    val editing = panel.space
    val still = LocalReduceMotion.current
    var name by remember(panel) { mutableStateOf(editing?.name.orEmpty()) }
    var color by remember(panel) { mutableStateOf(editing?.color ?: browser.spaces.current.color?.takeIf { it in GlassInk.swatches } ?: "blue") }
    var icon by remember(panel) { mutableStateOf(editing?.icon ?: "star.fill") }
    val done: () -> Unit = {
        state.close()
        if (editing != null) {
            browser.spaces.changeSpace(editing.id, name, color, icon)
        } else {
            val id = browser.spaces.createSpace(name, color, icon)
            NativeTelemetry.count(Counted.SpacesCreated)
            browser.spaces.lineup.value.space(id)?.let { state.goTo(browser, it, down = true, still = still, profileChange = false) }
        }
    }
    Column(Modifier.verticalScroll(rememberScrollState())) {
        GlassHeader(if (editing == null) "New space" else "Edit space", dark, browser.spaces.lineup.value.profileOf(editing?.id ?: browser.spaces.current.id).name) {
            SpaceMark(BarSpace("draft", "", name, color, icon, onPhone = true), dark, 32.dp)
        }
        NameField(name, "Space name", dark, done) { name = it }
        Swatches(color, dark) { color = it }
        IconChoices(icon, color, dark) { icon = it }
        EditorButtons(dark, if (editing == null) "Create" else "Save", done, state::close, editing?.let { warningFor(browser, it) }) {
            state.close()
            editing?.let(browser::deleteSpace)
        }
    }
}

@Composable
internal fun ProfileEditor(browser: Browser, state: GlassBarState, panel: GlassPanel.EditProfile, dark: Boolean) {
    val editing = panel.profile
    val still = LocalReduceMotion.current
    var name by remember(panel) { mutableStateOf(editing?.name.orEmpty()) }
    var color by remember(panel) { mutableStateOf(editing?.color ?: "green") }
    val done: () -> Unit = {
        state.close()
        if (editing != null) {
            browser.spaces.changeProfile(editing.id, name, color)
        } else {
            val space = browser.spaces.createProfile(name, color)
            NativeTelemetry.count(Counted.ProfilesCreated)
            browser.spaces.lineup.value.space(space)?.let { state.goTo(browser, it, down = true, still = still, profileChange = true) }
        }
    }
    Column(Modifier.verticalScroll(rememberScrollState())) {
        GlassHeader(if (editing == null) "New profile" else "Edit profile", dark) {
            ProfileBadge(BarProfile("draft", name, color, onPhone = true, emptyList()), 32.dp)
        }
        NameField(name, "Profile name", dark, done) { name = it }
        Swatches(color, dark) { color = it }
        if (editing == null) {
            Text("Sites you sign in to here stay separate from your other profiles.", Modifier.padding(horizontal = 11.dp), style = MaterialType.bodyMedium, color = GlassInk.quietInk(dark))
        }
        EditorButtons(dark, if (editing == null) "Create" else "Save", done, state::close, editing?.let { warningFor(browser, it) }) {
            state.close()
            editing?.let(browser::deleteProfile)
        }
    }
}

@Composable
internal fun FolderEditor(browser: Browser, state: GlassBarState, panel: GlassPanel.NewFolder, dark: Boolean) {
    var name by remember(panel) { mutableStateOf("") }
    val done: () -> Unit = {
        if (browser.createTabGroup(name.trim().ifEmpty { "Folder" }, listOf(panel.tabId))) {
            state.open(GlassPanel.Tabs)
        } else {
            state.close()
            browser.notice("The folder couldn’t be created")
        }
    }
    Column {
        GlassHeader("New folder", dark) { Symbol(com.ardia.design.ArdiaSymbols.folderFill, size = 24.dp, tint = GlassInk.ink(dark)) }
        NameField(name, "Folder name", dark, done) { name = it }
        Text("The current tab goes in first.", Modifier.padding(start = 11.dp, end = 11.dp, top = 10.dp), style = MaterialType.bodyMedium, color = GlassInk.quietInk(dark))
        EditorButtons(dark, "Create", done, state::close, null) {}
    }
}
