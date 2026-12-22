package io.github.kerxs.xxtplus

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** Where the top-left brand icon is (root coordinates): the splash logo lands there. */
object Brand {
    var iconRect by mutableStateOf<Rect?>(null)
    var titleRect by mutableStateOf<Rect?>(null)
}

const val BRAND_TITLE = "Lumi 课光"

/**
 * Top-left brand, like the desktop nav pane: icon + Lumi 课光.
 * While the splash logo flies in it is hidden; on landing the icon and title appear in the
 * same frame the identical flying copy disappears, so nothing flashes.
 */
@Composable
fun BrandRow(hidden: Boolean, modifier: Modifier = Modifier) {
    val c = X.colors
    val a = if (hidden) 0f else 1f
    Row(modifier.alpha(a), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        BrandIcon()
        Text(BRAND_TITLE, color = c.text, fontSize = 15.sp, fontWeight = FontWeight.SemiBold,
            modifier = Modifier.onGloballyPositioned { Brand.titleRect = it.boundsInRoot() })
    }
}

private const val SPLASH_TEXT = "Lumi 课光"
private val InOutCubic = CubicBezierEasing(0.65f, 0f, 0.35f, 1f)

enum class SplashPhase { Splash, Fly, Done }

/** The icon's star on the 128-unit grid (`python assets/render_icon.py outline`), bent with the ring. */
private const val STAR = "M 101.5 26.5 L 100.4 27.6 L 98.1 30.8 L 96.1 35.9 L 95.6 42.2 L 96.4 49.4 L 97.5 56.6 L 98.0 62.2 L 98.0 64.3 L 97.9 62.2 L 96.9 56.7 L 93.6 50.7 L 88.4 47.2 L 83.0 47.3 L 78.6 49.7 L 75.7 52.3 L 74.6 53.4 L 75.7 52.3 L 78.3 49.4 L 80.7 45.0 L 80.8 39.6 L 77.3 34.4 L 71.3 31.1 L 65.8 30.1 L 63.7 30.0 L 65.8 30.0 L 71.4 30.5 L 78.6 31.6 L 85.8 32.4 L 92.1 31.9 L 97.2 29.9 L 100.4 27.6 Z"
private const val STAR_X = 88.04f       // its middle, on the ring
private const val STAR_Y = 39.96f

/** The ring from the star's place clockwise, [sweep] degrees of it, and the star at [size] times its size. */
private fun DrawScope.drawLight(star: Path, sweep: Float, size: Float) {
    val k = this.size.width / 128f
    if (sweep > 0.5f) {
        val box = Size(68f * k, 68f * k)
        for ((colour, width) in listOf(Color(0x408C9CFF) to 9f, Color(0xFFE2DCFF) to 3.6f))
            drawArc(colour, -45f, sweep, false, Offset(30f * k, 30f * k), box, style = Stroke(width * k))
    }
    if (size > 0f) withTransform({
        scale(k, k, Offset.Zero)
        scale(size, size, Offset(STAR_X, STAR_Y))
    }) { drawPath(star, Color.White) }
}

/**
 * The light goes round (same timeline as the desktop splash.slint, same movement as
 * assets/make_icon_svg.py): the dark tile grows, the ring of light is drawn once round, and
 * when it has closed the star lights up where the ends met and the glow comes up; "Lumi 课光"
 * slides out from behind the icon; when the app behind is ready ([loaded]) the logo moves to the brand row in the top-left.
 * [phase] drives what AppRoot shows underneath.
 */
@Composable
fun SplashOverlay(loaded: Boolean, status: String, phase: SplashPhase, onPhase: (SplashPhase) -> Unit) {
    val c = X.colors
    var logoRect by remember { mutableStateOf<Rect?>(null) }
    // The logo's coordinates: its start is read when it takes off. The row slides with a graphics
    // layer (the name coming out), which does not call onGloballyPositioned again, so a rect kept
    // from that callback could be from before the slide ended and the icon landed beside its place.
    val logoAt = remember { arrayOfNulls<LayoutCoordinates>(1) }
    var textRect by remember { mutableStateOf<Rect?>(null) }
    var wordWidth by remember { mutableFloatStateOf(0f) }   // unclipped (boundsInRoot is cut by the mask)
    val star = remember { PathParser().parsePathString(STAR).toPath() }
    val tile = remember { Animatable(0f) }      // the dark tile
    val run = remember { Animatable(0f) }       // how much of the ring is drawn, degrees
    val open = remember { Animatable(0f) }      // the star opening, once the ring has closed
    val glow = remember { Animatable(0f) }      // the icon's own picture over the drawn light
    val word = remember { Animatable(0f) }      // the name sliding out
    var introDone by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) {
        launch { tile.animateTo(1f, tween(300, easing = OutBack)) }
        delay(200)
        run.animateTo(360f, tween(640, easing = CubicBezierEasing(0.45f, 0f, 0.2f, 1f)))
        launch { open.animateTo(1f, tween(300, easing = OutBack)) }
        launch { glow.animateTo(1f, tween(280, delayMillis = 120, easing = OutCubic)) }
        delay(380)
        word.animateTo(1f, tween(340, easing = OutCubic))
        delay(140)
        introDone = true
    }
    LaunchedEffect(introDone && loaded) {
        if (!introDone || !loaded || phase != SplashPhase.Splash) return@LaunchedEffect
        delay(220)
        onPhase(SplashPhase.Fly)
    }
    // One clock (ms) for the whole flight: the icon arrives first, then the text, then P, L, U, S.
    val clock = remember { Animatable(0f) }
    LaunchedEffect(phase) {
        if (phase != SplashPhase.Fly) return@LaunchedEffect
        snapshotFlow { Brand.iconRect }.first { it != null }
        delay(16)  // one frame for the page underneath to lay out
        logoAt[0]?.takeIf { it.isAttached }?.let { logoRect = it.boundsInRoot() }
        clock.animateTo(FLIGHT_END.toFloat(), tween(FLIGHT_END, easing = LinearEasing))
        onPhase(SplashPhase.Done)
    }
    if (phase == SplashPhase.Done) return

    // Splash backdrop: fades away as the logo starts to move, revealing the app underneath.
    val backdrop by animateFloatAsState(if (phase == SplashPhase.Splash) 1f else 0f, tween(260, easing = OutCubic), label = "backdrop")
    Box(Modifier.fillMaxSize()) {
        Box(Modifier.fillMaxSize().alpha(backdrop).background(c.bg)) {
            // Loading status only (no progress bar).
            Text(if (loaded) "准备就绪" else "$status…", color = c.muted, fontSize = 12.sp,
                modifier = Modifier.align(Alignment.BottomStart).navigationBarsPadding().padding(horizontal = 34.dp, vertical = 28.dp))
        }

        // The logo: measured at the centre, then flown with offset + scale (top-left origin).
        val start = logoRect
        val target = Brand.iconRect
        val t = clock.value
        val p = InOutCubic.transform((t / FLIGHT_MS).coerceIn(0f, 1f))
        val flying = start != null && target != null && phase == SplashPhase.Fly
        val dx = if (flying) (target!!.left - start!!.left) * p else 0f
        val dy = if (flying) (target!!.top - start!!.top) * p else 0f
        val s1 = if (flying) target!!.width / start!!.width else 1f
        val s = 1f + (s1 - 1f) * p
        // The wordmark (inside the scaled row) heads for the title and fades out as the pieces arrive.
        val title = Brand.titleRect
        val tr = textRect
        val (tx, ty) = if (flying && title != null && tr != null) {
            val finalX = target!!.left + (tr.left - start!!.left) * s1
            val finalY = target.top + (tr.top - start.top) * s1
            ((title.left - finalX) / s1) to ((title.top - finalY) / s1)
        } else 0f to 0f
        val wordmarkAlpha = if (flying) 1f - ((t - 200f) / 240f).coerceIn(0f, 1f) else 1f
        val density = LocalDensity.current
        // Before the name is out the icon sits in the middle; the row slides left as the name appears.
        val shift = (wordWidth + with(density) { 27.dp.toPx() }) / 2f * (1f - word.value)
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
            Row(
                Modifier.graphicsLayer { translationX = shift }
                    .offset { IntOffset(dx.roundToInt(), dy.roundToInt()) }
                    .offset(y = (-12).dp)
                    .graphicsLayer {
                        scaleX = s; scaleY = s
                        transformOrigin = TransformOrigin(0f, 0f)
                    },
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Box(Modifier.size(96.dp)   // square, like the desktop icon
                    .onGloballyPositioned {
                        logoAt[0] = it
                        if (phase == SplashPhase.Splash) logoRect = it.boundsInRoot()
                    }) {
                    Image(painterResource(R.drawable.brand_tile), null, Modifier.fillMaxSize().graphicsLayer {
                        val g = tile.value
                        alpha = if (glow.value >= 1f) 0f else g.coerceIn(0f, 1f)
                        scaleX = 0.55f + 0.45f * g; scaleY = scaleX
                    })
                    Canvas(Modifier.fillMaxSize()) {
                        if (glow.value < 1f) drawLight(star, run.value, open.value)
                    }
                    // The real icon: its soft light comes up over the drawn one, and what lands in the
                    // brand row is the very same picture.
                    Image(painterResource(R.drawable.brand_icon), null, Modifier.fillMaxSize().alpha(glow.value))
                }
                // 40 sp text and a 27 dp gap: scaled with the icon (96 -> 36 dp) they become the
                // brand's 15 sp title and 10 dp gap.
                Spacer(Modifier.width(27.dp))
                // The name comes out from behind the icon: clipped to its own box while it slides.
                Box(if (phase == SplashPhase.Splash) Modifier.clipToBounds() else Modifier) {
                    Box(Modifier.graphicsLayer {
                        translationX = tx * p - (wordWidth + 27.dp.toPx()) * (1f - word.value)
                        translationY = ty * p
                    }, contentAlignment = Alignment.CenterStart) {
                        Text(SPLASH_TEXT, color = c.text, fontSize = 40.sp, fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.alpha(wordmarkAlpha * word.value.coerceIn(0f, 1f))
                                .onGloballyPositioned {
                                    wordWidth = it.size.width.toFloat()
                                    if (phase == SplashPhase.Splash) textRect = it.boundsInRoot()
                                })
                    }
                }
            }
        }
        if (flying && title != null && tr != null) TitlePieces(t, tr, title)
    }
}

private const val FLIGHT_MS = 560
// Characters that fly on their own (spaces only take up room): L, u, m, i, 课, 光.
private val PIECE_STARTS = BRAND_TITLE.indices.filter { !BRAND_TITLE[it].isWhitespace() }
private fun pieceDelay(i: Int) = 90 + i * 45           // first one 90 ms after the icon, then every 45 ms
private val FLIGHT_END = FLIGHT_MS + pieceDelay(PIECE_STARTS.size - 1)

/**
 * The title one character at a time — L, u, m, i, 课, 光 — each flying on its own a little later
 * than the one before, its real font size going from 40 sp to 15 sp, so it ends as native text
 * exactly where BrandRow draws that character (positions from the full title's glyph positions).
 */
@Composable
private fun TitlePieces(t: Float, from: Rect, to: Rect) {
    val c = X.colors
    val measurer = rememberTextMeasurer()
    // Same base style as BrandRow's title (LocalTextStyle), so the line box — and the glyphs'
    // vertical position — match exactly when the pieces land.
    val base = LocalTextStyle.current
    fun style(size: Float) = base.merge(TextStyle(color = c.text, fontSize = size.sp, fontWeight = FontWeight.SemiBold))
    val big = remember(BRAND_TITLE) { measurer.measure(BRAND_TITLE, style(40f)) }
    val small = remember(BRAND_TITLE) { measurer.measure(BRAND_TITLE, style(15f)) }
    PIECE_STARTS.forEachIndexed { i, at ->
        val end = at + 1
        val delayMs = pieceDelay(i)
        val q = InOutCubic.transform(((t - delayMs) / FLIGHT_MS).coerceIn(0f, 1f))
        val alpha = ((t - (150f + delayMs / 2f)) / 240f).coerceIn(0f, 1f)
        val x0 = from.left + big.getHorizontalPosition(at, true)
        val x1 = to.left + small.getHorizontalPosition(at, true)
        val size = 40f + (15f - 40f) * q
        val piece = BRAND_TITLE.substring(at, end)
        // Baseline alignment: a lone Latin letter gets a shorter line box than the mixed CJK title,
        // so placing it by its top would sit it higher than in the real title.
        val pieceBig = remember(piece) { measurer.measure(piece, style(40f)) }
        val pieceSmall = remember(piece) { measurer.measure(piece, style(15f)) }
        val dy0 = big.firstBaseline - pieceBig.firstBaseline
        val dy1 = small.firstBaseline - pieceSmall.firstBaseline
        Text(piece, style = style(size), softWrap = false, maxLines = 1,
            modifier = Modifier.graphicsLayer {
                translationX = x0 + (x1 - x0) * q
                translationY = from.top + dy0 + (to.top + dy1 - from.top - dy0) * q
                this.alpha = alpha
            })
    }
}
