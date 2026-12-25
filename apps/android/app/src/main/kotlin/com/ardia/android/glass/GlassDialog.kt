package com.ardia.android.glass

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.dismiss
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.ardia.android.theme.MaterialType
import com.ardia.design.Radius

enum class GlassSlot { None, Confirm, Dismiss }

val LocalGlassSlot = compositionLocalOf { GlassSlot.None }

@Composable
fun GlassDialog(
    onDismissRequest: () -> Unit,
    confirmButton: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    dismissButton: @Composable (() -> Unit)? = null,
    icon: @Composable (() -> Unit)? = null,
    title: @Composable (() -> Unit)? = null,
    text: @Composable (() -> Unit)? = null,
) {
    val focus = LocalFocusManager.current
    LaunchedEffect(Unit) { focus.clearFocus() }
    GlassOverlay { DialogPanel(onDismissRequest, confirmButton, modifier, dismissButton, icon, title, text) }
}

@Composable
private fun GlassEntry.DialogPanel(
    onDismiss: () -> Unit,
    confirmButton: @Composable () -> Unit,
    modifier: Modifier,
    dismissButton: @Composable (() -> Unit)?,
    icon: @Composable (() -> Unit)?,
    title: @Composable (() -> Unit)?,
    text: @Composable (() -> Unit)?,
) {
    val scheme = MaterialTheme.colorScheme
    val dismiss by rememberUpdatedState(onDismiss)
    BackHandler(enabled = !leaving) { dismiss() }
    GlassScrim(this) { dismiss() }
    Box(Modifier.fillMaxSize().systemBarsPadding().imePadding().padding(24.dp), contentAlignment = Alignment.Center) {
        Column(
            modifier
                .widthIn(max = 380.dp)
                .fillMaxWidth()
                .graphicsLayer {
                    val scale = 0.88f + 0.12f * shown
                    scaleX = scale
                    scaleY = scale
                    alpha = (shown * 1.6f).coerceIn(0f, 1f)
                }
                .glassPanel(Radius.sheet, blur = 18.dp)
                .pointerInput(Unit) { detectTapGestures { } }
                .semantics { dismiss { dismiss(); true } }
                .padding(20.dp),
        ) {
            if (icon != null) Box(Modifier.fillMaxWidth().padding(bottom = 12.dp), contentAlignment = Alignment.Center) { icon() }
            if (title != null) {
                CompositionLocalProvider(LocalTextStyle provides MaterialType.titleLarge, LocalContentColor provides scheme.onSurface) {
                    Box(Modifier.fillMaxWidth().padding(horizontal = 4.dp).semantics { heading() }) { title() }
                }
            }
            if (text != null) {
                CompositionLocalProvider(LocalTextStyle provides MaterialType.bodyMedium, LocalContentColor provides scheme.onSurfaceVariant) {
                    Box(Modifier.weight(1f, fill = false).fillMaxWidth().padding(start = 4.dp, end = 4.dp, top = if (title != null) 10.dp else 0.dp)) { text() }
                }
            }
            Row(Modifier.fillMaxWidth().padding(top = 20.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (dismissButton != null) {
                    CompositionLocalProvider(LocalGlassSlot provides GlassSlot.Dismiss) { Box(Modifier.weight(1f), propagateMinConstraints = true) { dismissButton() } }
                }
                CompositionLocalProvider(LocalGlassSlot provides GlassSlot.Confirm) { Box(Modifier.weight(1f), propagateMinConstraints = true) { confirmButton() } }
            }
        }
    }
}
