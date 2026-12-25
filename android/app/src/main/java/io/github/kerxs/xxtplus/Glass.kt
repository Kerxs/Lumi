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
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.GraphicsLayerScope
import androidx.compose.ui.graphics.asComposeRenderEffect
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
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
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
 * 液态玻璃: what floats over the pages (the bars, dialogs, notices) is a thick pane of glass.
 * In its middle what passes under it is only a soft light, so that words can be read there; at its round edge
 * it is sharp, bent and parted into its colours. Nothing is painted on the edge, and over a plain ground edge
 * and middle are alike. Cards and the background stay as they are. What is under a pane comes
 * from Backdrop (github.com/Kyant0/AndroidLiquidGlass, Apache-2.0), LENS is made from its lens. The same
 * sizes as on the desktop (glass.rs). Without 液态玻璃 what floats is solid.
 */

/** The preference as a number; anything unknown is none. */
fun glassLevel(mode: String) = when (mode) { "standard" -> 1; "ultra" -> 2; else -> 0 }

/** What this system leaves out of it, for the settings page; empty when it can do all of it. */
fun glassLimits(sdk: Int = Build.VERSION.SDK_INT) = when {
    sdk >= Build.VERSION_CODES.TIRAMISU -> ""
    sdk >= Build.VERSION_CODES.S -> "这台手机的系统只能做出模糊；弯折和彩边要 Android 13 或更新"
    else -> "这台手机的系统只能做出半透明；模糊要 Android 12，弯折和彩边要 Android 13"
}

/** How wide the edge of a pane is, from how far inside it shows things, how much of its own colour lies over its middle. */
private class Edge(val band: Dp, val bend: Dp, val own: Float)

/**
 * A level. [bar]: the bar with the tabs, the strip and buttons; [dialog]: with words to read. [split]: how far the
 * edge parts the colours; [soft]: how soft it shows things; [frost]: how soft the middle does (standard
 * deviations); [keep]: how strongly the edge shows them. The same numbers as in glass.rs and glasspane.rs.
 */
private class Level(val bar: Edge, val strip: Float, val dialog: Edge, val split: Float, val soft: Dp, val frost: Dp, val keep: Float)

private val LEVELS = listOf(
    Level(Edge(16.dp, 28.dp, 0.56f), 0.62f, Edge(20.dp, 34.dp, 0.70f), 0.30f, 1.4.dp, 12.dp, 0.8f),
    Level(Edge(18.dp, 34.dp, 0.46f), 0.52f, Edge(24.dp, 44.dp, 0.60f), 0.36f, 1.1.dp, 10.dp, 0.9f),
)

/** The saturation of the light in the middle of a pane. */
private const val LIVELY = 1.5f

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

half4 main(float2 p) {
    float2 h = size * 0.5;
    float2 c = p - offset - h;
    float rim = edge(inside(c, h, radiusAt(c)));
    float3 light = float3(content.eval(p).rgb);
    float grey = dot(light, float3(0.2126, 0.7152, 0.0722));
    float3 full = clamp(mix(float3(grey), light, lively), 0.0, 1.0);
    // light that is far from the pane's own (white under a dark one) would swallow the words on it
    float firm = own + (1.0 - own) * 0.75 * (1.0 - rim) * (grey - tint) * (grey - tint);
    float3 ground = mix(full, float3(tint), firm) - rim * shown(light);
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
private class Optics(private val level: Level, private val kind: Floats) {
    private val frost = RuntimeShader(FROST)
    private val lens = RuntimeShader(LENS)
    private val edge = if (kind == Floats.Dialog) level.dialog else level.bar

    /** [offset]: how much larger than the pane the picture is that the effect gets, on each side; [tint]: a grey. */
    fun effect(shape: CornerBasedShape, size: Size, density: Density, offset: Float, own: Float, tint: Float) = with(density) {
        val half = size.minDimension / 2
        for (s in listOf(frost, lens)) {
            s.shape(shape, size, this, offset, if (kind == Floats.Strip) 40.dp.toPx() else 0f)
            s.setFloatUniform("band", min(edge.band.toPx(), half * 0.84f))
            s.setFloatUniform("own", own)
            s.setFloatUniform("tint", tint)
            s.setFloatUniform("keep", level.keep)
        }
        frost.setFloatUniform("lively", LIVELY)
        lens.setFloatUniform("bend", min(edge.bend.toPx(), half * 2.1f))
        lens.setFloatUniform("split", level.split)
        fun through(shader: RuntimeShader, sigma: Dp): RenderEffect {
            val r = radius(sigma.toPx())
            return RenderEffect.createChainEffect(RenderEffect.createRuntimeShaderEffect(shader, "content"),
                RenderEffect.createBlurEffect(r, r, android.graphics.Shader.TileMode.CLAMP))
        }
        RenderEffect.createBlendModeEffect(through(frost, level.frost), through(lens, level.soft), BlendMode.PLUS).asComposeRenderEffect()
    }
}

/** A button lies over nothing but its own ground: it must not be bent past that. */
@RequiresApi(Build.VERSION_CODES.TIRAMISU)
private class Drop(private val level: Level) {
    private val lens = RuntimeShader(DROP)

    fun effect(shape: CornerBasedShape, size: Size, density: Density) = with(density) {
        val half = size.minDimension / 2
        lens.shape(shape, size, this, 0f)
        lens.setFloatUniform("band", min(level.bar.band.toPx(), half * 0.5f))
        lens.setFloatUniform("bend", min(level.bar.bend.toPx(), half * 0.75f))
        lens.setFloatUniform("split", level.split)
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
    if (UiPrefs.glass == "none") return null
    val bg = X.colors.bg
    val draw: ContentDrawScope.() -> Unit = remember(bg) { { drawRect(bg); drawContent() } }
    val layer = rememberLayerBackdrop(onDraw = draw)
    return remember(layer) { Page(layer) }
}

/** This is what [page] shows. */
fun Modifier.shownAs(page: Page?): Modifier =
    if (page == null) this else onGloballyPositioned { page.at = it }.layerBackdrop(page.layer)

private class Behind(val page: Page) : Backdrop {
    override val isCoordinatesDependent = true

    override fun DrawScope.drawBackdrop(density: Density, coordinates: LayoutCoordinates?, layerBlock: (GraphicsLayerScope.() -> Unit)?) {
        val under = page.at?.takeIf { it.isAttached } ?: return
        if (coordinates == null || !coordinates.isAttached) return
        // by the place on the screen: a dialog is a window of its own
        val at = coordinates.positionOnScreen() - under.positionOnScreen()
        translate(-at.x, -at.y) { drawLayer(page.layer.graphicsLayer) }
    }
}

/** What floats: the bar with the tabs; the strip across the top of the window; a dialog, whose texts are read. */
enum class Floats { Bar, Strip, Dialog }

/** The ground of what floats over [page]: solid ([tint], the surface colour) with a thin border, or a pane of glass. */
@Composable
fun Modifier.floating(shape: CornerBasedShape, page: Page? = LocalPage.current, tint: Color = X.colors.surface, kind: Floats = Floats.Dialog): Modifier {
    val c = X.colors
    val number = glassLevel(UiPrefs.glass)
    if (number == 0 || page == null) return clip(shape).background(tint).border(1.dp, c.border, shape)
    val level = LEVELS[number - 1]
    val optics = remember(level, kind) { if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Optics(level, kind) else null }
    // dark words on a light pane are lost sooner over something dark
    val own = (when (kind) { Floats.Bar -> level.bar.own; Floats.Strip -> level.strip; Floats.Dialog -> level.dialog.own }) + if (c.dark) 0f else 0.1f
    // a little lighter than the cards, so that the pane can be seen where nothing passes under it
    val body = if (c.dark) lerp(tint, Color.White, 0.09f) else tint
    val glass = remember(shape, level, c.dark, body, own, page, optics) {
        val shadow = if (kind == Floats.Strip) null else Shadow(18.dp, DpOffset(0.dp, 6.dp), Color.Black.copy(alpha = if (c.dark) 0.4f else 0.16f))
        Modifier.drawBackdrop(Behind(page), { shape }, {
            if (optics != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) renderEffect = optics.effect(shape, size, this, padding, own, body.green)
            else blur(radius(level.frost.toPx()))
        }, highlight = null, shadow = { shadow }, onDrawSurface = {
            // where the system cannot blur, the text under it must not show through
            if (optics == null) drawRect(body, alpha = if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) 0.95f else own)
        })
    }
    return this then glass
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
    val drop = remember(number) { Drop(LEVELS[number - 1]) }
    return clip(shape).graphicsLayer { if (size.minDimension > 0f) renderEffect = drop.effect(shape, size, this) }
}

/** The ground of a glass button without a colour of its own: clear, so that the pane or the card under it is seen. */
fun clearGround(c: XColors, pressed: Boolean) = c.text.copy(alpha = (if (c.dark) 0.085f else 0.06f) * if (pressed) 1.6f else 1f)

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
