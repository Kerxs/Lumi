package io.github.kerxs.xxtplus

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
import com.kyant.backdrop.effects.effect
import com.kyant.backdrop.shadow.Shadow
import kotlin.math.min

/*
 * 液态玻璃: what floats over the pages (the bars, dialogs, notices) is a thick pane of glass.
 * What passes under it is softened a little, bent at its round edge and parted into its colours there;
 * nothing is painted on the edge. Cards and the background stay as they are. What is under a pane comes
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

/**
 * A level: how wide the edge is, from how far inside it shows things, how far it parts their colours, how
 * soft they are and how much of the pane's own colour lies over them.
 */
private class Level(val band: Dp, val bend: Dp, val split: Float, val soft: Dp, val tint: Float)

private val LEVELS = listOf(Level(24.dp, 60.dp, 0.18f, 5.dp, 0.36f), Level(34.dp, 100.dp, 0.30f, 3.dp, 0.22f))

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
 * From Backdrop's lens (Copyright 2025 Kyant, Apache License 2.0; internal/Shaders.kt). Changed: the
 * colours part evenly all along the edge and pass into each other.
 */
private const val LENS = "uniform shader content;\nuniform float band;\nuniform float bend;\nuniform float split;\n" + SHAPE + """
half4 main(float2 p) {
    float2 h = size * 0.5;
    float2 c = p - offset - h;
    float r = radiusAt(c);
    float depth = inside(c, h, r);
    if (depth >= band) return content.eval(p);
    float t = 1.0 - max(depth, 0.0) / band;
    float by = (1.0 - sqrt(max(1.0 - t * t, 0.0))) * bend;
    float2 n = outward(c, h, r);
    float3 seen = float3(0.0);
    float3 sum = float3(0.0);
    for (int i = 0; i < 15; i++) {
        float k = float(i) / 7.0 - 1.0;             // red .. violet, which bends most
        float3 tone = max(1.0 - abs(float3(k) - float3(-0.6, 0.0, 0.6)) / float3(0.75, 0.7, 0.75), 0.0);
        seen += float3(content.eval(p - n * (by * (1.0 + split * k))).rgb) * tone;
        sum += tone;
    }
    return half4(half3(seen / sum), 1.0);
}"""

/** [strip]: only the lower edge is one of glass, the others are the window's; so the pane goes on beyond them. */
@RequiresApi(Build.VERSION_CODES.TIRAMISU)
private class Optics(private val level: Level, private val strip: Boolean) {
    private val lens = RuntimeShader(LENS)

    private fun RuntimeShader.shape(shape: CornerBasedShape, size: Size, density: Density, offset: Float) = with(density) {
        val half = size.minDimension / 2
        val beyond = if (strip) 40.dp.toPx() else 0f
        setFloatUniform("size", size.width + 2 * beyond, size.height + beyond)
        setFloatUniform("offset", offset - beyond, offset - beyond)
        setFloatUniform("radii", min(shape.topStart.toPx(size, this), half), min(shape.topEnd.toPx(size, this), half),
            min(shape.bottomEnd.toPx(size, this), half), min(shape.bottomStart.toPx(size, this), half))
    }

    /**
     * [offset]: how much larger than the pane the picture is that the effect gets, on each side. [small]:
     * a button, over nothing but its own ground: it must not be bent past that.
     */
    fun bent(shape: CornerBasedShape, size: Size, density: Density, offset: Float, small: Boolean = false) = with(density) {
        val half = size.minDimension / 2
        lens.shape(shape, size, this, offset)
        lens.setFloatUniform("band", min(level.band.toPx(), half * if (small) 0.5f else 0.84f))
        lens.setFloatUniform("bend", min(level.bend.toPx(), half * if (small) 0.75f else 2.1f))
        lens.setFloatUniform("split", level.split)
        android.graphics.RenderEffect.createRuntimeShaderEffect(lens, "content").asComposeRenderEffect()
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
    val optics = remember(level, kind) { if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) Optics(level, kind == Floats.Strip) else null }
    // where the system cannot blur, the text under it must not show through
    val own = if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) 0.95f else if (kind == Floats.Bar) level.tint else level.tint + if (c.dark) 0.08f else 0.2f
    // a little lighter than the cards, so that the pane can be seen where nothing passes under it
    val body = if (c.dark) lerp(tint, Color.White, 0.09f) else tint
    val glass = remember(shape, level, c.dark, body, own, page, optics) {
        val shadow = if (kind == Floats.Strip) null else Shadow(18.dp, DpOffset(0.dp, 6.dp), Color.Black.copy(alpha = if (c.dark) 0.4f else 0.16f))
        Modifier.drawBackdrop(Behind(page), { shape }, {
            blur(level.soft.toPx())
            if (optics != null && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) effect(optics.bent(shape, size, this, padding))
        }, highlight = null, shadow = { shadow }, onDrawSurface = { drawRect(body, alpha = own) })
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
    val optics = remember(number) { Optics(LEVELS[number - 1], strip = false) }
    return clip(shape).graphicsLayer {
        if (size.minDimension > 0f) renderEffect = optics.bent(shape, size, this, 0f, small = true)
    }
}

/** The ground of a glass button: [color] with a little more light above than below, and the finger's light at [at]. */
fun DrawScope.glassGround(color: Color, dark: Boolean, at: Offset, light: Float) {
    // a bright ground cannot get brighter, and shade makes it look dirty
    val bright = color.luminance() > 0.5f
    drawRect(color)
    drawRect(Brush.verticalGradient(0f to Color.White.copy(alpha = if (dark) 0.14f else 0.3f), 0.55f to Color.White.copy(alpha = 0f)))
    drawRect(Brush.verticalGradient(0.45f to Color.Black.copy(alpha = 0f), 1f to Color.Black.copy(alpha = if (bright) 0.08f else 0.2f)))
    if (light > 0f) drawRect(Brush.radialGradient(0f to Color.White.copy(alpha = 0.75f * light), 0.35f to Color.White.copy(alpha = 0.28f * light),
        1f to Color.Transparent, center = at, radius = size.height * 1.5f))
}
