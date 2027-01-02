package io.github.kerxs.xxtplus

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch
import kotlin.math.abs
import kotlin.math.min
import kotlin.math.roundToInt

class GlassTab(val label: String, val icon: ImageVector, val alert: Boolean = false)

private val TABS = 64.dp
/** Between the edge of the bar and the drop that lies in it. */
private val GAP = 4.dp
/** How far the drop comes out of its place while a finger is on it. */
private val SWELL = 9.dp

/**
 * How flat the drop is pressed by its speed (1 at 1100 dp a second): a weight on a spring, a little too soft, so that
 * it swings back past its shape once. The same numbers in app.slint.
 */
internal class Jelly {
    var flat by mutableFloatStateOf(0f)
        private set
    private var speed = 0f
    private var swing = 0f
    private var last = Float.NaN
    private var then = 0L
    val moves get() = abs(flat) > 0.004f || abs(swing) > 0.05f

    /** The drop is at [x] dp at the time [now]. */
    fun step(x: Float, now: Long) {
        // a frame that came late must not throw it
        val dt = if (last.isNaN()) 0f else ((now - then) / 1e9f).coerceIn(0f, 0.032f)
        then = now
        if (dt > 0f) {
            speed = speed * 0.6f + abs(x - last) / dt * 0.4f
            swing += ((min(1f, speed / 1100f) - flat) * 320f - swing * 17f) * dt
            flat += swing * dt
        }
        last = x
    }

    fun rest() {
        flat = 0f
        speed = 0f
        swing = 0f
        last = Float.NaN
    }
}

/**
 * The tabs with 液态玻璃. A mark as high as the bar lies around the picture and the name of the open tab, flat and calm
 * at rest. Under a finger it becomes a drop of clear glass that swells out of the bar and stays as large while it is
 * pulled; the faster it goes, the longer and flatter it gets, and it springs back like jelly. On its way to the tab that
 * was chosen it stays in the bar and bends what it passes, its edges in colours.
 * [ground]: what the bar is made of; [page]: what is under the bar, when that can be seen.
 */
@Composable
fun GlassTabs(tabs: List<GlassTab>, current: Int, onPick: (Int) -> Unit, ground: Modifier, page: Page?, modifier: Modifier = Modifier) {
    val c = X.colors
    val moves = X.motion.enabled
    val scope = rememberCoroutineScope()
    val at = remember { Animatable(current.toFloat()) }
    var held by remember { mutableStateOf(false) }
    var pulling by remember { mutableStateOf(false) }
    val pick by rememberUpdatedState(onPick)
    suspend fun goTo(i: Int) { if (moves) at.animateTo(i.toFloat(), spring(0.8f, 380f)) else at.snapTo(i.toFloat()) }
    LaunchedEffect(current) { goTo(current) }
    val swell = animateFloatAsState(if (held && moves) 1f else 0f, spring(0.7f, 500f), label = "swell")
    // 0: the flat mark, 1: the drop of glass
    val drop = animateFloatAsState(if (moves && (held || at.isRunning)) 1f else 0f, X.motion.fastSpec(), label = "drop")
    val jelly = remember { Jelly() }
    val one = remember { mutableFloatStateOf(0f) }
    LaunchedEffect(moves, held, at.isRunning) {
        // until it has come to rest
        while (moves && (held || at.isRunning || jelly.moves)) withFrameNanos { jelly.step(at.value * one.floatValue, it) }
        jelly.rest()
    }
    val bar = rememberCopy()

    BoxWithConstraints(modifier.fillMaxWidth().height(TABS)) {
        val across = maxWidth - GAP * 2
        SideEffect { one.floatValue = across.value / tabs.size }
        val place = Modifier.layout { it, _ ->
            val one = across.toPx() / tabs.size
            val out = SWELL.toPx() * swell.value
            val w = ((one + 2 * out) * (1f + 0.16f * jelly.flat)).roundToInt()
            val h = ((TABS.toPx() - 2 * GAP.toPx() + 2 * out) * (1f - 0.16f * jelly.flat)).roundToInt()
            val put = it.measure(Constraints.fixed(w, h))
            layout(0, 0) { put.place((GAP.toPx() + one * (at.value + 0.5f) - w / 2f).roundToInt(), ((TABS.toPx() - h) / 2f).roundToInt()) }
        }
        Box(
            Modifier.fillMaxSize().shownAs(bar).pointerInput(tabs.size) {
                // seen before the tabs see it: a pull that begins on the drop is not a tap on what it ends over
                awaitEachGesture {
                    val gap = GAP.toPx()
                    val one = (size.width - 2 * gap) / tabs.size
                    val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
                    val from = at.value
                    if (((down.position.x - gap) / one).toInt() != from.roundToInt()) return@awaitEachGesture
                    held = true
                    try {
                        while (true) {
                            val change = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id } ?: break
                            val by = change.position.x - down.position.x
                            if (abs(by) > viewConfiguration.touchSlop) pulling = true
                            if (pulling) {
                                change.consume()
                                val to = (from + by / one).coerceIn(0f, tabs.size - 1f)
                                scope.launch { at.snapTo(to) }
                            }
                            if (!change.pressed) break
                        }
                    } finally {
                        held = false
                        if (pulling) {
                            pulling = false
                            val to = at.value.roundToInt()
                            scope.launch { goTo(to) }
                            pick(to)
                        }
                    }
                }
            },
        ) {
            Box(Modifier.matchParentSize().then(ground))
            Box(place.graphicsLayer { alpha = 1f - drop.value }.background(openTab(c), Pill))
            Row(Modifier.fillMaxSize().padding(horizontal = GAP).selectableGroup()) {
                tabs.forEachIndexed { i, tab ->
                    val near = (1f - abs(at.value - i)).coerceIn(0f, 1f)
                    Column(
                        Modifier.weight(1f).fillMaxHeight().selectable(i == current, remember { MutableInteractionSource() }, null, role = Role.Tab) { onPick(i) },
                        verticalArrangement = Arrangement.spacedBy(2.dp, Alignment.CenterVertically), horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        BadgedBox(badge = { if (tab.alert) Badge(containerColor = c.danger) }) {
                            Icon(tab.icon, null, Modifier.size(24.dp), tint = lerp(c.muted, c.accent, near))
                        }
                        Text(tab.label, color = lerp(c.muted, c.text, near), fontSize = 12.sp, lineHeight = 15.sp, maxLines = 1,
                            fontWeight = if (i == current) FontWeight.SemiBold else FontWeight.Normal)
                    }
                }
            }
        }
        Box(place.graphicsLayer { alpha = drop.value }.loupe(Pill, listOfNotNull(page, bar), clearGround(c), { drop.value * (1f - swell.value) }) { swell.value })
    }
}
