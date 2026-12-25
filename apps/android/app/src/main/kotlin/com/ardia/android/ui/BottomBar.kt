package com.ardia.android.ui

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.constrainHeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.util.lerp
import androidx.compose.ui.zIndex
import com.ardia.android.browse.SearchOrigin
import com.ardia.android.glass.GlassLook
import com.ardia.android.glass.LocalGlassBackdrop
import com.ardia.android.glass.glass
import com.ardia.android.theme.GlassInk
import com.ardia.android.theme.LocalBarLook
import com.ardia.android.theme.MaterialType
import com.ardia.design.ArdiaSymbols
import com.ardia.design.LocalReduceMotion

val Emphasized = CubicBezierEasing(0.2f, 0f, 0f, 1f)
val EmphasizedDecelerate = CubicBezierEasing(0.05f, 0.7f, 0.1f, 1f)
val EmphasizedAccelerate = CubicBezierEasing(0.3f, 0f, 0.8f, 0.15f)

@Composable
fun BoxScope.BarPlace(modifier: Modifier = Modifier, content: @Composable BoxScope.() -> Unit) {
    Box(
        modifier = modifier
            .align(Alignment.BottomCenter)
            .windowInsetsPadding(WindowInsets.navigationBars)
            .padding(start = Bar.edge, end = Bar.edge, bottom = Bar.inset)
            .widthIn(max = 640.dp)
            .fillMaxWidth(),
        contentAlignment = Alignment.BottomCenter,
        content = content,
    )
}

@Composable
fun BarSurface(modifier: Modifier = Modifier, plain: Boolean = false, content: @Composable RowScope.() -> Unit) {
    Surface(
        modifier = modifier.fillMaxWidth().height(Bar.height),
        shape = CircleShape,
        color = if (plain) Color.Transparent else barFill(),
        shadowElevation = if (plain) 0.dp else 2.dp,
    ) {
        Row(
            modifier = Modifier.fillMaxHeight().padding(horizontal = Bar.pad),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(Bar.gap),
            content = content,
        )
    }
}

@Composable
fun barFill(): Color = MaterialTheme.colorScheme.surfaceContainer.let { fill -> LocalBarLook.current.tint?.compositeOver(fill) ?: fill }

@Composable
fun plusMenuFill(): Color = MenuDefaults.groupStandardContainerColor.let { fill -> LocalBarLook.current.menuTint?.compositeOver(fill) ?: fill }

@Composable
fun LoadWash(progress: Float, loading: Boolean, modifier: Modifier = Modifier) {
    val shown by animateFloatAsState(if (loading) progress.coerceIn(0.08f, 1f) else 0f, tween(if (loading) 250 else 350, easing = Emphasized), label = "wash")
    val tint = MaterialTheme.colorScheme.primary.copy(alpha = 0.14f)
    Box(modifier.drawBehind { if (shown > 0f) drawRect(tint, size = Size(size.width * shown, size.height)) })
}

data class PageBarModel(
    val host: String,
    val iconUrl: String?,
    val pageUrl: String?,
    val isPrivate: Boolean,
    val insecure: Boolean,
    val tabCount: Int,
    val canGoBack: Boolean,
    val canGoForward: Boolean,
    val progress: Float,
    val loading: Boolean,
)

@Composable
fun AddressGlyph(model: PageBarModel, size: androidx.compose.ui.unit.Dp = Bar.fieldIcon) {
    val scheme = MaterialTheme.colorScheme
    when {
        model.isPrivate -> Symbol(ArdiaSymbols.eyes, size = size + 4.dp, tint = scheme.onSurfaceVariant)
        model.insecure -> Symbol(ArdiaSymbols.lockOpenFill, size = size, tint = scheme.error)
        model.pageUrl != null -> Favicon(model.iconUrl, model.pageUrl, size)
        else -> Symbol(ArdiaSymbols.magnifyingglass, tint = scheme.onSurfaceVariant)
    }
}

@Composable
fun BarPill(
    model: PageBarModel,
    onExpand: () -> Unit,
    onMenu: () -> Unit,
    modifier: Modifier = Modifier,
    onStep: ((Int) -> Unit)? = null,
    pager: TabSwipeController? = null,
) {
    val haptics = LocalHapticFeedback.current
    val dark = glassDark()
    val state = LocalGlassBar.current
    Box(
        modifier
            .height(Bar.pillHeight)
            .widthIn(max = Bar.pillMaxWidth)
            .dropShadow(CircleShape, Shadow(radius = 14.dp, color = GlassInk.shadow, offset = DpOffset(0.dp, 4.dp)))
            .glass(LocalGlassBackdrop.current, { GlassLook(GlassInk.fill(state.toneNow(), dark, panel = false), dark) }, Bar.pillHeight / 2)
            .clip(CircleShape),
    ) {
        Box(
            Modifier
                .then(if (pager != null && onStep != null) Modifier.tabSwipeGesture(pager, onStep) else Modifier)
                .combinedClickableCompat(onClick = onExpand, onLongClick = {
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                    onMenu()
                })
                .semantics { contentDescription = "Show Toolbar, ${model.host}" },
        ) {
            LoadWash(model.progress, model.loading, Modifier.matchParentSize())
            Row(
                modifier = Modifier.fillMaxHeight().padding(horizontal = Bar.pillSideInset),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                AddressGlyph(model, Bar.pillIcon)
                Text(model.host, style = MaterialType.labelLarge, color = GlassInk.ink(dark), maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
fun Modifier.combinedClickableCompat(onClick: () -> Unit, onLongClick: (() -> Unit)? = null): Modifier =
    this.combinedClickable(onClick = onClick, onLongClick = onLongClick)

internal fun foldingBarHeight(expanded: Int, folded: Int, progress: Float): Int =
    lerp(expanded, folded, progress.coerceIn(0f, 1f))

@Composable
fun FoldingPageBar(
    playerRoom: Dp,
    collapsed: Boolean,
    model: PageBarModel,
    bar: @Composable (Modifier) -> Unit,
    onExpand: () -> Unit,
    onMenu: () -> Unit,
    beside: @Composable () -> Unit = {},
    onStep: ((Int) -> Unit)? = null,
    pager: TabSwipeController? = null,
) {
    val reduceMotion = LocalReduceMotion.current
    val motion = if (reduceMotion) BrowserMotion.fade else BrowserMotion.reveal
    val fold = animateFloatAsState(if (collapsed) 1f else 0f, motion.spec(), label = "fold")
    val showBar by remember(fold) { derivedStateOf { fold.value < 1f } }
    val showPill by remember(fold) { derivedStateOf { fold.value > 0f } }
    val pillInFront by remember(fold) { derivedStateOf { fold.value >= 0.5f } }
    val foreground = Modifier.zIndex(1f)
    val background = Modifier.clearAndSetSemantics {}
    val pillScale = Bar.pillHeight / Bar.height
    Box(
        modifier = Modifier.layout { measurable, constraints ->
            val child = measurable.measure(constraints)
            val height = constraints.constrainHeight(
                foldingBarHeight(Bar.height.roundToPx() + playerRoom.roundToPx(), Bar.pillHeight.roundToPx(), fold.value),
            )
            layout(child.width, height) { child.place(0, height - child.height) }
        },
        contentAlignment = Alignment.BottomCenter,
    ) {
        if (showBar) {
            bar(
                (if (pillInFront) background else foreground).graphicsLayer {
                    val scale = if (reduceMotion) 1f else lerp(1f, pillScale, fold.value)
                    scaleX = scale
                    scaleY = scale
                    alpha = 1f - fold.value
                    transformOrigin = androidx.compose.ui.graphics.TransformOrigin(0.5f, 1f)
                },
            )
        }
        if (showPill) {
            Row(
                modifier = (if (pillInFront) foreground else background).graphicsLayer {
                    val scale = if (reduceMotion) 1f else lerp(1f / pillScale, 1f, fold.value)
                    scaleX = scale
                    scaleY = scale
                    alpha = fold.value
                    transformOrigin = androidx.compose.ui.graphics.TransformOrigin(0.5f, 1f)
                },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                BarPill(model, onExpand, onMenu, Modifier.weight(1f, fill = false), onStep = onStep, pager = pager)
                beside()
            }
        }
    }
}

@Composable
fun DeckBar(
    incognito: Boolean,
    query: String,
    onQuery: (String) -> Unit,
    privateCount: Int,
    canReopen: Boolean,
    onIncognito: () -> Unit,
    onCloseIncognito: () -> Unit,
    onNewTab: () -> Unit,
    onNewIncognitoTab: () -> Unit,
    onReopen: () -> Unit,
    onCloseAll: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val scheme = MaterialTheme.colorScheme
    val haptics = LocalHapticFeedback.current
    var incognitoMenu by remember { mutableStateOf(false) }
    var plusMenu by remember { mutableStateOf(false) }
    val barLook = LocalBarLook.current
    BarSurface(modifier) {
        Box {
            Box(
                Modifier
                    .size(Bar.touchTarget)
                    .clip(CircleShape)
                    .combinedClickable(
                        onClick = onIncognito,
                        onLongClick = if (privateCount > 0) ({
                            haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                            incognitoMenu = true
                        }) else null,
                    )
                    .semantics { contentDescription = "Incognito, ${if (incognito) "On" else "Off"}" },
                contentAlignment = Alignment.Center,
            ) {
                IncognitoMark(Bar.icon, if (incognito) scheme.primary else scheme.onSurfaceVariant, closed = incognito)
            }
            ExpressiveMenu(expanded = incognitoMenu, onDismissRequest = { incognitoMenu = false }) {
                menuItem(text = { Text("Close Incognito Tabs", color = scheme.error) }, leadingIcon = { Symbol(ArdiaSymbols.xmark, tint = scheme.error) }, onClick = {
                    incognitoMenu = false
                    onCloseIncognito()
                })
            }
        }
        Row(
            modifier = Modifier
                .weight(1f)
                .height(Bar.field)
                .clip(CircleShape)
                .background(scheme.surfaceContainerHigh)
                .padding(start = 12.dp, end = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Symbol(ArdiaSymbols.magnifyingglass, tint = scheme.onSurfaceVariant)
            Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                if (query.isEmpty()) Text("Search Tabs", style = MaterialType.bodyLarge, color = scheme.onSurfaceVariant, maxLines = 1)
                BasicTextField(
                    value = query,
                    onValueChange = onQuery,
                    singleLine = true,
                    textStyle = MaterialType.bodyLarge.copy(color = scheme.onSurface),
                    cursorBrush = SolidColor(scheme.secondary),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                    keyboardActions = KeyboardActions(onSearch = { }),
                    modifier = Modifier.fillMaxWidth().semantics { contentDescription = "Search Tabs" },
                )
            }
            if (query.isNotEmpty()) BarIconButton(ArdiaSymbols.xmark, "Clear Text", { onQuery("") }, width = 40.dp)
        }
        Box {
            Box(
                Modifier
                    .size(Bar.touchTarget)
                    .searchAnchor(SearchOrigin.Deck)
                    .clip(CircleShape)
                    .then(barLook.plusTint?.let { Modifier.background(it) } ?: Modifier)
                    .combinedClickable(onClick = onNewTab, onLongClick = {
                        haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                        plusMenu = true
                    })
                    .semantics { contentDescription = if (incognito) "New Incognito Tab" else "New Tab" },
                contentAlignment = Alignment.Center,
            ) {
                Symbol(ArdiaSymbols.plus, tint = scheme.onSurfaceVariant)
            }
            ExpressiveMenu(
                expanded = plusMenu,
                onDismissRequest = { plusMenu = false },
                containerColor = plusMenuFill(),
            ) {
                if (incognito) {
                    menuItem(text = { Text("New Tab") }, leadingIcon = { Symbol(ArdiaSymbols.plus) }, onClick = { plusMenu = false; onNewTab() })
                } else {
                    menuItem(text = { Text("New Incognito Tab") }, leadingIcon = { Symbol(ArdiaSymbols.eyes) }, onClick = { plusMenu = false; onNewIncognitoTab() })
                }
                if (canReopen && !incognito) menuItem(text = { Text("Reopen Closed Tab") }, leadingIcon = { Symbol(ArdiaSymbols.arrowUturnBackward) }, onClick = { plusMenu = false; onReopen() })
                menuItem(text = { Text(if (incognito) "Close All Incognito Tabs" else "Close All Tabs", color = scheme.error) }, leadingIcon = { Symbol(ArdiaSymbols.xmark, tint = scheme.error) }, onClick = { plusMenu = false; onCloseAll() })
            }
        }
    }
}
