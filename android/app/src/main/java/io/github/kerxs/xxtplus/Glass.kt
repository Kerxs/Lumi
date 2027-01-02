package io.github.kerxs.xxtplus

import android.graphics.BlendMode
import android.graphics.RenderEffect
import android.graphics.RuntimeShader
import android.os.Build
import androidx.annotation.RequiresApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.shape.CornerBasedShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode as ComposeBlend
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.GraphicsLayerScope
import androidx.compose.ui.graphics.asComposeRenderEffect
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionOnScreen
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.addOutline
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import com.kyant.backdrop.Backdrop
import com.kyant.backdrop.backdrops.LayerBackdrop
import com.kyant.backdrop.backdrops.layerBackdrop
import com.kyant.backdrop.backdrops.rememberLayerBackdrop
import com.kyant.backdrop.drawBackdrop
import com.kyant.backdrop.effects.blur
import com.kyant.backdrop.shadow.Shadow
import kotlin.math.max
import kotlin.math.min

/*
 * 液态玻璃: the bar with the tabs that floats over the pages is a thick pane of clear glass, and the mark in it becomes
 * a drop of glass when it is held or moved (GlassTabs.kt). Everything else (buttons, dialogs, the title bar, cards) is
 * flat: the user wants it nowhere else. What is under the bar comes from Backdrop
 * (github.com/Kyant0/AndroidLiquidGlass, Apache-2.0), LENS is made from its lens. The same sizes as on the desktop
 * (glass.rs).
 */

/** The preference as a number; anything unknown is none. */
fun glassLevel(mode: String) = when (mode) { "standard" -> 1; "ultra" -> 2; else -> 0 }

/** What this system leaves out of it, for the settings page; empty when it can do all of it. */
fun glassLimits(sdk: Int = Build.VERSION.SDK_INT) = when {
    sdk >= Build.VERSION_CODES.TIRAMISU -> ""
    sdk >= Build.VERSION_CODES.S -> "这台手机的系统只能做出模糊；弯折和彩边要 Android 13 或更新"
    else -> "这台手机的系统只能做出半透明；模糊要 Android 12，弯折和彩边要 Android 13"
}

/** How much of a grey (in the light look of white) lies over what goes on under the bar: 标准, 极致. */
private val COVER = listOf(0.72f, 0.6f)
private val BAND = 14.dp
private val BENT = 22.dp
private const val KEEP = 0.9f
/** The bar is clear: what goes on under it stays sharp, and its edge parts the colours a little (a softer one was tried and turned down). */
private const val BAR_GREY = 0.21f
private val BAR_SOFT = 0.8.dp
private const val BAR_SPLIT = 0.4f
/** Where the system can only blur. */
private val FROSTED = 16.dp

/** Android's blur is told a radius: for this standard deviation in pixels. */
private fun radius(sigma: Float) = max((sigma - 0.5f) / 0.57735f, 0.1f)

private const val SHAPE = """
uniform float2 size;
uniform float2 offset;      // where the pane begins in the picture
uniform float4 radii;

float radiusAt(float2 c) {
    return c.x >= 0.0 ? (c.y <= 0.0 ? radii.y : radii.z) : (c.y <= 0.0 ? radii.x : radii.w);
}
float inside(float2 c, float2 h, float r) {
    float2 q = abs(c) - (h - float2(r));
    return r - length(max(q, 0.0)) - min(max(q.x, q.y), 0.0);
}
float2 outward(float2 c, float2 h, float r) {
    float2 d = abs(c) - (h - float2(r));
    if (d.x > 0.0 || d.y > 0.0) return sign(c) * normalize(max(d, 0.0)); // at just 0 it would be aslant
    return sign(c) * (d.y <= d.x ? float2(1.0, 0.0) : float2(0.0, 1.0));
}
"""

/**
 * What both halves of a pane know. "shown": what the edge shows of a place, never more than the same light in the
 * middle, so that over a plain ground the two are alike. "edge": 1 at the very edge, 0 in the middle.
 */
private const val PANE = SHAPE + """
uniform float band;
uniform float own;
uniform float tint;
uniform float keep;

float3 shown(float3 c) { return min(c * keep, mix(c, float3(tint), own)); }
float edge(float depth) { return 1.0 - smoothstep(0.25 * band, band, depth); }
"""

/** The soft light all over the pane, less what [LENS] adds at the edge. */
private const val FROST = "uniform shader content;\n" + PANE + """

half4 main(float2 p) {
    float2 h = size * 0.5;
    float2 c = p - offset - h;
    float rim = edge(inside(c, h, radiusAt(c)));
    float3 light = float3(content.eval(p).rgb);
    float3 ground = mix(light, float3(tint), own) - rim * shown(light);
    return half4(half3(max(ground, 0.0)), 1.0);
}"""

/**
 * From Backdrop's lens (Copyright 2025 Kyant, Apache License 2.0; internal/Shaders.kt). Changed: the
 * colours part evenly all along the edge and pass into each other.
 */
private const val BEND = """
uniform float bend;
uniform float split;

float4 bent(float2 p, float2 c, float2 h, float r, float depth) {
    float t = 1.0 - max(depth, 0.0) / band;
    float by = (1.0 - sqrt(max(1.0 - t * t, 0.0))) * bend;
    float2 n = outward(c, h, r);
    float4 seen = float4(0.0);
    float4 sum = float4(0.0);
    for (int i = 0; i < 15; i++) {
        float k = float(i) / 7.0 - 1.0;             // red .. violet, which bends most
        float4 tone = max(1.0 - abs(float4(k) - float4(-0.6, 0.0, 0.6, 0.0)) / float4(0.75, 0.7, 0.75, 1.1), 0.0);
        seen += float4(content.eval(p - n * (by * (1.0 + split * k)))) * tone;
        sum += tone;
    }
    return seen / sum;
}
"""

/** The edge of a pane, to be added to [FROST]. */
private const val LENS = "uniform shader content;\n" + PANE + BEND + """
half4 main(float2 p) {
    float2 h = size * 0.5;
    float2 c = p - offset - h;
    float r = radiusAt(c);
    float depth = inside(c, h, r);
    if (depth >= band) return half4(0.0, 0.0, 0.0, 1.0);
    return half4(half3(edge(depth) * shown(bent(p, c, h, r, depth).rgb)), 1.0);
}"""

/**
 * The drop of the tabs, the same as in the desktop's renderer (main-fs.glsl in rust/patches). "held": it has swollen
 * out of the bar, a dome: as a drop of water: it brings its middle closer and draws together toward its edge, where
 * it shows just what lies there (more would be a hollow, less would push the pictures out of it), and gets darker where it falls off. "moved": it bends what it passes
 * at its sides; above and below hardly, for the words it lies around are close to there.
 */
private const val LOUPE = "uniform shader content;\n" + SHAPE + """
uniform float band;
uniform float bend;
uniform float held;         // 0 to 1
uniform float split;

half4 main(float2 p) {
    float2 h = size * 0.5;
    float2 c = p - offset - h;
    float r = radiusAt(c);
    float depth = max(inside(c, h, r), 0.0);
    float t = 1.0 - min(depth / band, 1.0);
    float2 n = outward(c, h, r);
    float2 near = p - c * (0.26 * held * (1.0 - t * t));
    if (t <= 0.0) return content.eval(near);
    float by = (1.0 - sqrt(max(1.0 - t * t, 0.0))) * bend * (1.0 - 0.8 * abs(n.y));
    float part = held * band * 0.07 * t * t;
    float4 seen = float4(0.0);
    float4 sum = float4(0.0);
    for (int i = 0; i < 15; i++) {
        float k = float(i) / 7.0 - 1.0;
        float4 tone = max(1.0 - abs(float4(k) - float4(-0.6, 0.0, 0.6, 0.0)) / float4(0.75, 0.7, 0.75, 1.1), 0.0);
        seen += float4(content.eval(near - n * (by * (1.0 + split * k) + part * (1.0 + k)))) * tone;
        sum += tone;
    }
    float4 it = seen / sum;
    // less over bright things and where the light comes from
    it.rgb *= 1.0 - mix(t * t, t * t * t * t, held) * (0.26 + 0.14 * n.y) * (1.0 - 0.6 * it.g);
    return half4(half3(min(it.rgb, float3(it.a))), it.a);
}"""

@RequiresApi(Build.VERSION_CODES.TIRAMISU)
private fun RuntimeShader.shape(shape: CornerBasedShape, size: Size, density: Density, offset: Float) = with(density) {
    val half = size.minDimension / 2
    setFloatUniform("size", size.width, size.height)
    setFloatUniform("offset", offset, offset)
    setFloatUniform("radii", min(shape.topStart.toPx(size, this), half), min(shape.topEnd.toPx(size, this), half),
        min(shape.bottomEnd.toPx(size, this), half), min(shape.bottomStart.toPx(size, this), half))
}

/** The bar. */
@RequiresApi(Build.VERSION_CODES.TIRAMISU)
private class Optics {
    private val ground = RuntimeShader(FROST)
    private val lens = RuntimeShader(LENS)

    /** [offset]: how much larger than the pane the picture is that the effect gets, on each side. */
    fun effect(shape: CornerBasedShape, size: Size, density: Density, offset: Float, own: Float, dark: Boolean) = with(density) {
        val half = size.minDimension / 2
        for (s in listOf(ground, lens)) {
            s.shape(shape, size, this, offset)
            s.setFloatUniform("band", min(BAND.toPx(), half * 0.84f))
            s.setFloatUniform("own", own)
            s.setFloatUniform("tint", if (dark) BAR_GREY else 1f)
            s.setFloatUniform("keep", KEEP)
        }
        lens.setFloatUniform("bend", min(BENT.toPx(), half * 2.1f))
        lens.setFloatUniform("split", BAR_SPLIT)
        val r = radius(BAR_SOFT.toPx())
        fun through(shader: RuntimeShader) = RenderEffect.createChainEffect(RenderEffect.createRuntimeShaderEffect(shader, "content"),
            RenderEffect.createBlurEffect(r, r, android.graphics.Shader.TileMode.CLAMP))
        RenderEffect.createBlendModeEffect(through(ground), through(lens), BlendMode.PLUS).asComposeRenderEffect()
    }
}

/** A clear drop that is moved over things: it bends them far and parts their colours, by [much] (0: not at all). */
@RequiresApi(Build.VERSION_CODES.TIRAMISU)
private class Loupe {
    private val lens = RuntimeShader(LOUPE)

    /** [offset]: how much larger than the drop the picture is that the effect gets, on each side. */
    fun effect(shape: CornerBasedShape, size: Size, density: Density, offset: Float, moved: Float, held: Float) = with(density) {
        lens.shape(shape, size, this, offset)
        // held it is curved all over, or a picture under it would not be bent before the edge cuts it off
        lens.setFloatUniform("band", min(16.dp.toPx(), size.minDimension * 0.3f) * (1f - held) + size.minDimension * 0.48f * held)
        lens.setFloatUniform("bend", 30.dp.toPx() * moved)
        lens.setFloatUniform("held", held)
        lens.setFloatUniform("split", 0.5f)
        RenderEffect.createRuntimeShaderEffect(lens, "content").asComposeRenderEffect()
    }
}

// ---------------------------------------------------------------- what is under a floating pane

/** A part of the window that can be seen through what floats over it. */
class Page internal constructor(internal val layer: LayerBackdrop) {
    internal var at: LayoutCoordinates? = null
}

/** How much of the top and the bottom of a page is covered by the bars, under which it goes on. */
val LocalBarSpace = compositionLocalOf { PaddingValues(0.dp) }

/** What the bar lies over; null without 液态玻璃. */
@Composable
fun rememberPage(): Page? {
    if (UiPrefs.glass == "none") return null
    val bg = X.colors.bg
    val draw: ContentDrawScope.() -> Unit = remember(bg) { { drawRect(bg); drawContent() } }
    val layer = rememberLayerBackdrop(onDraw = draw)
    return remember(layer) { Page(layer) }
}

/** This is what [page] shows. */
fun Modifier.shownAs(page: Page?): Modifier =
    if (page == null) this else onGloballyPositioned { page.at = it }.layerBackdrop(page.layer)

/** A picture of a part of the page, for what lies over it ([loupe]). */
@Composable
fun rememberCopy(): Page {
    val layer = rememberLayerBackdrop(onDraw = remember { { drawContent() } })
    return remember(layer) { Page(layer) }
}

private class Behind(vararg val pages: Page) : Backdrop {
    override val isCoordinatesDependent = true

    override fun DrawScope.drawBackdrop(density: Density, coordinates: LayoutCoordinates?, layerBlock: (GraphicsLayerScope.() -> Unit)?) {
        if (coordinates == null || !coordinates.isAttached) return
        for (page in pages) {
            val under = page.at?.takeIf { it.isAttached } ?: continue
            val at = coordinates.positionOnScreen() - under.positionOnScreen()
            translate(-at.x, -at.y) { drawLayer(page.layer.graphicsLayer) }
        }
    }
}

/**
 * What makes a piece of glass thick, measured on a phone's control centre: a line of light 0.6 dp fine on the edge,
 * strong where the edge lies level (above and below) and hardly there at the sides; a soft light that goes 3 dp
 * inside from it; and a dark line around the sides.
 */
fun Modifier.thick(shape: CornerBasedShape, dark: Boolean, light: Float = 1f): Modifier = drawWithCache {
    val path = Path().apply { addOutline(shape.createOutline(size, layoutDirection, this@drawWithCache)) }
    // by how far the edge has turned: over the height of a corner
    val r = min(shape.topStart.toPx(size, this), size.minDimension / 2) / size.height
    fun level(color: Color, above: Float, side: Float): Brush {
        fun at(k: Float) = color.copy(alpha = side + (above - side) * k)
        return Brush.verticalGradient(0f to at(1f), 0.08f * r to at(0.66f), 0.29f * r to at(0.2f), 0.6f * r to at(0f), 1f - 0.6f * r to at(0f),
            1f - 0.29f * r to at(0.2f), 1f - 0.08f * r to at(0.66f), 1f to at(1f))
    }
    val fine = 0.7.dp.toPx()
    val line = if (dark) level(Color.White, 0.5f * light, 0.05f) else level(Color.White, 1f, 0.7f)
    val hue = level(Color.White, 0.5f * light, 0.06f)
    val soft = level(Color.White, 0.045f, 0.028f)
    val around = level(Color.Black, 0.1f, if (dark) 0.6f else 0.16f)
    onDrawWithContent {
        drawPath(path, around, style = Stroke(1.6.dp.toPx()))
        drawContent()
        clipPath(path) {
            if (dark) for (k in 1..6) drawPath(path, soft, style = Stroke(2 * 3.4.dp.toPx() * k * k / 36f))
            // dodging keeps the hue of what is under it: a pink edge over pink
            drawPath(path, hue, style = Stroke(fine * 2), blendMode = ComposeBlend.ColorDodge)
            drawPath(path, line, style = Stroke(fine * 2))
        }
    }
}

/** The ground of what floats: solid ([tint], the surface colour) with a thin border. */
@Composable
fun Modifier.floating(shape: CornerBasedShape, tint: Color = X.colors.surface) = clip(shape).background(tint).border(1.dp, X.colors.border, shape)

/** The ground of the bar over [page]: clear glass. */
@Composable
fun Modifier.glassBar(shape: CornerBasedShape, page: Page): Modifier {
    val c = X.colors
    val optics = remember { if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Optics() else null }
    val own = COVER[(glassLevel(UiPrefs.glass) - 1).coerceAtLeast(0)]
    val tint = c.surface
    val glass = remember(shape, c.dark, tint, own, page, optics) {
        val shadow = Shadow(18.dp, DpOffset(0.dp, 6.dp), Color.Black.copy(alpha = if (c.dark) 0.4f else 0.16f))
        Modifier.drawBackdrop(Behind(page), { shape }, {
            if (optics != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) renderEffect = optics.effect(shape, size, this, padding, own, c.dark)
            else blur(radius(FROSTED.toPx()))
        }, highlight = null, shadow = { shadow }, onDrawSurface = {
            // where the system cannot blur, the text under it must not show through
            if (optics == null) drawRect(tint, alpha = if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) 0.95f else 0.72f)
        })
    }
    return this then glass then Modifier.thick(shape, c.dark, 0.6f)
}

/** A drop of clear glass over [pages] (the lowest first) with [ground] on it; how far it is moved and held (0 to 1) is asked for each picture. */
@Composable
fun Modifier.loupe(shape: CornerBasedShape, pages: List<Page>, ground: Color, moved: () -> Float, held: () -> Float): Modifier {
    val dark = X.colors.dark
    val lens = remember { if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Loupe() else null }
    val glass = remember(shape, pages, ground, dark, lens) {
        Modifier.drawBackdrop(Behind(*pages.toTypedArray()), { shape }, {
            if (lens != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                padding = 26.dp.toPx()
                renderEffect = lens.effect(shape, size, this, padding, moved(), held())
            }
        }, highlight = null, shadow = { null }, onDrawSurface = { drawRect(ground) })
    }
    return this then glass then Modifier.thick(shape, dark)
}

/** On the drop of glass. */
fun clearGround(c: XColors) = c.text.copy(alpha = if (c.dark) 0.15f else 0.07f)

/** Around the open tab at rest: calm and dark, or in a colour its soft shade. */
fun openTab(c: XColors) = if (!c.mono()) c.accentSoft else if (c.dark) Color.Black.copy(alpha = 0.55f) else c.text.copy(alpha = 0.09f)

private fun XColors.mono() = accent.red == accent.green && accent.green == accent.blue
