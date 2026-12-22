package io.github.kerxs.xxtplus

import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentSize
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.min
import kotlin.math.roundToInt

/*
 * The hot fix download in the brand icon (desktop hotfixbadge.rs): the ring of light turns into a ring that
 * fills with the download; when the hot fix is ready the ring pulses and the notice grows out of
 * the icon to the middle of the screen (HotfixReveal). Closing it brings the icon back.
 * With 界面动画 off nothing changes and the notice simply appears.
 */

private const val RADIUS = 35f     // on the icon's own ring
private val InOut = CubicBezierEasing(0.65f, 0f, 0.35f, 1f)
private val Grow = CubicBezierEasing(0.22f, 1f, 0.36f, 1f)

/** The brand row's icon: the app icon, and over it the progress ring while a hot fix downloads. */
@Composable
fun BrandIcon(modifier: Modifier = Modifier) {
    val m = X.motion
    val busy = HotLoader.progress != null
    val morph by animateFloatAsState(if (busy && m.enabled) 1f else 0f, tween(if (m.enabled) 400 else 0, easing = InOut), label = "hotfixMorph")
    val fill by animateFloatAsState(HotLoader.progress ?: 0f, tween(if (m.enabled) 150 else 0), label = "hotfixFill")
    val pulse by animateFloatAsState(if (HotLoader.pending != null && fill >= 0.999f) 1.14f else 1f, tween(120), label = "hotfixPulse")
    Box(modifier.size(36.dp).onGloballyPositioned { Brand.iconRect = it.boundsInRoot() }) {
        Image(painterResource(R.drawable.brand_icon), null, Modifier.fillMaxSize())
        if (morph > 0f) Canvas(Modifier.fillMaxSize().graphicsLayer { alpha = morph; scaleX = pulse; scaleY = pulse }) {
            val k = size.width / 128f
            drawRoundRect(Color(0xFF0C0D1C), cornerRadius = CornerRadius(28f * k))
            drawCircle(Color(0xFF4A4A4A), RADIUS * k, style = Stroke(10f * k))
            if (morph >= 1f && fill > 0.001f) {
                val r = RADIUS * k
                drawArc(Color.White, -90f, 360f * fill, useCenter = false,
                    topLeft = Offset(64f * k - r, 64f * k - r), size = Size(2 * r, 2 * r), style = Stroke(10f * k))
            }
        }
    }
}

/**
 * 热更新 notice, grown out of the brand icon: position, size, corners and colour move together
 * from the icon to the centred card, the dim fades in, then the text appears.
 */
@Composable
fun HotfixReveal(label: String, notes: String, close: () -> Unit) {
    val c = X.colors
    val m = X.motion
    val from = Brand.iconRect
    val g = remember { Animatable(if (m.enabled && from != null) 0f else 1f) }
    val text = remember { Animatable(if (m.enabled) 0f else 1f) }
    LaunchedEffect(Unit) { g.animateTo(1f, tween(450, easing = Grow)) }
    LaunchedEffect(Unit) {
        kotlinx.coroutines.delay(if (m.enabled) 300L else 0L)
        text.animateTo(1f, tween(m.normal))
    }
    BackHandler(onBack = close)
    val density = LocalDensity.current
    var contentH by remember { mutableIntStateOf(0) }
    BoxWithConstraints(Modifier.fillMaxSize()
        .background(Color.Black.copy(alpha = 0.376f * g.value))
        .pointerInput(Unit) { detectTapGestures { } }) {
        val w = constraints.maxWidth.toFloat()
        val h = constraints.maxHeight.toFloat()
        val cw = min(w - with(density) { 40.dp.toPx() }, with(density) { 420.dp.toPx() })
        val ch = min(contentH.toFloat(), h - with(density) { 80.dp.toPx() })
        val end = Rect(Offset((w - cw) / 2, (h - ch) / 2), Size(cw, ch))
        val start = from ?: end
        val t = g.value
        fun mix(a: Float, b: Float) = a + (b - a) * t
        val r = Rect(mix(start.left, end.left), mix(start.top, end.top), mix(start.right, end.right), mix(start.bottom, end.bottom))
        val corner = mix(start.width * 28f / 128f, with(density) { Dimens.radiusLarge.toPx() })
        Box(Modifier
            .offset { IntOffset(r.left.roundToInt(), r.top.roundToInt()) }
            .size(with(density) { r.width.toDp() }, with(density) { r.height.toDp() })
            .clip(RoundedCornerShape(with(density) { corner.toDp() }))
            .background(lerp(Color(0xFF0C0D1C), c.surface, t))) {
            // laid out at the final width from the start: the card grows towards its real size
            Column(Modifier
                .wrapContentSize(Alignment.TopStart, unbounded = true)
                .requiredWidth(with(density) { cw.toDp() })
                .onSizeChanged { contentH = it.height }
                .alpha(text.value)
                .padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Text("热更新", color = c.text, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                Text(label, color = c.muted, fontSize = 13.sp)
                Text(notes, color = c.text, modifier = Modifier.heightIn(max = 320.dp).verticalScroll(rememberScrollState()))
                Row(Modifier.fillMaxWidth().padding(top = 4.dp), horizontalArrangement = Arrangement.End) {
                    XButton("知道了", close, kind = Kind.Primary)
                }
            }
        }
    }
}
