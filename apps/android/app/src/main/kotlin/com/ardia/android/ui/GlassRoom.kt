package com.ardia.android.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.ardia.android.glass.GlassBackdrop
import com.ardia.android.glass.GlassTheme
import com.ardia.android.glass.LocalGlassBackdrop
import com.ardia.android.glass.glassPanel
import com.ardia.android.glass.glassPlate
import com.ardia.android.glass.glassSource
import com.ardia.android.glass.glassTouch
import com.ardia.android.glass.rememberGlassTouch
import com.ardia.android.theme.GlassInk
import com.ardia.android.theme.LocalAppDark
import com.ardia.android.theme.LocalShownTheme
import com.ardia.android.theme.MaterialType
import com.ardia.design.ArdiaSymbols
import com.ardia.design.Corners
import com.ardia.design.LocalArdiaDarkTheme
import com.ardia.design.LocalProfileLook
import com.ardia.design.LocalReduceMotion
import com.ardia.design.Radius
import com.ardia.design.Spacing

object RoomSize {
    val head = 64.dp
    val button = 44.dp
    val footGap = 12.dp
    val tabInset = 4.dp
    val wide = 840.dp
}

val LocalRoomPadding = compositionLocalOf { PaddingValues() }

@Composable
fun GlassGround(modifier: Modifier = Modifier) {
    ClassicDeckBackdrop(LocalProfileLook.current, LocalAppDark.current, LocalShownTheme.current, modifier.fillMaxSize())
}

@Composable
fun GlassRoom(
    title: String,
    onBack: (() -> Unit)?,
    backLabel: String = "Back",
    actions: (@Composable RowScope.() -> Unit)? = null,
    search: (@Composable RowScope.() -> Unit)? = null,
    foot: (@Composable () -> Unit)? = null,
    ground: @Composable () -> Unit = { GlassGround() },
    content: @Composable (PaddingValues) -> Unit,
) {
    val backdrop = remember { GlassBackdrop() }
    val status = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()
    val low = WindowInsets.navigationBars.union(WindowInsets.ime).asPaddingValues().calculateBottomPadding()
    val padding = PaddingValues(top = status + RoomSize.head, bottom = low + if (foot != null) Bar.height + RoomSize.footGap * 2 else Spacing.page)
    val topPx = with(LocalDensity.current) { (status + RoomSize.head).toPx() }
    GlassTheme {
        CompositionLocalProvider(LocalGlassBackdrop provides backdrop, LocalRoomPadding provides padding) {
            Box(Modifier.fillMaxSize()) {
                Box(Modifier.fillMaxSize().glassSource(backdrop)) {
                    ground()
                    Box(
                        Modifier
                            .fillMaxSize()
                            .graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }
                            .drawWithContent {
                                drawContent()
                                drawRect(Brush.verticalGradient(0.35f to Color.Transparent, 1f to Color.Black, endY = topPx), blendMode = BlendMode.DstIn)
                            }
                            .windowInsetsPadding(WindowInsets.displayCutout.only(WindowInsetsSides.Horizontal)),
                        contentAlignment = Alignment.TopCenter,
                    ) { content(padding) }
                }
                Row(
                    Modifier.fillMaxWidth().padding(top = status).height(RoomSize.head).padding(horizontal = Spacing.page),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(Spacing.small),
                ) {
                    if (onBack != null) GlassRound(ArdiaSymbols.arrowRight, backLabel, onBack, flipped = true)
                    if (search != null) {
                        search()
                    } else {
                        Text(
                            title,
                            modifier = Modifier.weight(1f).semantics { heading() },
                            style = MaterialType.titleLarge,
                            fontWeight = FontWeight.SemiBold,
                            color = MaterialTheme.colorScheme.onSurface,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        if (actions != null) GlassCluster(actions)
                    }
                }
                if (foot != null) Box(Modifier.align(Alignment.BottomCenter).padding(bottom = low + RoomSize.footGap / 2)) { foot() }
            }
        }
    }
}

@Composable
fun GlassRound(vector: ImageVector, label: String, onClick: () -> Unit, modifier: Modifier = Modifier, size: Dp = RoomSize.button, flipped: Boolean = false) {
    val touch = rememberGlassTouch()
    Box(
        modifier.size(size).glassTouch(touch, LocalReduceMotion.current, vertical = false).glassPanel(size / 2, blur = 6.dp, panel = false, touch = touch),
        contentAlignment = Alignment.Center,
    ) { BarIconButton(vector, label, onClick, tint = MaterialTheme.colorScheme.onSurface, flipped = flipped, size = 22.dp) }
}

@Composable
fun GlassCluster(content: @Composable RowScope.() -> Unit) {
    val touch = rememberGlassTouch()
    Row(
        Modifier.height(RoomSize.button).glassTouch(touch, LocalReduceMotion.current, vertical = false).glassPanel(RoomSize.button / 2, blur = 6.dp, panel = false, touch = touch),
        verticalAlignment = Alignment.CenterVertically,
        content = content,
    )
}

@Composable
fun RowScope.GlassSearch(query: String, onQuery: (String) -> Unit, label: String, onClose: (() -> Unit)?, modifier: Modifier = Modifier, focused: Boolean = true) {
    val scheme = MaterialTheme.colorScheme
    val focus = remember { FocusRequester() }
    val manager = LocalFocusManager.current
    if (focused) LaunchedEffect(Unit) { focus.requestFocus() }
    Row(
        modifier.weight(1f).height(RoomSize.button).glassPanel(RoomSize.button / 2, blur = 6.dp, panel = false).padding(start = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Symbol(ArdiaSymbols.magnifyingglass, size = Bar.fieldIcon, tint = scheme.onSurfaceVariant)
        Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
            if (query.isEmpty()) Text(label, style = MaterialType.bodyLarge, color = scheme.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis)
            BasicTextField(
                value = query,
                onValueChange = onQuery,
                singleLine = true,
                textStyle = MaterialType.bodyLarge.copy(color = scheme.onSurface),
                cursorBrush = SolidColor(scheme.primary),
                keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, imeAction = ImeAction.Search),
                keyboardActions = KeyboardActions(onSearch = { manager.clearFocus() }),
                modifier = Modifier.fillMaxWidth().focusRequester(focus),
                decorationBox = fieldLabel(label),
            )
        }
        if (query.isNotEmpty() || onClose != null) {
            BarIconButton(ArdiaSymbols.xmark, if (query.isNotEmpty()) "Clear Text" else "Close Search", { if (query.isNotEmpty()) onQuery("") else onClose?.invoke() }, width = 44.dp, size = 18.dp)
        } else {
            Spacer(Modifier.size(4.dp))
        }
    }
}

@Composable
fun <T> GlassTabs(items: List<Triple<T, String, ImageVector>>, selected: T, modifier: Modifier = Modifier, onPick: (T) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val touch = rememberGlassTouch()
    val still = LocalReduceMotion.current
    val index = items.indexOfFirst { it.first == selected }.coerceAtLeast(0)
    val at by animateFloatAsState(index.toFloat(), if (still) spring(stiffness = 4000f) else spring(dampingRatio = 0.78f, stiffness = 420f), label = "tab")
    BoxWithConstraints(
        modifier
            .padding(horizontal = Bar.edge)
            .widthIn(max = 480.dp)
            .fillMaxWidth()
            .height(Bar.height)
            .glassTouch(touch, still, vertical = false)
            .glassPanel(Radius.panel, blur = 8.dp, panel = false, touch = touch)
            .padding(RoomSize.tabInset),
    ) {
        val cell = maxWidth / items.size
        Box(Modifier.offset(x = cell * at).size(cell, Bar.height - RoomSize.tabInset * 2).glassPlate(Corners.of(Radius.concentric(Radius.panel, RoomSize.tabInset)), GlassInk.well(LocalArdiaDarkTheme.current)))
        Row(Modifier.fillMaxSize()) {
            items.forEach { (id, label, symbol) ->
                val active = id == selected
                val ink = if (active) scheme.primary else scheme.onSurface
                Column(
                    Modifier
                        .weight(1f)
                        .fillMaxHeight()
                        .clip(Corners.panel)
                        .selectable(active, remember { MutableInteractionSource() }, null, role = Role.Tab) { onPick(id) },
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center,
                ) {
                    Symbol(symbol, size = 22.dp, tint = ink)
                    Text(label, style = MaterialType.labelSmall, color = ink, maxLines = 1, overflow = TextOverflow.Ellipsis)
                }
            }
        }
    }
}

@Composable
fun Modifier.glassSegment(index: Int, count: Int, inset: Dp = Spacing.page): Modifier {
    val line = GlassInk.hairline(LocalArdiaDarkTheme.current)
    val plate = GlassInk.plate(LocalArdiaDarkTheme.current)
    return padding(horizontal = inset)
        .clip(segmentShape(index, count))
        .background(plate)
        .drawBehind {
            if (index < count - 1) drawLine(line, Offset(16.dp.toPx(), size.height), Offset(size.width - 16.dp.toPx(), size.height), 1.dp.toPx())
        }
}
