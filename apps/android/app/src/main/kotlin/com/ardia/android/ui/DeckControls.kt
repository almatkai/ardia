package com.ardia.android.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import com.ardia.android.browse.Browser
import com.ardia.android.browse.SearchOrigin
import com.ardia.android.glass.glassFade
import com.ardia.android.theme.GlassInk
import com.ardia.design.ArdiaSymbols

@Composable
internal fun DeckControls(browser: Browser, searchable: Boolean, passing: Boolean, onSearch: () -> Unit, modifier: Modifier = Modifier) {
    val dark = glassDark()
    GlassBarRow(browser, SearchOrigin.Deck, passing, modifier) {
        Box(
            Modifier
                .fillMaxSize()
                .clickable(remember { MutableInteractionSource() }, null, enabled = searchable, role = Role.Button, onClick = onSearch)
                .semantics { contentDescription = DeckMenuWords.search },
        ) {
            FaceLabel(dark, Modifier.glassFade { if (searchable) 1f else 0.45f }, DeckMenuWords.search) {
                Symbol(ArdiaSymbols.magnifyingglass, size = Bar.fieldIcon, tint = GlassInk.quietInk(dark))
            }
        }
    }
}
