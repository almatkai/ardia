package com.ardia.android.glass

import android.app.ActivityManager
import android.content.Context
import android.graphics.RenderEffect
import android.graphics.RuntimeShader
import android.graphics.Shader
import android.os.Build
import android.util.Log
import androidx.annotation.RequiresApi
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asComposeRenderEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.CompositingStrategy
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.ardia.android.theme.GlassInk
import com.ardia.design.LocalReduceMotion
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.exp
import kotlin.math.min
import kotlin.math.sign
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch

data class GlassLook(val tint: Color, val dark: Boolean, val blur: Dp = 4.dp)

object GlassSpec {
    val bezel = 18.dp
    val refraction = 22.dp
    val glowRadius = 34.dp
    const val CHROMA = 0.16f
    const val SATURATION = 1.4f
    const val LIGHT_ANGLE = -0.8f
    const val SWELL = 0.035f
    const val REACH = 14f
    const val REACH_FALLOFF = 70f
    private const val GIB = 1_000_000_000L
    private const val LENS_RAM = 3 * GIB
    private const val CHROMA_RAM = 6 * GIB

    fun lensOn(sdk: Int, lowRam: Boolean, ramBytes: Long): Boolean = sdk >= Build.VERSION_CODES.TIRAMISU && !lowRam && ramBytes >= LENS_RAM

    fun chromaOn(ramBytes: Long): Boolean = ramBytes >= CHROMA_RAM

    fun bezelPx(bezel: Float, width: Float, height: Float): Float = min(bezel, min(width, height) / 4f).coerceAtLeast(1f)

    fun reach(drag: Float): Float = sign(drag) * REACH * (1f - exp(-abs(drag) / REACH_FALLOFF))
}

data class GlassPower(val lens: Boolean, val chroma: Boolean)

@Composable
fun rememberGlassPower(): GlassPower {
    val context = LocalContext.current
    return remember(context) {
        val manager = context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
        val memory = ActivityManager.MemoryInfo().also(manager::getMemoryInfo)
        GlassPower(GlassSpec.lensOn(Build.VERSION.SDK_INT, manager.isLowRamDevice, memory.totalMem), GlassSpec.chromaOn(memory.totalMem))
    }
}

@Stable
class GlassBackdrop {
    internal var under by mutableStateOf<GlassBackdrop?>(null)
    internal class Source(val layer: GraphicsLayer) {
        var origin by mutableStateOf(Offset.Zero)
    }

    private val sources = mutableStateListOf<Source>()
    internal val source: Source? get() = sources.lastOrNull()?.takeUnless { it.layer.isReleased }
    internal val stack: List<Source> get() = under?.stack.orEmpty() + listOfNotNull(source)
    var floor by mutableStateOf<Color?>(null)
    internal val ground: Color? get() = floor ?: under?.ground

    internal fun add(source: Source) {
        sources += source
    }

    internal fun remove(source: Source) {
        sources -= source
    }
}

val LocalGlassBackdrop = staticCompositionLocalOf { GlassBackdrop() }

@Composable
fun Modifier.glassSource(backdrop: GlassBackdrop, active: () -> Boolean = { true }): Modifier {
    if (!rememberGlassPower().lens) return this
    val layer = rememberGraphicsLayer()
    val source = remember(layer) { GlassBackdrop.Source(layer) }
    DisposableEffect(backdrop, source) {
        backdrop.add(source)
        onDispose { backdrop.remove(source) }
    }
    return onGloballyPositioned { source.origin = it.positionInRoot() }
        .drawWithContent {
            if (!active()) {
                drawContent()
                return@drawWithContent
            }
            layer.compositingStrategy = CompositingStrategy.Offscreen
            layer.record { this@drawWithContent.drawContent() }
            drawLayer(layer)
        }
}

@Stable
class GlassTouch(private val scope: CoroutineScope) {
    var point by mutableStateOf(Offset.Zero)
        private set
    internal val press = Animatable(0f)
    internal val pullX = Animatable(0f)
    internal val pullY = Animatable(0f)

    fun down(at: Offset) {
        point = at
        scope.launch { press.animateTo(1f, spring(dampingRatio = 0.55f, stiffness = 600f)) }
    }

    fun pull(x: Float, y: Float) {
        scope.launch { pullX.snapTo(x) }
        scope.launch { pullY.snapTo(y) }
    }

    fun up() {
        val back = spring<Float>(dampingRatio = 0.55f, stiffness = Spring.StiffnessMediumLow)
        scope.launch { press.animateTo(0f, back) }
        scope.launch { pullX.animateTo(0f, back) }
        scope.launch { pullY.animateTo(0f, back) }
    }
}

@Composable
fun rememberGlassTouch(): GlassTouch {
    val scope = rememberCoroutineScope()
    return remember(scope) { GlassTouch(scope) }
}

fun Modifier.glassTouch(touch: GlassTouch, still: Boolean, vertical: Boolean): Modifier = this
    .graphicsLayer {
        if (still) return@graphicsLayer
        val swell = 1f + GlassSpec.SWELL * touch.press.value
        val x = if (vertical) 0f else GlassSpec.reach(touch.pullX.value / density)
        val y = if (vertical) GlassSpec.reach(touch.pullY.value / density) else 0f
        val along = 1f + abs(x + y) / if (vertical) 150f else 420f
        translationX = x * density
        translationY = y * density
        scaleX = if (vertical) swell / along.pow() else swell * along
        scaleY = if (vertical) swell * along else swell / along.pow()
    }
    .pointerInput(touch) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            touch.down(down.position)
            var total = Offset.Zero
            while (true) {
                val change = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id } ?: break
                if (!change.pressed) break
                total += change.position - change.previousPosition
                touch.pull(total.x, total.y)
            }
            touch.up()
        }
    }

private fun Float.pow(): Float = kotlin.math.sqrt(this)

@Composable
fun Modifier.glass(backdrop: GlassBackdrop, look: () -> GlassLook, radius: Dp, touch: GlassTouch? = null): Modifier {
    val power = rememberGlassPower()
    val layer = rememberGraphicsLayer()
    val lens = remember(power) { if (power.lens && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) GlassLens.build(power.chroma) else null }
    val still = LocalReduceMotion.current
    var place by remember { mutableStateOf(Offset.Zero) }
    return onGloballyPositioned { place = it.positionInRoot() }.drawBehind {
        val now = look()
        val glow = if (still) 0f else touch?.press?.value ?: 0f
        val stack = backdrop.stack
        if (lens == null || stack.isEmpty() || Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            frosted(now, radius.toPx())
            return@drawBehind
        }
        val pad = ceil(now.blur.toPx() * 2f)
        layer.record(size = IntSize(ceil(size.width + pad * 2).toInt(), ceil(size.height + pad * 2).toInt())) {
            drawRect((backdrop.ground ?: now.tint).copy(alpha = 1f))
            stack.forEach { source -> translate(source.origin.x - place.x + pad, source.origin.y - place.y + pad) { drawLayer(source.layer) } }
        }
        layer.renderEffect = lens.effect(size, pad, radius.toPx(), now, density, touch?.point ?: Offset.Zero, glow)
        translate(-pad, -pad) { drawLayer(layer) }
    }
}

private fun DrawScope.frosted(look: GlassLook, radius: Float) {
    val corner = CornerRadius(min(radius, size.minDimension / 2f))
    drawRoundRect(look.tint.copy(alpha = GlassInk.FROSTED_ALPHA), cornerRadius = corner)
    drawRoundRect(Brush.verticalGradient(listOf(GlassInk.sheen(look.dark), Color.Transparent)), cornerRadius = corner)
    val width = 1.dp.toPx()
    drawRoundRect(
        GlassInk.rim(look.dark),
        topLeft = Offset(width / 2, width / 2),
        size = Size(size.width - width, size.height - width),
        cornerRadius = CornerRadius(corner.x - width / 2),
        style = Stroke(width),
    )
}

@RequiresApi(Build.VERSION_CODES.TIRAMISU)
private class GlassLens(private val shader: RuntimeShader, private val chroma: Float) {
    private var last: List<Any>? = null
    private var made: androidx.compose.ui.graphics.RenderEffect? = null

    fun effect(size: Size, pad: Float, radius: Float, look: GlassLook, density: Float, touch: Offset, glow: Float): androidx.compose.ui.graphics.RenderEffect {
        val key = listOf(size, pad, radius, look, density, touch, glow)
        made?.let { if (key == last) return it }
        val bezel = GlassSpec.bezelPx(GlassSpec.bezel.value * density, size.width, size.height)
        val share = bezel / (GlassSpec.bezel.value * density)
        shader.setFloatUniform("box", pad, pad, pad + size.width, pad + size.height)
        shader.setFloatUniform("corner", min(radius, size.minDimension / 2f))
        shader.setFloatUniform("bezel", bezel)
        shader.setFloatUniform("refraction", GlassSpec.refraction.value * density * share)
        shader.setFloatUniform("chroma", chroma)
        shader.setFloatUniform("lightAngle", GlassSpec.LIGHT_ANGLE)
        shader.setFloatUniform("highlight", if (look.dark) GlassInk.DARK_HIGHLIGHT else GlassInk.LIGHT_HIGHLIGHT)
        shader.setFloatUniform("saturation", GlassSpec.SATURATION)
        shader.setFloatUniform("tint", look.tint.red, look.tint.green, look.tint.blue, look.tint.alpha)
        shader.setFloatUniform("glowPos", touch.x + pad, touch.y + pad)
        shader.setFloatUniform("glowStrength", glow)
        shader.setFloatUniform("glowRadius", GlassSpec.glowRadius.value * density)
        val glass = RenderEffect.createRuntimeShaderEffect(shader, "content")
        val blur = look.blur.value * density
        val whole = if (blur > 0.1f) RenderEffect.createChainEffect(glass, RenderEffect.createBlurEffect(blur, blur, Shader.TileMode.CLAMP)) else glass
        return whole.asComposeRenderEffect().also {
            made = it
            last = key
        }
    }

    companion object {
        fun build(chroma: Boolean): GlassLens? =
            runCatching { GlassLens(RuntimeShader(GLASS_AGSL), if (chroma) GlassSpec.CHROMA else 0f) }
                .onFailure { Log.w("ArdiaGlass", "glass shader unavailable", it) }
                .getOrNull()
    }
}
