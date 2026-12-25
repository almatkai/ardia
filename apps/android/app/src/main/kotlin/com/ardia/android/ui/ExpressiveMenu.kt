package com.ardia.android.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.BiasAlignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.dismiss
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.toSize
import com.ardia.android.glass.GlassEntry
import com.ardia.android.glass.GlassOverlay
import com.ardia.android.glass.glassPanel
import com.ardia.android.theme.MaterialType
import com.ardia.design.ArdiaSymbols
import com.ardia.design.Corners
import com.ardia.design.Radius
import kotlin.math.max
import kotlin.math.roundToInt

internal class MenuItems {
    private val groups = mutableListOf<MutableList<@Composable () -> Unit>>()

    fun nextGroup() {
        groups.add(mutableListOf())
    }

    fun menuItem(
        text: @Composable () -> Unit,
        onClick: () -> Unit,
        leadingIcon: @Composable (() -> Unit)? = null,
        enabled: Boolean = true,
        selected: Boolean? = null,
    ) {
        if (groups.isEmpty()) nextGroup()
        groups.last().add { MenuLine(text, onClick, leadingIcon, enabled, selected) }
    }

    @Composable
    fun Content() {
        Column(Modifier.verticalScroll(rememberScrollState()).padding(MenuSize.pad)) {
            groups.filter { it.isNotEmpty() }.forEachIndexed { index, items ->
                if (index > 0) {
                    Box(Modifier.padding(horizontal = 12.dp, vertical = 5.dp).fillMaxWidth().height(1.dp).background(MaterialTheme.colorScheme.outlineVariant))
                }
                items.forEach { it() }
            }
        }
    }
}

private object MenuSize {
    val least = 212.dp
    val most = 300.dp
    val row = 46.dp
    val pad = 6.dp
    val gap = 6.dp
    val edge = 8.dp
    val seed = 48.dp
    val smallAnchor = 120.dp
}

@Composable
private fun MenuLine(text: @Composable () -> Unit, onClick: () -> Unit, leadingIcon: @Composable (() -> Unit)?, enabled: Boolean, selected: Boolean?) {
    val scheme = MaterialTheme.colorScheme
    Row(
        Modifier
            .fillMaxWidth()
            .clip(Corners.of(Radius.panel - MenuSize.pad))
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .then(if (selected != null) Modifier.semantics { this.selected = selected } else Modifier)
            .heightIn(min = MenuSize.row)
            .alpha(if (enabled) 1f else 0.38f)
            .padding(horizontal = 14.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        if (leadingIcon != null || selected != null) {
            Box(Modifier.size(22.dp), contentAlignment = Alignment.Center) {
                CompositionLocalProvider(LocalContentColor provides scheme.onSurfaceVariant) {
                    if (selected == true) Symbol(ArdiaSymbols.checkmark, size = 18.dp, tint = scheme.primary) else leadingIcon?.invoke()
                }
            }
        }
        CompositionLocalProvider(LocalTextStyle provides MaterialType.bodyLarge, LocalContentColor provides scheme.onSurface) {
            Box(Modifier.weight(1f)) { text() }
        }
    }
}

@Composable
internal fun ExpressiveMenu(expanded: Boolean, onDismissRequest: () -> Unit, tint: Color? = null, content: MenuItems.() -> Unit) {
    if (!expanded) return
    var anchor by remember { mutableStateOf<Rect?>(null) }
    Layout(
        content = {},
        modifier = Modifier.onGloballyPositioned { placed -> anchor = placed.parentLayoutCoordinates?.rootRect() },
    ) { _, _ -> layout(0, 0) {} }
    GlassOverlay { anchor?.let { MenuPanel(it, onDismissRequest, tint, content) } }
}

internal data class MenuPlace(val frame: Rect, val towardEnd: Boolean, val above: Boolean)

internal fun placeMenu(anchor: Rect, size: Size, stage: Rect, gap: Float): MenuPlace {
    val towardEnd = anchor.center.x > stage.center.x
    val x = (if (towardEnd) anchor.right - size.width else anchor.left).coerceIn(stage.left, max(stage.left, stage.right - size.width))
    val below = anchor.bottom + gap
    val over = anchor.top - gap - size.height
    val fitsBelow = below + size.height <= stage.bottom
    val above = !fitsBelow && over >= stage.top
    val wanted = if (fitsBelow) below else if (above) over else anchor.center.y - size.height / 2f
    val y = wanted.coerceIn(stage.top, max(stage.top, stage.bottom - size.height))
    return MenuPlace(Rect(x, y, x + size.width, y + size.height), towardEnd, above)
}

@Composable
private fun GlassEntry.MenuPanel(anchor: Rect, onDismiss: () -> Unit, tint: Color?, content: MenuItems.() -> Unit) {
    val density = LocalDensity.current
    val top = WindowInsets.statusBars.getTop(density)
    val bottom = WindowInsets.navigationBars.getBottom(density)
    var size by remember { mutableStateOf(IntSize.Zero) }
    BackHandler(enabled = !leaving, onBack = onDismiss)
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .pointerInput(onDismiss) { detectTapGestures { onDismiss() } }
            .semantics {
                contentDescription = "Close"
                onClick { onDismiss(); true }
            },
    ) {
        val edge = with(density) { MenuSize.edge.toPx() }
        val stage = Rect(edge, top + edge, constraints.maxWidth - edge, constraints.maxHeight - bottom - edge)
        val place = placeMenu(anchor, size.toSize(), stage, with(density) { MenuSize.gap.toPx() })
        val seed = with(density) { MenuSize.seed.toPx() }
        val small = with(density) { MenuSize.smallAnchor.toPx() }
        val from = if (anchor.width <= small && anchor.height <= small) {
            anchor
        } else {
            val left = if (place.towardEnd) place.frame.right - seed else place.frame.left
            val upper = if (place.above) place.frame.bottom - seed else place.frame.top
            Rect(left, upper, left + seed, upper + seed)
        }
        Box(
            Modifier
                .layout { measurable, constraints ->
                    val at = lerp(from, place.frame, shown)
                    val placed = measurable.measure(Constraints.fixed(max(1, at.width.roundToInt()), max(1, at.height.roundToInt())))
                    layout(constraints.maxWidth, constraints.maxHeight) { placed.place(at.left.roundToInt(), at.top.roundToInt()) }
                }
                .graphicsLayer { alpha = if (size == IntSize.Zero) 0f else (shown * 3f).coerceIn(0f, 1f) }
                .glassPanel(Radius.panel, tint = tint)
                .pointerInput(Unit) { detectTapGestures { } },
        ) {
            Box(
                Modifier
                    .wrapContentSize(BiasAlignment(if (place.towardEnd) 1f else -1f, if (place.above) 1f else -1f), unbounded = true)
                    .widthIn(min = MenuSize.least, max = MenuSize.most)
                    .width(IntrinsicSize.Max)
                    .heightIn(max = with(density) { stage.height.toDp() })
                    .onSizeChanged { size = it }
                    .graphicsLayer { alpha = ((shown - 0.35f) / 0.65f).coerceIn(0f, 1f) }
                    .semantics {
                        paneTitle = "Menu"
                        dismiss { onDismiss(); true }
                    },
            ) { MenuItems().apply(content).Content() }
        }
    }
}
