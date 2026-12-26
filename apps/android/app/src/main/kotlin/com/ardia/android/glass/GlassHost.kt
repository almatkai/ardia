package com.ardia.android.glass

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalContext
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.currentCompositionLocalContext
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.clearAndSetSemantics
import com.ardia.design.LocalReduceMotion

@Stable
class GlassEntry internal constructor() {
    internal var locals by mutableStateOf<CompositionLocalContext?>(null)
    internal var content by mutableStateOf<@Composable GlassEntry.() -> Unit>({})
    internal val backdrop = GlassBackdrop()
    internal val motion = Animatable(0f)
    val shown: Float get() = motion.value
    var leaving by mutableStateOf(false)
        internal set
}

@Stable
class GlassHost {
    internal val entries = mutableStateListOf<GlassEntry>()

    internal fun leave(entry: GlassEntry) {
        if (entry.locals == null) entries -= entry else entry.leaving = true
    }

    internal fun covers(entry: GlassEntry): Boolean = entries.lastOrNull().let { it != null && it !== entry }
}

val LocalGlassHost = staticCompositionLocalOf<GlassHost> { error("no glass stage") }

private object GlassMotion {
    const val DAMPING = 0.84f
    const val STIFFNESS = 380f
    const val LEAVE_MS = 150
    const val STILL_MS = 100
}

@Composable
fun GlassStage(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val host = remember { GlassHost() }
    val ground = remember { GlassBackdrop() }
    CompositionLocalProvider(LocalGlassHost provides host) {
        Box(modifier.fillMaxSize()) {
            Box(
                Modifier
                    .fillMaxSize()
                    .glassSource(ground) { host.entries.isNotEmpty() }
                    .then(if (host.entries.any { !it.leaving }) Modifier.clearAndSetSemantics {} else Modifier),
            ) { content() }
            host.entries.forEachIndexed { index, entry ->
                key(entry) { GlassLayer(host, entry, if (index == 0) ground else host.entries[index - 1].backdrop) }
            }
        }
    }
}

@Composable
private fun GlassLayer(host: GlassHost, entry: GlassEntry, under: GlassBackdrop) {
    val locals = entry.locals
    SideEffect { entry.backdrop.under = under }
    if (locals != null) {
        CompositionLocalProvider(locals) {
            val still = LocalReduceMotion.current
            LaunchedEffect(entry.leaving) {
                if (entry.leaving) {
                    entry.motion.animateTo(0f, tween(if (still) GlassMotion.STILL_MS else GlassMotion.LEAVE_MS))
                    host.entries -= entry
                } else {
                    entry.motion.animateTo(1f, if (still) tween(GlassMotion.STILL_MS) else spring(GlassMotion.DAMPING, GlassMotion.STIFFNESS))
                }
            }
            CompositionLocalProvider(LocalGlassBackdrop provides under) {
                Box(
                    Modifier
                        .fillMaxSize()
                        .glassSource(entry.backdrop) { host.covers(entry) }
                        .then(if (entry.leaving) Modifier.clearAndSetSemantics {}.deafened() else Modifier),
                ) { GlassTheme { entry.content(entry) } }
            }
        }
    }
}

private fun Modifier.deafened(): Modifier = pointerInput(Unit) {
    awaitPointerEventScope {
        while (true) awaitPointerEvent(PointerEventPass.Initial).changes.forEach { it.consume() }
    }
}

@Composable
fun GlassOverlay(content: @Composable GlassEntry.() -> Unit) {
    val host = LocalGlassHost.current
    val locals = currentCompositionLocalContext
    val entry = remember { GlassEntry() }
    SideEffect {
        entry.content = content
        entry.locals = locals
    }
    DisposableEffect(host, entry) {
        entry.leaving = false
        host.entries += entry
        onDispose { host.leave(entry) }
    }
}
