package io.github.kerxs.xxtplus

import android.content.Context
import android.view.View
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.CornerSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowLeft
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Outline
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.ViewCompositionStrategy
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.unit.TextUnit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Stop
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.layout.fillMaxHeight
import org.json.JSONObject
import kotlin.math.roundToInt

/** One question of a reading. [state]: read / unsure / filled / unconfirmed / failed. */
data class ReadItem(val no: Int, val title: String, val answer: String, val source: String, val state: String)

/** What a reading says, for the button at the edge and the panel (ScreenReadService). */
class ReadState {
    var phase by mutableStateOf("")
    var message by mutableStateOf("")
    var items by mutableStateOf(listOf<ReadItem>())
    var busy by mutableStateOf(false)
    /** 停止 was pressed and the step in hand is still running. */
    var stopping by mutableStateOf(false)
    /** The card is open; false while it goes back into the button. */
    var open by mutableStateOf(false)
    /** The page as the reading last saw it, for the frosted ground of the card; null when it is not known (any more). */
    var under by mutableStateOf<Under?>(null)

    val filled get() = items.count { it.state == "filled" || it.state == "unconfirmed" }
    val unsure get() = items.count { it.state == "unsure" }
    val failed get() = items.count { it.state == "failed" }
    val done get() = filled + unsure + failed + items.count { it.state == "read" && it.answer.isNotEmpty() }

    /** One update from the core: {"phase", "message", "items": [{no, title, answer, source, state}]}. */
    fun take(json: JSONObject) {
        phase = json.optString("phase")
        message = json.optString("message")
        val list = json.optJSONArray("items") ?: return
        items = List(list.length()) { i ->
            val o = list.getJSONObject(i)
            ReadItem(o.optInt("no"), o.optString("title"), o.optString("answer"), o.optString("source"), o.optString("state"))
        }
    }

    /** The same words as the desktop panel (screenread.slint ScreenText). */
    val status get() = if (busy && stopping) "正在停止" else when (phase) {
        "submitted" -> "已交卷"
        "error" -> "没读成"
        "not_submitted" -> "未交卷"
        "filled" -> if (busy) "正在填写" else "已填写"
        "searching" -> "正在联网查找"
        "answering" -> "正在答题"
        "turning" -> "正在翻页"
        "submitting" -> "即将交卷"
        else -> "正在读题"
    }
}

/** Shows Compose in a window of the accessibility service, which has no activity around it. */
class Overlay(ctx: Context, content: @Composable () -> Unit) : SavedStateRegistryOwner {
    private val registry = LifecycleRegistry(this)
    private val saved = SavedStateRegistryController.create(this)
    override val lifecycle: Lifecycle get() = registry
    override val savedStateRegistry get() = saved.savedStateRegistry

    val view: View = ComposeView(ctx).also {
        saved.performRestore(null)
        it.setViewTreeLifecycleOwner(this)
        it.setViewTreeSavedStateRegistryOwner(this)
        it.setViewCompositionStrategy(ViewCompositionStrategy.DisposeOnLifecycleDestroyed(registry))
        it.setContent { AppTheme(content) }
        registry.currentState = Lifecycle.State.RESUMED
    }

    fun close() { registry.currentState = Lifecycle.State.DESTROYED }
}

/** The ring of light of the icon, as far round as [part]; as long as nothing is known ([waiting]) an arc that goes round. */
@Composable
private fun Modifier.ring(part: Float, color: Color, track: Color, width: Dp, waiting: Boolean): Modifier {
    val m = X.motion
    val sweep by animateFloatAsState((if (waiting) 0.28f else part).coerceIn(0f, 1f), tween(m.slow, easing = Glide), label = "ring")
    // it goes on to the top before it stands still there and counts
    val turn = remember { Animatable(0f) }
    LaunchedEffect(waiting, m.enabled) {
        if (!m.enabled) { turn.snapTo(0f); return@LaunchedEffect }
        while (waiting) {
            turn.animateTo(360f, tween(((360f - turn.value) * 2.8f).toInt().coerceAtLeast(1), easing = LinearEasing))
            turn.snapTo(0f)
        }
        if (turn.value > 0f) { turn.animateTo(360f, tween(380, easing = Glide)); turn.snapTo(0f) }
    }
    return drawBehind {
        val w = width.toPx()
        val box = Size(size.width - w, size.height - w)
        val at = Offset(w / 2, w / 2)
        drawArc(track, 0f, 360f, false, at, box, style = Stroke(w))
        if (sweep > 0f) drawArc(color, turn.value - 90f, 360f * sweep, false, at, box, style = Stroke(w, cap = StrokeCap.Round))
    }
}

private val ReadState.part get() = if (items.isEmpty()) 0f else (done / items.size.toFloat()).coerceAtLeast(0.04f)

/** Nothing can be counted yet: the page is being read, or its first answer is on the way. */
private val ReadState.waiting get() = items.isEmpty() || phase == "reading" || phase == "searching" && done == 0

/** Words that say what is going on: new ones ([key]) come up from below while the old ones leave upwards. */
@Composable
private fun Changing(text: String, modifier: Modifier, color: Color, size: TextUnit, weight: FontWeight? = null, key: Any = text) {
    val m = X.motion
    AnimatedContent(text to key, modifier, transitionSpec = {
        (slideInVertically(tween(m.normal, easing = Glide)) { it * 2 / 3 } + fadeIn(tween(m.normal)) togetherWith
            slideOutVertically(tween(m.fast)) { -it * 2 / 3 } + fadeOut(tween(m.fast))).using(SizeTransform(clip = false) { _, _ -> tween(0) })
    }, contentKey = { it.second }, label = "words") { (t, _) -> Text(t, color = color, fontSize = size, fontWeight = weight, maxLines = 1, overflow = TextOverflow.Ellipsis) }
}

/** Around the button and the card, for their shadow; the same, so that one lies exactly on the other. */
val PANEL_ROOM = 14.dp

/** What is in the button: the icon, or while it reads its ring of light as the progress. */
@Composable
private fun ButtonFace(s: ReadState) {
    val c = X.colors
    Row(Modifier.height(46.dp).padding(start = 8.dp, end = 18.dp), verticalAlignment = Alignment.CenterVertically) {
        AnimatedContent(s.busy, transitionSpec = { (fadeIn(tween(240)) + scaleIn(tween(240, easing = Glide), 0.7f) togetherWith
            fadeOut(tween(140)) + scaleOut(tween(140), 0.7f)).using(SizeTransform(clip = false)) }, label = "face") { busy ->
            if (busy) Box(Modifier.size(30.dp).ring(s.part, c.accent, c.fill, 3.dp, s.waiting))
            // a little larger than its circle: the icon's own corners stay outside
            else Image(painterResource(R.drawable.brand_icon), null, Modifier.size(30.dp).clip(CircleShape).scale(1.12f))
        }
        Changing(if (!s.busy) "读这一页" else if (s.waiting) s.status else "${s.status} ${s.done}/${s.items.size}", Modifier.padding(start = 10.dp),
            c.text, 14.sp, FontWeight.SemiBold, s.status + s.busy)
    }
}

/** The button over the page. */
@Composable
fun ReadButton(s: ReadState) {
    // glass has to know what is under it, and nothing is pictured before a tap: the colour it would have over a page
    val glass = UiPrefs.glass != "none" && UiPrefs.glassPanes
    Box(Modifier.padding(PANEL_ROOM).then(if (glass) Modifier.shadow(8.dp, CircleShape).background(if (X.colors.dark) Color(0xF04A4A50) else X.colors.surface, CircleShape).thick(CircleShape, X.colors.dark)
        else Modifier.shadow(10.dp, CircleShape).background(X.colors.surface, CircleShape))
        .semantics { contentDescription = "Lumi 课光 屏幕读题" }) { ButtonFace(s) }
}

/** A part of what it is laid on, with round corners. */
private class Part(private val rect: Rect, private val radius: Float) : Shape {
    override fun createOutline(size: Size, layoutDirection: LayoutDirection, density: Density) =
        Outline.Rounded(RoundRect(rect, CornerRadius(radius)))
}

private fun mix(a: Float, b: Float, t: Float) = a + (b - a) * t

/**
 * The card grows out of the button and goes back into it: one ground whose edges move, over it first the
 * button's words, then the card's. The window is as high as any card gets and does not change (one that is resized
 * jumps and flickers); [onArea] is told where in it the card is, so that taps beside it go to the page. Without
 * [onArea] (before Android 13) the window has the card's size. [aside]: how far the button stands from the middle, in pixels; [fromTop]: the button lies on
 * the card's upper edge, otherwise on its lower one.
 */
@Composable
fun ReadPanel(s: ReadState, aside: Float, fromTop: Boolean, onArea: ((Rect) -> Unit)?, onRead: () -> Unit, onStop: () -> Unit, onShown: () -> Unit, onGone: () -> Unit) {
    val c = X.colors
    val m = X.motion
    val density = LocalDensity.current
    val t = remember { Animatable(0f) }
    LaunchedEffect(s.open) {
        if (s.open) {
            // on the screen, and looking like the button, before that one goes
            repeat(2) { withFrameNanos {} }
            onShown()
            t.animateTo(1f, tween(if (m.enabled) 460 else 0, easing = Glide))
        } else {
            t.animateTo(0f, tween(if (m.enabled) 300 else 0, easing = Glide))
            onGone()
        }
    }
    val scope = rememberCoroutineScope()
    val height = remember { CardHeight() }
    val big = with(density) { 24.dp.toPx() }
    val small = with(density) { 23.dp.toPx() }
    val corner = mix(small, big, t.value)
    Layout({
        // the ground: frosted glass over the page with a fine light on its edge; the button's own colour goes over into it
        val shape = RoundedCornerShape(CornerSize(corner))
        val under = remember(s.under, c.dark) { s.under?.seen(c.dark) }
        if (under == null || UiPrefs.glass == "none" || !UiPrefs.glassPanes) Box(Modifier.shadow(10.dp, shape).background(c.surface, shape))
        else Box(Modifier.pane(shape, under)) {
            if (t.value < 1f) Box(Modifier.fillMaxSize().clip(shape).background(c.surface.copy(alpha = 1f - t.value)))
        }
        Box { Card(s, onRead, onStop) { s.open = false } }
        Box { ButtonFace(s) }
    }, Modifier.fillMaxWidth().then(if (onArea != null) Modifier.fillMaxHeight() else Modifier).padding(PANEL_ROOM)
        // the page under the card is not tapped through it
        .clickable(remember { MutableInteractionSource() }, null, onClick = {})) { (ground, card, button), limits ->
        val whole = card.measure(Constraints.fixedWidth(limits.maxWidth))
        val face = button.measure(Constraints())
        val w = limits.maxWidth.toFloat()
        val v = t.value
        val full = maxOf(whole.height, face.height).toFloat()
        val now0 = height.on(full, scope, smooth = m.enabled && v == 1f)
        // the window is at once as high as it has to be; the edge follows
        val h = if (onArea != null) limits.maxHeight.toFloat() else maxOf(full, now0)
        val x0 = ((w - face.width) / 2 + aside).coerceIn(0f, maxOf(0f, w - face.width))
        val y0 = if (fromTop) 0f else h - face.height
        val now = Rect(mix(x0, 0f, v), mix(y0, if (fromTop) 0f else h - now0, v), mix(x0 + face.width, w, v), mix(y0 + face.height, if (fromTop) now0 else h, v))
        val pane = ground.measure(Constraints.fixed(now.width.roundToInt(), now.height.roundToInt()))
        layout(w.toInt(), h.toInt()) {
            val edge = PANEL_ROOM.toPx()
            onArea?.invoke(now.translate(edge, edge))
            pane.place(now.left.roundToInt(), now.top.roundToInt())
            whole.placeWithLayer(0, (if (fromTop) 0f else h - full).roundToInt()) {
                alpha = ((v - 0.3f) / 0.6f).coerceIn(0f, 1f)
                translationY = (1f - v) * 18.dp.toPx() * if (fromTop) -1 else 1
                shape = Part(now.translate(0f, -translationY - if (fromTop) 0f else h - full), corner)
                clip = v < 1f || now0 != full
            }
            if (v < 0.5f) face.placeWithLayer(x0.roundToInt(), y0.roundToInt()) { alpha = (1f - v * 3f).coerceIn(0f, 1f) }
        }
    }
}

/** The card's height on its way to what its content needs. */
private class CardHeight {
    private var target = -1f
    private val moving = Animatable(0f)
    private var ready = false

    fun on(full: Float, scope: CoroutineScope, smooth: Boolean): Float {
        val shown = if (ready) moving.value else if (target >= 0) target else full
        if (full != target) {
            val from = shown
            target = full
            if (smooth && from != full) {
                ready = true
                scope.launch { if (moving.value != from) moving.snapTo(from); moving.animateTo(full, tween(280, easing = Glide)) }
                return from
            }
            ready = false
            return full
        }
        return shown
    }
}

/** Words of less weight; on glass, whose ground is not always the same, nearer to the others. */
@Composable
private fun quiet() = X.colors.run { if (UiPrefs.glass == "none") muted else text.copy(alpha = 0.72f) }

/** One question at a time, its answer large. */
@Composable
private fun Card(s: ReadState, onRead: () -> Unit, onStop: () -> Unit, onFold: () -> Unit) {
    val c = X.colors
    val moves = X.motion
    // the question that is shown: the last one that was answered, until the user turns to another
    var chosen by remember { mutableStateOf<Int?>(null) }
    LaunchedEffect(s.busy) { chosen = null }
    val last = s.items.lastIndex
    val own = if (s.busy) s.items.indexOfLast { it.state != "read" || it.answer.isNotEmpty() }
        else s.items.indexOfFirst { it.state == "unsure" || it.state == "failed" }.takeIf { it >= 0 } ?: last
    val at = (chosen ?: own).coerceIn(0, maxOf(0, last))
    val item = s.items.getOrNull(at)
    fun to(i: Int) { if (i in 0..last) chosen = i }
    Column(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 14.dp, bottom = 20.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            if (item == null) {
                if (s.busy) Box(Modifier.padding(end = 12.dp).size(24.dp).ring(0f, c.accent, c.fill, 3.dp, true))
                Changing(s.status, Modifier.weight(1f), c.text, 17.sp, FontWeight.SemiBold)
            } else {
                Text("第 ${item.no} 题", color = quiet(), fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                val (word, tone) = item.word(s.busy)
                Changing(word, Modifier.weight(1f).padding(start = 10.dp), stateColor(tone, item.state), 13.sp)
            }
            Box(Modifier.offset(x = 12.dp)) { IconTap(Icons.Outlined.KeyboardArrowDown, "收起", onFold) }
        }
        if (item != null) AnimatedContent(at, Modifier.fillMaxWidth().pointerInput(last, at) {
            var by = 0f
            detectHorizontalDragGestures(onDragStart = { by = 0f }, onDragEnd = {
                if (by < -40.dp.toPx()) to(at + 1) else if (by > 40.dp.toPx()) to(at - 1)
            }) { _, d -> by += d }
        }, transitionSpec = {
            val way = if (targetState > initialState) 1 else -1
            val d = X_MOVE * way
            (slideInHorizontally(tween(moves.normal, easing = Glide)) { d } + fadeIn(tween(moves.normal)) togetherWith
                slideOutHorizontally(tween(moves.fast)) { -d } + fadeOut(tween(moves.fast))).using(SizeTransform(clip = false) { _, _ -> tween(0) })
        }, label = "question") { i -> s.items.getOrNull(i)?.let { Question(it, s.busy) } }
        // like a player: how far it is, then what can be pressed, in the middle
        if (item != null) {
            Box(Modifier.padding(top = 14.dp)) { Steps(s.items, at) }
            Row(Modifier.fillMaxWidth().padding(top = 9.dp), verticalAlignment = Alignment.CenterVertically) {
                if (s.busy) Box(Modifier.padding(end = 7.dp).size(14.dp).ring(s.part, c.accent, c.fill, 2.dp, s.waiting))
                Changing(s.status, Modifier.weight(1f), quiet(), 12.sp)
                Text(if (s.busy) "${s.done} / ${s.items.size}" else "填好 ${s.filled} / ${s.items.size}", color = quiet(), fontSize = 12.sp)
            }
        }
        // how it ended, or why it did not work
        val more = s.message.removePrefix(s.status).trimStart('：', '，', '。', '…')
        if ((!s.busy || item == null || s.phase == "submitting") && more.isNotEmpty()) Text(more, Modifier.padding(top = if (item == null) 0.dp else 8.dp),
            color = if (s.phase == "error") c.danger else c.muted, fontSize = 13.sp, lineHeight = 19.sp, maxLines = 5, overflow = TextOverflow.Ellipsis)
        Row(Modifier.fillMaxWidth().padding(top = 16.dp), Arrangement.spacedBy(26.dp, Alignment.CenterHorizontally), Alignment.CenterVertically) {
            if (item != null) Key(Icons.AutoMirrored.Filled.KeyboardArrowLeft, "上一题", 48.dp, at > 0, s.under) { to(at - 1) }
            if (s.busy) Key(Icons.Filled.Stop, if (s.stopping) "正在停止" else "停止", 60.dp, !s.stopping, s.under, main = true, onStop)
            else Key(Icons.Filled.Refresh, "重新读题", 60.dp, true, s.under, main = true, onRead)
            if (item != null) Key(Icons.AutoMirrored.Filled.KeyboardArrowRight, "下一题", 48.dp, at < last, s.under) { to(at + 1) }
        }
    }
}

/** How far a question moves when another one takes its place, in pixels (as much as a page of the app on a small screen). */
private const val X_MOVE = 72

/** Where words will be: a light passes over it. */
@Composable
private fun Coming() {
    val c = X.colors
    val pass = if (X.motion.enabled) rememberInfiniteTransition(label = "coming").animateFloat(-1f, 2f, infiniteRepeatable(tween(1300, easing = LinearEasing)), label = "pass").value else -1f
    val light = c.text.copy(alpha = 0.16f)
    Box(Modifier.padding(top = 14.dp, bottom = 9.dp).width(170.dp).height(12.dp).clip(Pill).background(c.fill).drawBehind {
        val x = pass * size.width
        drawRect(Brush.horizontalGradient(listOf(Color.Transparent, light, Color.Transparent), x - size.width * 0.5f, x + size.width * 0.5f))
    })
}

@Composable
private fun ReadItem.word(busy: Boolean): Pair<String, Color> {
    val c = X.colors
    val from = when (source) { "ai" -> " · AI"; "tiku" -> " · 题库"; "review" -> " · 多 AI"; else -> "" }
    return when (state) {
        "filled" -> "已填$from" to c.success
        "failed" -> "没填上，请自己填" to c.danger
        "unsure" -> (if (answer.isEmpty()) "没查到" else "只查到一部分") to c.warning
        "unconfirmed" -> "已点，请看一眼" to c.warning
        else -> (if (answer.isNotEmpty()) "查到了$from" else if (busy) "正在查答案" else "没有作答") to c.muted
    }
}

/** A mark for every question, in the colour of how it went; the one that is shown is higher. Too many: one bar. */
@Composable
private fun Steps(items: List<ReadItem>, at: Int) {
    val c = X.colors
    fun tone(state: String) = when (state) { "filled" -> c.success; "failed" -> c.danger; "unsure", "unconfirmed" -> c.warning; else -> c.text.copy(alpha = 0.16f) }
    val few = items.size <= 24
    Row(Modifier.fillMaxWidth().height(6.dp), horizontalArrangement = Arrangement.spacedBy(if (few) 4.dp else 0.dp), verticalAlignment = Alignment.CenterVertically) {
        items.forEachIndexed { i, it ->
            val high by animateDpAsState(if (i == at && few) 6.dp else 3.dp, X.motion.normalSpec(), label = "step")
            Box(Modifier.weight(1f).height(high).background(stateColor(tone(it.state), it.state, X.motion.normalSpec()), if (few) Pill else RectangleShape))
        }
    }
}

@Composable
private fun Question(it: ReadItem, busy: Boolean) {
    val c = X.colors
    // a long answer is scrolled: the card stays a card
    val room = (LocalConfiguration.current.screenHeightDp * 0.3f).dp
    Column(Modifier.fillMaxWidth().heightIn(max = room).verticalScroll(rememberScrollState())) {
        Text(it.title, color = quiet(), fontSize = 13.sp, lineHeight = 19.sp, minLines = 2, maxLines = 4, overflow = TextOverflow.Ellipsis)
        // null: on the way
        val answer = if (it.answer.isEmpty() && it.state == "read" && busy) null else it.answer.ifEmpty { "请自己作答" }
        val m = X.motion
        AnimatedContent(answer, transitionSpec = {
            (fadeIn(tween(m.slow)) + slideInVertically(tween(m.slow, easing = Glide)) { it / 2 } + scaleIn(tween(m.slow, easing = Glide), 0.92f, TransformOrigin(0f, 0.5f)) togetherWith
                fadeOut(tween(m.fast))).using(SizeTransform(clip = false) { _, _ -> tween(0) })
        }, label = "answer") { a ->
            if (a == null) Coming() else {
                val long = a.length > 22
                Text(a, Modifier.fillMaxWidth().padding(top = 4.dp), color = c.text, fontWeight = FontWeight.SemiBold,
                    fontSize = if (long) 16.sp else 22.sp, lineHeight = if (long) 24.sp else 31.sp)
            }
        }
    }
}

/** A round key: a drop of glass, or solid without 液态玻璃; [main]: in the accent, the one that is meant. */
@Composable
private fun Key(icon: ImageVector, label: String, size: Dp, on: Boolean, under: Under?, main: Boolean = false, onClick: () -> Unit) {
    val c = X.colors
    val m = X.motion
    val glass = UiPrefs.glass != "none"
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val scale by animateFloatAsState(if (!pressed) 1f else if (glass) 1.06f else 0.94f, m.fastSpec(), label = "keyScale")
    val light by animateFloatAsState(if (glass && pressed) 1f else 0f, if (pressed) m.fastSpec() else m.slowSpec(), label = "keyLight")
    val alpha by animateFloatAsState(if (on) 1f else 0.38f, m.normalSpec(), label = "keyOn")
    val ground = if (main) c.accent else if (glass) c.text.copy(alpha = if (pressed) 0.22f else 0.13f) else c.fill
    Box(Modifier.size(size).graphicsLayer { scaleX = scale; scaleY = scale; this.alpha = alpha }
        .clickable(source, null, enabled = on, role = Role.Button, onClick = onClick), contentAlignment = Alignment.Center) {
        // on the glass of the card the key is a piece of its own: it bends the page once more and is a little brighter
        val pane = glass && UiPrefs.glassPanes && under != null
        if (pane && under != null)
            Box(Modifier.matchParentSize().pane(CircleShape, remember(under, c.dark) { under.seen(c.dark) }, kind = Floats.Bar, lifted = false)
                .drawBehind { if (light > 0f) glassGround(Color.Transparent, c.dark, center, light) })
        else if (glass) Box(Modifier.matchParentSize().underGlass(CircleShape).drawBehind { glassGround(ground, c.dark, center, light) }
            .thick(CircleShape, c.dark && !main))
        else Box(Modifier.matchParentSize().background(ground, CircleShape))
        AnimatedContent(icon to label, transitionSpec = {
            fadeIn(tween(m.normal)) + scaleIn(tween(m.normal, easing = Glide), 0.6f) togetherWith fadeOut(tween(m.fast)) + scaleOut(tween(m.fast), 0.6f)
        }, contentKey = { it.first.name }, label = "key") { (i, l) ->
            Icon(i, l, Modifier.size(size * 0.5f), tint = if (main && !pane) c.accentText else c.text)
        }
    }
}
