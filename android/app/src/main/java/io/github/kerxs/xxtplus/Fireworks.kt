package io.github.kerxs.xxtplus

import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.unit.dp
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.pow
import kotlin.math.sin

private class Rocket(val x: Float, val y: Float, val at: Float, light: Long, deep: Long, val reach: Float) {
    val light = Color(light)
    val deep = Color(deep)   // on the light look
}

private val ROCKETS = listOf(
    Rocket(0.24f, 0.3f, 0.0f, 0xFFFFC857, 0xFFD98E00, 0.22f),
    Rocket(0.74f, 0.22f, 0.35f, 0xFFFF5D73, 0xFFE0304E, 0.26f),
    Rocket(0.5f, 0.36f, 0.8f, 0xFF5AC8FA, 0xFF0A84D6, 0.24f),
    Rocket(0.16f, 0.18f, 1.3f, 0xFFB78CFF, 0xFF7C4DFF, 0.2f),
    Rocket(0.86f, 0.4f, 1.6f, 0xFF6EE7A0, 0xFF12A150, 0.22f),
    Rocket(0.52f, 0.17f, 2.1f, 0xFFFFC857, 0xFFD98E00, 0.3f),
)
private const val SECONDS = 4f

/**
 * 新年快乐: a few fireworks over the guide, once (desktop fireworks.slint, the same numbers).
 * Six rockets, each rises for 0.5 s and bursts into 24 sparks for 1.4 s; 4 s in all, once. It takes no touches.
 */
@Composable
fun Fireworks(ready: Boolean, modifier: Modifier = Modifier) {
    val motion = UiPrefs.motion
    var t by rememberSaveable { mutableFloatStateOf(0f) }
    LaunchedEffect(ready, motion) {
        if (!ready || !motion || t >= SECONDS) return@LaunchedEffect
        val before = t
        val start = withFrameNanos { it }
        while (t < SECONDS) withFrameNanos { t = before + (it - start) / 1e9f }
    }
    val dark = X.colors.dark
    if (motion && t > 0f && t < SECONDS) Canvas(modifier) { ROCKETS.forEach { rocket(it, if (dark) it.light else it.deep, t - it.at) } }
}

private fun DrawScope.rocket(r: Rocket, tint: Color, t: Float) {
    if (t <= 0f || t >= 1.9f) return
    val burst = Offset(size.width * r.x, size.height * r.y)
    if (t < 0.5f) {
        val y = burst.y + (size.height - burst.y) * (1 - t / 0.5f).pow(2)
        drawLine(tint.copy(alpha = 0.9f - t), Offset(burst.x, y), Offset(burst.x, y + 14.dp.toPx()), 3.dp.toPx(), StrokeCap.Round)
        return
    }
    val p = (t - 0.5f) / 1.4f
    val reach = size.minDimension * r.reach
    for (tail in 0..3) {
        val q = (p - tail * 0.045f).coerceAtLeast(0f)
        val far = reach * (1 - (1 - q).pow(3))
        val color = tint.copy(alpha = ((1 - p.pow(2.5f)) * (1 - tail * 0.24f)).coerceIn(0f, 1f))
        val radius = (6f - tail * 1.2f) / 2 * (1 - 0.4f * p)
        for (i in 0 until 24) {
            val a = (i * PI / 12).toFloat()
            val d = far * if (i % 2 == 0) 1f else 0.6f
            drawCircle(color, radius.dp.toPx(), burst + Offset(d * cos(a), d * sin(a) + reach * 0.3f * q * q))
        }
    }
}
