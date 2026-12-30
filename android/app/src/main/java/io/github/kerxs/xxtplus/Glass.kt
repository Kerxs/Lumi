package io.github.kerxs.xxtplus

import androidx.compose.ui.draw.drawBehind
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
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode as ComposeBlend
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorFilter
import androidx.compose.ui.graphics.GraphicsLayerScope
import androidx.compose.ui.graphics.asComposeRenderEffect
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionOnScreen
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.addOutline
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import androidx.core.graphics.scale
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
 * 液态玻璃: what floats over the pages (the bars, dialogs, notices) is a thick pane of glass.
 * It is frosted up to its very edge, where the light is bent a little; a fine line of light lies on the edge
 * ([thick]). Cards and the background stay as they are. What is under a pane comes
 * from Backdrop (github.com/Kyant0/AndroidLiquidGlass, Apache-2.0), LENS is made from its lens. The same
 * sizes as on the desktop (glass.rs). Without 液态玻璃 what floats is solid; and as long as 底板也用液态玻璃 is off
 * (as it is at first) only what is pressed is of glass.
 */

/** The preference as a number; anything unknown is none. */
fun glassLevel(mode: String) = when (mode) { "standard" -> 1; "ultra" -> 2; else -> 0 }

/** What this system leaves out of it, for the settings page; empty when it can do all of it. */
fun glassLimits(sdk: Int = Build.VERSION.SDK_INT) = when {
    sdk >= Build.VERSION_CODES.TIRAMISU -> ""
    sdk >= Build.VERSION_CODES.S -> "这台手机的系统只能做出模糊；弯折和彩边要 Android 13 或更新"
    else -> "这台手机的系统只能做出半透明；模糊要 Android 12，弯折和彩边要 Android 13"
}

/**
 * One recipe for every pane, measured on a phone's control centre (the same in glass.rs and glasspane.rs): frosted up
 * to the very edge, where the light is bent a little and hardly parted, and some white over it. [own]: how much
 * white, in the dark look and in the light one, whose dark words need more.
 */
private class Level(val own: Float, val ownLight: Float, val bar: Float)

/** 标准 is a little milkier than 极致. */
private val LEVELS = listOf(Level(0.28f, 0.68f, 0.72f), Level(0.20f, 0.62f, 0.6f))
private val BAND = 14.dp
private val BENT = 22.dp
private const val SPLIT = 0.1f
private const val KEEP = 0.9f
/** How soft the middle and the edge show things (standard deviations). */
private val FROSTED = 16.dp
private val EDGE = 11.dp

/**
 * The bar and the strip are clear: what goes on under them stays sharp, only [Level.bar] of a grey (in the light look
 * of white) lies over it, and their edge parts its colours a little. Measured on the picture of a bar the user chose
 * (softer was tried and turned down); dialogs, whose texts are read, stay frosted.
 */
private const val BAR_GREY = 0.21f
private val BAR_SOFT = 0.8.dp
private const val BAR_SPLIT = 0.4f

/** The saturation of the light in a pane. */
private const val LIVELY = 1.9f
/** In the dark look bright light is taken down before the white comes over it, or it would swallow the white words. */
private const val CALM = 0.92f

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
uniform float lively;
uniform float calm;        // how much bright light is taken down

half4 main(float2 p) {
    float2 h = size * 0.5;
    float2 c = p - offset - h;
    float rim = edge(inside(c, h, radiusAt(c)));
    float3 light = float3(content.eval(p).rgb);
    float grey = dot(light, float3(0.2126, 0.7152, 0.0722));
    float3 full = clamp(mix(float3(grey), light, lively), 0.0, 1.0);
    // white under white words would swallow them
    float3 ground = mix(full * (1.0 - calm * grey), float3(tint), own) - rim * shown(light);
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

/** The edge of a pane, to be added to [FROST]. On clear glass it is frosted too, up to the very edge. */
private const val LENS = "uniform shader content;\n" + PANE + BEND + """
half4 main(float2 p) {
    float2 h = size * 0.5;
    float2 c = p - offset - h;
    float r = radiusAt(c);
    float depth = inside(c, h, r);
    if (depth >= band) return half4(0.0, 0.0, 0.0, 1.0);
    return half4(half3(edge(depth) * shown(bent(p, c, h, r, depth).rgb)), 1.0);
}"""

/** A button: clear all over. Its ground may be one that lets things through: then how much so is bent with the colours. */
private const val DROP = "uniform shader content;\nuniform float band;\n" + SHAPE + BEND + """
half4 main(float2 p) {
    float2 h = size * 0.5;
    float2 c = p - offset - h;
    float r = radiusAt(c);
    float depth = inside(c, h, r);
    if (depth >= band) return content.eval(p);
    float4 it = bent(p, c, h, r, depth);
    return half4(half3(min(it.rgb, float3(it.a))), it.a);
}"""

/**
 * The drop of the tabs, measured on the picture it was made after. "held": it has swollen out of the bar, and a ring
 * along its edge shows what is outside, the edge of the bar pushed inwards, its colours far apart. "moved": it bends
 * what it passes at its sides; above and below hardly, for the words it lies around are close to there.
 */
private const val LOUPE = "uniform shader content;\n" + SHAPE + """
uniform float band;
uniform float bend;
uniform float held;         // how far the edge of the bar is pushed in
uniform float ring;
uniform float split;

half4 main(float2 p) {
    float2 h = size * 0.5;
    float2 c = p - offset - h;
    float r = radiusAt(c);
    float depth = max(inside(c, h, r), 0.0);
    float t = 1.0 - min(depth / band, 1.0);
    float2 n = outward(c, h, r);
    float by = (1.0 - sqrt(max(1.0 - t * t, 0.0))) * bend * (1.0 - 0.8 * abs(n.y)) - held * (1.0 - smoothstep(ring, ring * 1.7, depth));
    if (abs(by) < 0.01) return content.eval(p);
    float4 seen = float4(0.0);
    float4 sum = float4(0.0);
    for (int i = 0; i < 15; i++) {
        float k = float(i) / 7.0 - 1.0;
        float4 tone = max(1.0 - abs(float4(k) - float4(-0.6, 0.0, 0.6, 0.0)) / float4(0.75, 0.7, 0.75, 1.1), 0.0);
        seen += float4(content.eval(p - n * (by * (1.0 + split * k)))) * tone;
        sum += tone;
    }
    float4 it = seen / sum;
    return half4(half3(min(it.rgb, float3(it.a))), it.a);
}"""

@RequiresApi(Build.VERSION_CODES.TIRAMISU)
private fun RuntimeShader.shape(shape: CornerBasedShape, size: Size, density: Density, offset: Float, beyond: Float = 0f) = with(density) {
    val half = size.minDimension / 2
    setFloatUniform("size", size.width + 2 * beyond, size.height + beyond)
    setFloatUniform("offset", offset - beyond, offset - beyond)
    setFloatUniform("radii", min(shape.topStart.toPx(size, this), half), min(shape.topEnd.toPx(size, this), half),
        min(shape.bottomEnd.toPx(size, this), half), min(shape.bottomStart.toPx(size, this), half))
}

/** A pane. For a strip only the lower edge is one of glass, the others are the window's; so the pane goes on beyond them. */
@RequiresApi(Build.VERSION_CODES.TIRAMISU)
private class Optics(private val kind: Floats, private val small: Boolean) {
    private val clear = kind != Floats.Dialog && !small
    private val frost = RuntimeShader(FROST)
    private val lens = RuntimeShader(LENS)

    /** [offset]: how much larger than the pane the picture is that the effect gets, on each side. */
    fun effect(shape: CornerBasedShape, size: Size, density: Density, offset: Float, own: Float, dark: Boolean) = with(density) {
        val half = size.minDimension / 2
        for (s in listOf(frost, lens)) {
            s.shape(shape, size, this, offset, if (kind == Floats.Strip) 40.dp.toPx() else 0f)
            s.setFloatUniform("band", min(BAND.toPx(), half * if (small) 0.42f else 0.84f))
            s.setFloatUniform("own", own)
            s.setFloatUniform("tint", if (clear && dark) BAR_GREY else 1f)
            s.setFloatUniform("keep", KEEP)
        }
        frost.setFloatUniform("lively", if (clear) 1f else LIVELY)
        frost.setFloatUniform("calm", if (dark && !clear) CALM else 0f)
        lens.setFloatUniform("bend", min(BENT.toPx(), half * if (small) 0.8f else 2.1f))
        lens.setFloatUniform("split", if (clear) BAR_SPLIT else SPLIT)
        fun through(shader: RuntimeShader, sigma: Dp): RenderEffect {
            val r = radius(sigma.toPx())
            return RenderEffect.createChainEffect(RenderEffect.createRuntimeShaderEffect(shader, "content"),
                RenderEffect.createBlurEffect(r, r, android.graphics.Shader.TileMode.CLAMP))
        }
        RenderEffect.createBlendModeEffect(through(frost, if (clear) BAR_SOFT else FROSTED), through(lens, if (clear) BAR_SOFT else if (small) 6.dp else EDGE), BlendMode.PLUS).asComposeRenderEffect()
    }
}

/** A button lies over nothing but its own ground: it must not be bent past that. */
@RequiresApi(Build.VERSION_CODES.TIRAMISU)
private class Drop {
    private val lens = RuntimeShader(DROP)

    fun effect(shape: CornerBasedShape, size: Size, density: Density) = with(density) {
        val half = size.minDimension / 2
        lens.shape(shape, size, this, 0f)
        lens.setFloatUniform("band", min(BAND.toPx(), half * 0.5f))
        lens.setFloatUniform("bend", min(BENT.toPx(), half * 0.75f))
        lens.setFloatUniform("split", SPLIT)
        RenderEffect.createRuntimeShaderEffect(lens, "content").asComposeRenderEffect()
    }
}

/** A clear drop that is moved over things: it bends them far and parts their colours, by [much] (0: not at all). */
@RequiresApi(Build.VERSION_CODES.TIRAMISU)
private class Loupe {
    private val lens = RuntimeShader(LOUPE)

    /** [offset]: how much larger than the drop the picture is that the effect gets, on each side. */
    fun effect(shape: CornerBasedShape, size: Size, density: Density, offset: Float, moved: Float, held: Float) = with(density) {
        lens.shape(shape, size, this, offset)
        lens.setFloatUniform("band", min(16.dp.toPx(), size.minDimension * 0.3f))
        lens.setFloatUniform("bend", 30.dp.toPx() * moved)
        lens.setFloatUniform("held", 5.5.dp.toPx() * held)
        lens.setFloatUniform("ring", 10.dp.toPx())
        lens.setFloatUniform("split", 0.5f)
        RenderEffect.createRuntimeShaderEffect(lens, "content").asComposeRenderEffect()
    }
}

// ---------------------------------------------------------------- what is under a floating pane

/** A part of the window that can be seen through what floats over it, also from another window. */
class Page internal constructor(internal val layer: LayerBackdrop) {
    internal var at: LayoutCoordinates? = null
}

/** The whole window's, for the dialogs; null without 液态玻璃. */
val LocalPage = staticCompositionLocalOf<Page?> { null }

/** How much of the top and the bottom of a page is under the glass bars. */
val LocalBarSpace = compositionLocalOf { PaddingValues(0.dp) }

@Composable
fun rememberPage(): Page? {
    if (!UiPrefs.glassPanes || UiPrefs.glass == "none") return null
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
            // by the place on the screen: a dialog is a window of its own
            val at = coordinates.positionOnScreen() - under.positionOnScreen()
            translate(-at.x, -at.y) { drawLayer(page.layer.graphicsLayer) }
        }
    }
}

/** A picture of what is under a window of our own over another app, and where on the screen it was taken. */
class Under(bitmap: android.graphics.Bitmap, private val left: Int, private val top: Int) {
    private val image = bitmap.asImageBitmap()
    private val light = bitmap.scale(8, 16).let { s ->
        val px = IntArray(8 * 16).also { s.getPixels(it, 0, 8, 0, 0, 8, 16) }
        px.map { (it shr 16 and 255) * 0.2126 + (it shr 8 and 255) * 0.7152 + (it and 255) * 0.0722 }.average().toFloat() / 255f
    }

    /** What dark glass stands on is dimmed first, a white page the most, as the control centre of a phone does. */
    fun seen(dark: Boolean): Backdrop = object : Backdrop {
        private val dim = if (dark) (0.14f / max(light, 0.01f)).coerceIn(0.14f, 1f) else 1f
        private val filter = if (dim < 1f) ColorFilter.tint(Color(dim, dim, dim), ComposeBlend.Modulate) else null
        override val isCoordinatesDependent = true

        override fun DrawScope.drawBackdrop(density: Density, coordinates: LayoutCoordinates?, layerBlock: (GraphicsLayerScope.() -> Unit)?) {
            if (coordinates == null || !coordinates.isAttached) return
            val at = coordinates.positionOnScreen()
            translate(left - at.x, top - at.y) { drawImage(image, colorFilter = filter) }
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

/** What floats: the bar with the tabs; the strip across the top of the window; a dialog, whose texts are read. */
enum class Floats { Bar, Strip, Dialog }

/** The ground of what floats over [page]: solid ([tint], the surface colour) with a thin border, or a pane of glass. */
@Composable
fun Modifier.floating(shape: CornerBasedShape, page: Page? = LocalPage.current, tint: Color = X.colors.surface, kind: Floats = Floats.Dialog) =
    pane(shape, remember(page) { page?.let { Behind(it) } }, tint, kind)

/** [floating] over what [under] shows. Not [lifted]: without a shadow, a key on another pane, with more white. */
@Composable
fun Modifier.pane(shape: CornerBasedShape, under: Backdrop?, tint: Color = X.colors.surface, kind: Floats = Floats.Dialog, lifted: Boolean = true): Modifier {
    val c = X.colors
    val number = glassLevel(UiPrefs.glass)
    if (number == 0 || under == null) return clip(shape).background(tint).border(1.dp, c.border, shape)
    val optics = remember(kind, lifted) { if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Optics(kind, small = !lifted) else null }
    val own = LEVELS[number - 1].let { if (kind != Floats.Dialog && lifted) it.bar else if (c.dark) it.own else it.ownLight } + if (lifted) 0f else if (c.dark) 0.12f else 0.08f
    val glass = remember(shape, lifted, c.dark, tint, own, under, optics) {
        val shadow = if (kind == Floats.Strip || !lifted) null else Shadow(18.dp, DpOffset(0.dp, 6.dp), Color.Black.copy(alpha = if (c.dark) 0.4f else 0.16f))
        Modifier.drawBackdrop(under, { shape }, {
            if (optics != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) renderEffect = optics.effect(shape, size, this, padding, own, c.dark)
            else blur(radius(FROSTED.toPx()))
        }, highlight = null, shadow = { shadow }, onDrawSurface = {
            // where the system cannot blur, the text under it must not show through
            if (optics == null) drawRect(tint, alpha = if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) 0.95f else 0.72f)
        })
    }
    return this then glass then if (kind == Floats.Strip) Modifier else Modifier.thick(shape, c.dark, if (kind == Floats.Bar) 0.6f else 1f)
}

/** A drop of clear glass over [pages] (the lowest first) with [ground] on it; how far it is moved and held (0 to 1) is asked for each picture. */
@Composable
fun Modifier.loupe(shape: CornerBasedShape, pages: List<Page>, ground: Color, moved: () -> Float, held: () -> Float): Modifier {
    val dark = X.colors.dark
    val lens = remember { if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Loupe() else null }
    val glass = remember(shape, pages, ground, dark, lens) {
        Modifier.drawBackdrop(Behind(*pages.toTypedArray()), { shape }, {
            if (lens != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                padding = 12.dp.toPx()
                renderEffect = lens.effect(shape, size, this, padding, moved(), held())
            }
        }, highlight = null, shadow = { null }, onDrawSurface = { drawRect(ground) })
    }
    return this then glass then Modifier.thick(shape, dark)
}

// ---------------------------------------------------------------- buttons

/**
 * What is drawn here seen through the edge of a small pane of glass: the ground of a button with the light
 * of the finger on it, the highlight of the segmented control. Not the words, which lie on the glass.
 */
@Composable
fun Modifier.underGlass(shape: CornerBasedShape): Modifier {
    val number = glassLevel(UiPrefs.glass)
    if (number == 0 || Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return clip(shape)
    val drop = remember { Drop() }
    return clip(shape).graphicsLayer { if (size.minDimension > 0f) renderEffect = drop.effect(shape, size, this) }
}

/** The ground of a glass button without a colour of its own: clear, so that the pane or the card under it is seen. */
fun clearGround(c: XColors, pressed: Boolean) = c.text.copy(alpha = (if (c.dark) 0.15f else 0.07f) * if (pressed) 1.6f else 1f)

/** Around the open tab at rest: calm and dark, or in a colour its soft shade. */
fun openTab(c: XColors) = if (!c.mono()) c.accentSoft else if (c.dark) Color.Black.copy(alpha = 0.55f) else c.text.copy(alpha = 0.09f)

private fun XColors.mono() = accent.red == accent.green && accent.green == accent.blue

/** The ground of a glass button: [color] with a little more light above than below, and the finger's light at [at]. */
fun DrawScope.glassGround(color: Color, dark: Boolean, at: Offset, light: Float) {
    // a bright ground cannot get brighter, and shade makes it look dirty; on a dark one much light looks like dust
    val bright = color.compositeOver(if (dark) Color.Black else Color.White).luminance() > 0.5f
    drawRect(color)
    drawRect(Brush.verticalGradient(0f to Color.White.copy(alpha = if (bright) 0.3f else 0.1f), 0.6f to Color.White.copy(alpha = 0f)))
    drawRect(Brush.verticalGradient(0.4f to Color.Black.copy(alpha = 0f), 1f to Color.Black.copy(alpha = if (bright) 0.05f else 0.12f)))
    if (light > 0f) drawRect(Brush.radialGradient(0f to Color.White.copy(alpha = 0.75f * light), 0.35f to Color.White.copy(alpha = 0.28f * light),
        1f to Color.Transparent, center = at, radius = size.height * 1.5f))
}
