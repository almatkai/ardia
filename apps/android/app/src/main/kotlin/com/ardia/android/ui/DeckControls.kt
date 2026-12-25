package com.ardia.android.ui

import com.ardia.android.glass.glassFade
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.onLongClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.ardia.android.browse.Browser
import com.ardia.android.browse.SearchOrigin
import com.ardia.android.glass.glassPanel
import com.ardia.android.glass.glassTouch
import com.ardia.android.glass.rememberGlassTouch
import com.ardia.android.theme.MaterialType
import com.ardia.design.ArdiaSymbols
import com.ardia.design.LocalReduceMotion
import com.ardia.design.Radius
import com.ardia.mobile.Tab
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.padding

@Composable
internal fun DeckControls(
    browser: Browser,
    incognito: Boolean,
    closable: Boolean,
    privateCount: Int,
    canReopen: Boolean,
    onCloseAll: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val scheme = MaterialTheme.colorScheme
    var incognitoMenu by remember { mutableStateOf(false) }
    var plusMenu by remember { mutableStateOf(false) }
    Row(modifier.fillMaxWidth().height(Bar.height), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
        Box {
            DeckRound(
                label = "Incognito, ${if (incognito) "On" else "Off"}",
                onClick = browser::toggleDeckIncognito,
                onHold = if (privateCount > 0) ({ incognitoMenu = true }) else null,
            ) { IncognitoMark(Bar.icon, if (incognito) scheme.primary else scheme.onSurface, closed = incognito) }
            ExpressiveMenu(expanded = incognitoMenu, onDismissRequest = { incognitoMenu = false }) {
                menuItem(text = { Text("Close Incognito Tabs", color = scheme.error) }, leadingIcon = { Symbol(ArdiaSymbols.xmark, tint = scheme.error) }, onClick = {
                    incognitoMenu = false
                    browser.closeIncognito()
                })
            }
        }
        DeckClose(closable, onCloseAll)
        Box {
            DeckRound(
                label = if (incognito) "New Incognito Tab" else "New Tab",
                onClick = browser::newTab,
                onHold = { plusMenu = true },
                modifier = Modifier.searchAnchor(SearchOrigin.Deck),
            ) { Symbol(ArdiaSymbols.plus, tint = scheme.onSurface) }
            ExpressiveMenu(expanded = plusMenu, onDismissRequest = { plusMenu = false }) {
                if (incognito) {
                    menuItem(text = { Text("New Tab") }, leadingIcon = { Symbol(ArdiaSymbols.plus) }, onClick = { plusMenu = false; browser.newRegularTab() })
                } else {
                    menuItem(text = { Text("New Incognito Tab") }, leadingIcon = { Symbol(ArdiaSymbols.eyes) }, onClick = { plusMenu = false; browser.newIncognitoTab() })
                }
                if (canReopen && !incognito) menuItem(text = { Text("Reopen Closed Tab") }, leadingIcon = { Symbol(ArdiaSymbols.arrowUturnBackward) }, onClick = { plusMenu = false; browser.reopenLastClosed() })
            }
        }
    }
}

private val CLOSE_HEIGHT = 32.dp

@Composable
private fun DeckClose(enabled: Boolean, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val touch = rememberGlassTouch()
    Box(
        Modifier
            .height(Bar.height)
            .clickable(source, null, enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            Modifier
                .height(CLOSE_HEIGHT)
                .glassFade { if (enabled) 1f else 0.5f }
                .glassTouch(touch, LocalReduceMotion.current, vertical = false)
                .glassPanel(CLOSE_HEIGHT / 2, blur = 8.dp, panel = false, touch = touch)
                .padding(horizontal = 14.dp),
            contentAlignment = Alignment.Center,
        ) { Text(DeckMenuWords.closeAll, style = MaterialType.labelMedium, color = MaterialTheme.colorScheme.error) }
    }
}

@Composable
private fun DeckRound(label: String, onClick: () -> Unit, onHold: (() -> Unit)?, modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit) {
    val haptics = LocalHapticFeedback.current
    val touch = rememberGlassTouch()
    Box(
        modifier
            .size(Bar.height)
            .glassTouch(touch, LocalReduceMotion.current, vertical = false)
            .glassPanel(Radius.panel, blur = 8.dp, panel = false, touch = touch)
            .combinedClickable(
                role = Role.Button,
                onClick = onClick,
                onLongClick = onHold?.let { hold ->
                    {
                        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                        hold()
                    }
                },
            )
            .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
        content = content,
    )
}
