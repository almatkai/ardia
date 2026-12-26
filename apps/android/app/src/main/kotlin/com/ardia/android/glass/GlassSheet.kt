package com.ardia.android.glass

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.dismiss
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import com.ardia.android.theme.GlassInk
import com.ardia.design.Corners
import com.ardia.design.Radius
import kotlin.math.max
import kotlin.math.roundToInt
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

object GlassSheetSize {
    val margin = 8.dp
    val most = 560.dp
    val topGap = 12.dp
    val dismissAfter = 110.dp
    val flick = 700.dp
    const val PEEK = 0.62f
}

@Composable
fun GlassSheet(onDismissRequest: () -> Unit, peek: Float = GlassSheetSize.PEEK, content: @Composable ColumnScope.() -> Unit) {
    val focus = LocalFocusManager.current
    LaunchedEffect(Unit) { focus.clearFocus() }
    GlassOverlay { SheetPanel(onDismissRequest, peek, content) }
}

@Composable
internal fun GlassScrim(entry: GlassEntry, onDismiss: () -> Unit) {
    Box(
        Modifier
            .fillMaxSize()
            .drawBehind { drawRect(GlassInk.scrim, alpha = entry.shown.coerceIn(0f, 1f)) }
            .pointerInput(onDismiss) { detectTapGestures { onDismiss() } }
            .semantics {
                contentDescription = "Close"
                onClick { onDismiss(); true }
            },
    )
}

internal class SheetPull(private val scope: CoroutineScope, private val density: Density, val low: Float, val high: Float, private val dismiss: () -> Unit) : NestedScrollConnection {
    val cap = Animatable(low)
    val drop = Animatable(0f)
    var height by mutableIntStateOf(0)

    fun pull(y: Float): Float {
        if (y < 0f) {
            val raised = max(y, -drop.targetValue)
            if (raised != 0f) set(drop, drop.targetValue + raised)
            val left = y - raised
            val grows = if (left < 0f && height >= cap.targetValue - 1f) (-left).coerceAtMost(high - cap.targetValue) else 0f
            if (grows > 0f) set(cap, cap.targetValue + grows)
            return raised - grows
        }
        val shrinks = if (drop.targetValue == 0f && height > low) y.coerceAtMost(height - low) else 0f
        if (shrinks > 0f) set(cap, height - shrinks)
        val lowered = y - shrinks
        if (lowered > 0f) set(drop, drop.targetValue + lowered)
        return y
    }

    private fun set(motion: Animatable<Float, *>, to: Float) {
        scope.launch { motion.snapTo(to) }
    }

    fun settle(velocity: Float) {
        val flick = with(density) { GlassSheetSize.flick.toPx() }
        val far = with(density) { GlassSheetSize.dismissAfter.toPx() }
        if (drop.value > 0f && (velocity > flick || drop.value > far && velocity > -flick)) {
            dismiss()
            return
        }
        val spec = spring<Float>(dampingRatio = 0.9f, stiffness = 420f)
        scope.launch { drop.animateTo(0f, spec) }
        val to = if (velocity < -flick) high else if (velocity > flick) low else if (cap.value - low > (high - low) / 2f) high else low
        if (cap.value > low) scope.launch { cap.animateTo(to, spec) }
    }

    private val moved: Boolean get() = drop.value > 0f || cap.value > low && cap.value < high

    override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset =
        if (source == NestedScrollSource.UserInput && available.y < 0f) Offset(0f, pull(available.y)) else Offset.Zero

    override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset =
        if (source == NestedScrollSource.UserInput && available.y > 0f) Offset(0f, pull(available.y)) else Offset.Zero

    override suspend fun onPreFling(available: Velocity): Velocity {
        if (!moved) return Velocity.Zero
        settle(available.y)
        return available
    }
}

@Composable
private fun GlassEntry.SheetPanel(onDismiss: () -> Unit, peek: Float, content: @Composable ColumnScope.() -> Unit) {
    val density = LocalDensity.current
    val scope = rememberCoroutineScope()
    val dismiss by rememberUpdatedState(onDismiss)
    val scheme = MaterialTheme.colorScheme
    BackHandler(enabled = !leaving) { dismiss() }
    GlassScrim(this) { dismiss() }
    BoxWithConstraints(Modifier.fillMaxSize(), contentAlignment = Alignment.BottomCenter) {
        val margin = with(density) { GlassSheetSize.margin.toPx() }
        val top = WindowInsets.statusBars.getTop(density) + with(density) { GlassSheetSize.topGap.toPx() }
        val foot = max(max(WindowInsets.navigationBars.getBottom(density) - margin / 2f, margin), WindowInsets.ime.getBottom(density) + margin)
        val high = (constraints.maxHeight - top - foot).coerceAtLeast(1f)
        val low = (constraints.maxHeight * peek).coerceAtMost(high)
        val sheet = remember(high, low) { SheetPull(scope, density, low, high) { dismiss() } }
        val drag = rememberDraggableState { sheet.pull(it) }
        Column(
            Modifier
                .offset { IntOffset(0, (sheet.drop.value - foot + (1f - shown) * (sheet.height + foot)).roundToInt()) }
                .padding(horizontal = GlassSheetSize.margin)
                .widthIn(max = GlassSheetSize.most)
                .fillMaxWidth()
                .heightIn(max = with(density) { sheet.cap.value.toDp() })
                .onSizeChanged { sheet.height = it.height }
                .glassPanel(Radius.sheet, blur = 18.dp)
                .pointerInput(Unit) { detectTapGestures { } }
                .nestedScroll(sheet)
                .draggable(drag, Orientation.Vertical, onDragStopped = { sheet.settle(it) })
                .consumeWindowInsets(WindowInsets.navigationBars)
                .semantics { dismiss { dismiss(); true } },
        ) {
            Box(Modifier.fillMaxWidth().padding(top = 8.dp, bottom = 4.dp).clearAndSetSemantics {}, contentAlignment = Alignment.Center) {
                Box(Modifier.size(36.dp, 5.dp).clip(Corners.pill).background(scheme.onSurface.copy(alpha = 0.28f)))
            }
            content()
        }
    }
}
