package com.ardia.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.AirTrafficRule
import com.ardia.android.browse.AirTrafficRules
import com.ardia.android.browse.AirTrafficStore
import com.ardia.android.browse.Browser
import com.ardia.android.spaces.BarSpace
import com.ardia.android.browse.LinkConditionKind
import com.ardia.android.theme.MaterialType
import com.ardia.design.ArdiaSymbols
import com.ardia.design.Corners
import com.ardia.design.Spacing
import com.ardia.android.glass.GlassTextButton
import com.ardia.android.glass.GlassSwitch
import com.ardia.android.glass.GlassField
import com.ardia.android.glass.GlassDialog
import com.ardia.android.glass.GlassChip
import com.ardia.android.glass.GlassButton

object AirTrafficWords {
    const val INCOGNITO = "Incognito"
    const val MISSING_SPACE = "a Space that’s gone"

    fun condition(rule: AirTrafficRule): String {
        val kind = LinkConditionKind.of(rule.condition)
        val text = LinkConditionKind.textOf(rule.condition)
        return when (kind) {
            LinkConditionKind.Any -> "Any link"
            LinkConditionKind.Site -> "Links on $text"
            LinkConditionKind.Pattern -> "Links matching $text"
            LinkConditionKind.Contains -> "Links containing “$text”"
            LinkConditionKind.Equals -> "Exactly $text"
        }
    }

    fun target(rule: AirTrafficRule, spaceNames: Map<String, String>): String = when {
        rule.incognito -> "Opens in $INCOGNITO"
        rule.spaceId != null -> "Opens in ${spaceNames[rule.spaceId] ?: MISSING_SPACE}"
        else -> "Opens normally"
    }

    fun placeholder(kind: LinkConditionKind): String = when (kind) {
        LinkConditionKind.Any -> ""
        LinkConditionKind.Site -> "example.com"
        LinkConditionKind.Pattern -> "*://*.example.com/*"
        LinkConditionKind.Contains -> "docs"
        LinkConditionKind.Equals -> "https://example.com/page"
    }
}

data class RuleDraft(
    val id: String?,
    val kind: LinkConditionKind,
    val text: String,
    val spaceId: String?,
    val incognito: Boolean,
    val enabled: Boolean = true,
) {
    fun rule(): AirTrafficRule = AirTrafficRule(id.orEmpty(), enabled, kind.condition(text), spaceId.takeUnless { incognito }, incognito)

    fun problem(): String? = AirTrafficRules.problem(rule())

    companion object {
        fun blank(): RuleDraft = RuleDraft(null, LinkConditionKind.Site, "", spaceId = null, incognito = true)

        fun of(rule: AirTrafficRule): RuleDraft =
            RuleDraft(rule.id, LinkConditionKind.of(rule.condition), LinkConditionKind.textOf(rule.condition), rule.spaceId, rule.incognito, rule.enabled)
    }
}

@Composable
fun AirTrafficPane(browser: Browser, onClose: () -> Unit) {
    val store = browser.airTraffic
    val rules by store.rules.collectAsState()
    val lineup by browser.spaces.lineup.collectAsState()
    val spaceNames = remember(lineup) { lineup.spaces.associate { it.id to it.name.ifBlank { "Untitled Space" } } }
    var draft by remember { mutableStateOf<RuleDraft?>(null) }
    BackHandler { if (draft != null) draft = null else onClose() }
    val scheme = MaterialTheme.colorScheme
    GlassRoom(
        title = "Air Traffic Control",
        onBack = onClose,
        actions = if (store.isFull) null else ({ BarIconButton(ArdiaSymbols.plus, "Add Rule", { draft = RuleDraft.blank() }, tint = scheme.onSurface) }),
    ) { room -> Column(Modifier.widthIn(max = RoomSize.wide).fillMaxSize().padding(top = room.calculateTopPadding())) {
        Text(
            "Links you open from other apps follow the first rule that matches.",
            modifier = Modifier.padding(horizontal = Spacing.page, vertical = Spacing.tight),
            style = MaterialType.bodyMedium,
            color = scheme.onSurfaceVariant,
        )
        Box(Modifier.weight(1f)) {
            if (rules.isEmpty()) {
                EmptyState(ArdiaSymbols.paperplaneFill, "No Rules Yet", "Send links from chosen sites to a Space or Incognito.") {
                    GlassButton(onClick = { draft = RuleDraft.blank() }) { Text("Add Rule") }
                }
            } else {
                LazyColumn(Modifier.fillMaxSize(), contentPadding = PaddingValues(bottom = room.calculateBottomPadding())) {
                    itemsIndexed(rules, key = { _, rule -> rule.id }) { index, rule ->
                        RuleRow(rule, spaceNames, Modifier.glassSegment(index, rules.size), onEdit = { draft = RuleDraft.of(rule) }, onToggle = { store.setEnabled(rule.id, it) })
                    }
                }
            }
        }
    } }
    draft?.let { current ->
        RuleEditor(
            draft = current,
            spaces = lineup.spaces,
            onChange = { draft = it },
            onSave = { if (save(store, current)) draft = null },
            onDelete = current.id?.let { id -> { store.delete(id); draft = null } },
            onDismiss = { draft = null },
        )
    }
}

private fun save(store: AirTrafficStore, draft: RuleDraft): Boolean {
    if (draft.problem() != null) return false
    val rule = draft.rule()
    return if (draft.id == null) store.add(rule.condition, rule.spaceId, rule.incognito) != null else store.update(rule)
}

@Composable
private fun RuleRow(rule: AirTrafficRule, spaceNames: Map<String, String>, modifier: Modifier, onEdit: () -> Unit, onToggle: (Boolean) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Row(
        modifier.fillMaxWidth().clickable(role = Role.Button, onClick = onEdit).padding(horizontal = Spacing.page, vertical = Spacing.small),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(Spacing.page),
    ) {
        Symbol(if (rule.incognito) ArdiaSymbols.eyes else ArdiaSymbols.squareOnSquare, tint = scheme.onSurfaceVariant)
        Column(Modifier.weight(1f)) {
            Text(AirTrafficWords.condition(rule), style = MaterialType.bodyLarge, color = scheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(AirTrafficWords.target(rule, spaceNames), style = MaterialType.bodyMedium, color = scheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        GlassSwitch(checked = rule.enabled, onCheckedChange = onToggle)
    }
}

@Composable
private fun RuleEditor(
    draft: RuleDraft,
    spaces: List<BarSpace>,
    onChange: (RuleDraft) -> Unit,
    onSave: () -> Unit,
    onDelete: (() -> Unit)?,
    onDismiss: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val problem = remember(draft) { draft.problem() }
    val textProblem = problem?.takeIf { it != AirTrafficRules.TARGET_MISSING && draft.text.isNotEmpty() }
    GlassDialog(
        onDismissRequest = onDismiss,
        title = { Text(if (draft.id == null) "New Rule" else "Edit Rule", style = MaterialType.titleLarge) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(Spacing.small)) {
                Text("When a link matches", style = MaterialType.titleSmall, color = scheme.primary)
                ChoiceChips(LinkConditionKind.entries.map { it.label to (it == draft.kind) }) { index ->
                    onChange(draft.copy(kind = LinkConditionKind.entries[index]))
                }
                if (draft.kind.needsText) {
                    GlassField(
                        value = draft.text,
                        onValueChange = { onChange(draft.copy(text = it)) },
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                        shape = Corners.field,
                        placeholder = { Text(AirTrafficWords.placeholder(draft.kind)) },
                        isError = textProblem != null,
                        supportingText = textProblem?.let { words -> { Text(words) } },
                    )
                }
                Text("Open it in", style = MaterialType.titleSmall, color = scheme.primary)
                val targets = listOf(AirTrafficWords.INCOGNITO to draft.incognito) + spaces.map { it.name.ifBlank { "Untitled Space" } to (!draft.incognito && draft.spaceId == it.id) }
                ChoiceChips(targets) { index ->
                    onChange(if (index == 0) draft.copy(incognito = true, spaceId = null) else draft.copy(incognito = false, spaceId = spaces[index - 1].id))
                }
                if (spaces.isEmpty()) Text("Turn on Sync to route links into your Spaces.", style = MaterialType.bodySmall, color = scheme.onSurfaceVariant)
            }
        },
        confirmButton = { GlassTextButton(onClick = onSave, enabled = problem == null) { Text("Save") } },
        dismissButton = {
            Row {
                if (onDelete != null) GlassTextButton(onClick = onDelete, danger = true) { Text("Delete") }
                GlassTextButton(onClick = onDismiss) { Text("Cancel") }
            }
        },
    )
}

@Composable
private fun ChoiceChips(options: List<Pair<String, Boolean>>, onPick: (Int) -> Unit) {
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(Spacing.tight)) {
        options.forEachIndexed { index, (label, selected) ->
            GlassChip(selected = selected, onClick = { onPick(index) }, label = { Text(label, maxLines = 1) })
        }
    }
}
