package io.github.kerxs.xxtplus

import android.content.Context
import android.view.View
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.FactCheck
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.PriorityHigh
import androidx.compose.material.icons.outlined.KeyboardArrowDown
import androidx.compose.material.icons.outlined.KeyboardArrowUp
import androidx.compose.material.icons.outlined.Refresh
import androidx.compose.material.icons.outlined.Stop
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.platform.ViewCompositionStrategy
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner
import org.json.JSONObject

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
    /** 收起: only the ring and what it is doing. */
    var small by mutableStateOf(false)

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
        "answering" -> "正在作答"
        "turning" -> "正在翻页"
        else -> "正在读取"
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

/** The ring of light of the icon, as far round as [part]; nothing known yet: a short arc that breathes. */
@Composable
private fun Modifier.ring(part: Float, color: Color, track: Color, width: Dp, waiting: Boolean): Modifier {
    val m = X.motion
    val sweep by animateFloatAsState((if (waiting) 0.12f else part).coerceIn(0f, 1f), tween(m.slow, easing = Glide), label = "ring")
    val beat = if (waiting && m.enabled) {
        rememberInfiniteTransition(label = "ringBeat").animateFloat(1f, 0.35f, infiniteRepeatable(tween(700), RepeatMode.Reverse), label = "beat").value
    } else 1f
    return drawBehind {
        val w = width.toPx()
        val box = Size(size.width - w, size.height - w)
        val at = Offset(w / 2, w / 2)
        drawArc(track, 0f, 360f, false, at, box, style = Stroke(w))
        if (sweep > 0f) drawArc(color, -90f, 360f * sweep, false, at, box, alpha = beat, style = Stroke(w, cap = StrokeCap.Round))
    }
}

@Composable
private fun ReadState.tone(): Color {
    val c = X.colors
    return when (phase) {
        "error" -> c.danger
        "submitted" -> c.success
        "not_submitted" -> if (failed + unsure > 0) c.warning else c.success
        else -> c.accent
    }
}

@Composable
private fun Ring(s: ReadState, size: Dp) {
    val c = X.colors
    val total = s.items.size
    val part = if (s.phase == "error") 1f else if (total == 0) 0f else (s.done / total.toFloat()).coerceAtLeast(0.04f)
    Box(Modifier.size(size).ring(part, stateColor(s.tone(), s.phase), c.fill, size * 0.085f, s.busy && total == 0),
        contentAlignment = Alignment.Center) {
        when {
            s.phase == "error" -> Icon(Icons.Filled.PriorityHigh, null, Modifier.size(size * 0.4f), tint = c.danger)
            total == 0 -> Icon(Icons.AutoMirrored.Outlined.FactCheck, null, Modifier.size(size * 0.36f), tint = c.text)
            else -> Text(buildAnnotatedString {
                append("${s.done}")
                withStyle(SpanStyle(color = c.muted, fontSize = (size.value * 0.2f).sp, fontWeight = FontWeight.Normal)) { append("/$total") }
            }, color = c.text, fontSize = (size.value * 0.31f).sp, fontWeight = FontWeight.Bold, maxLines = 1)
        }
    }
}

/** The button at the edge of the screen; while it reads, the ring around it fills. */
@Composable
fun ReadButton(s: ReadState) {
    val c = X.colors
    val total = s.items.size
    Box(Modifier.padding(12.dp).size(52.dp).shadow(5.dp, CircleShape).background(c.surface, CircleShape).padding(3.dp)
        .ring(if (!s.busy) 1f else if (total == 0) 0f else (s.done / total.toFloat()).coerceAtLeast(0.04f),
            c.accent, c.fill, 3.dp, s.busy && total == 0)
        .semantics { contentDescription = "Lumi 课光 屏幕读题" }, contentAlignment = Alignment.Center) {
        val text = if (s.busy && total > 0) "${s.done}/$total" else "读题"
        AnimatedContent(text, transitionSpec = { fadeIn(tween(140)) togetherWith fadeOut(tween(140)) }, label = "readButton") {
            Text(it, color = c.text, fontSize = 13.sp, fontWeight = FontWeight.Bold, maxLines = 1)
        }
    }
}

/** The panel over the page: how far it is, then every question with its answer. */
@Composable
fun ReadPanel(s: ReadState, onRead: () -> Unit, onStop: () -> Unit, onClose: () -> Unit, onFold: (Boolean) -> Unit) {
    val c = X.colors
    val m = X.motion
    // comes up from below
    val t = remember { Animatable(if (m.enabled) 0f else 1f) }
    LaunchedEffect(Unit) { t.animateTo(1f, tween(m.slow, easing = Glide)) }
    val shape = RoundedCornerShape(Dimens.radiusDialog)
    Box(Modifier.fillMaxSize().padding(start = 10.dp, end = 10.dp, top = 12.dp, bottom = 10.dp).graphicsLayer {
        translationY = (1f - t.value) * 60.dp.toPx()
        alpha = t.value
    }) {
        Column(Modifier.fillMaxSize().shadow(10.dp, shape).background(c.bg, shape).clip(shape)
            // the page under the panel is not tapped through it
            .clickable(remember { MutableInteractionSource() }, null, onClick = {})) {
            if (s.small) Small(s, onRead, onStop) { onFold(false) } else Full(s, onRead, onStop, onClose) { onFold(true) }
        }
    }
}

@Composable
private fun Small(s: ReadState, onRead: () -> Unit, onStop: () -> Unit, onOpen: () -> Unit) {
    val c = X.colors
    Row(Modifier.fillMaxSize().padding(start = 14.dp, end = 6.dp), verticalAlignment = Alignment.CenterVertically) {
        Ring(s, 42.dp)
        Column(Modifier.weight(1f).padding(start = 12.dp)) {
            Text(s.status, color = c.text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
            Text(s.message.ifEmpty { "屏幕读题" }, color = c.muted, fontSize = 11.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (s.busy) IconTap(Icons.Outlined.Stop, "停止", onStop, enabled = !s.stopping)
        else IconTap(Icons.Outlined.Refresh, "重新读题", onRead)
        IconTap(Icons.Outlined.KeyboardArrowUp, "展开", onOpen)
    }
}

@Composable
private fun Full(s: ReadState, onRead: () -> Unit, onStop: () -> Unit, onClose: () -> Unit, onFold: () -> Unit) {
    val c = X.colors
    Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 4.dp, top = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Image(painterResource(R.drawable.brand_icon), null, Modifier.size(22.dp))
        Text("屏幕读题", Modifier.weight(1f).padding(start = 9.dp), color = c.text, fontSize = 15.sp, fontWeight = FontWeight.Bold)
        IconTap(Icons.Outlined.KeyboardArrowDown, "收起", onFold)
        IconTap(Icons.Filled.Close, "关闭", onClose)
    }
    Column(Modifier.padding(start = 14.dp, end = 14.dp, bottom = 12.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(Modifier.fillMaxWidth().clip(CardShape).background(c.surface).padding(14.dp), verticalAlignment = Alignment.CenterVertically) {
            Ring(s, 56.dp)
            Column(Modifier.weight(1f).padding(start = 14.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text(s.status, color = c.text, fontSize = 16.sp, fontWeight = FontWeight.Bold)
                if (s.message.isNotEmpty()) Text(s.message, color = if (s.phase == "error") c.danger else c.muted, fontSize = 12.sp, lineHeight = 17.sp)
                if (s.items.isNotEmpty()) Row(Modifier.padding(top = 3.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Badge("已填 ${s.filled}", c.success, c.successSoft)
                    if (s.unsure > 0) Badge("没查到 ${s.unsure}", c.warning, c.warningSoft)
                    if (s.failed > 0) Badge("没填上 ${s.failed}", c.danger, c.dangerSoft)
                }
            }
        }
        if (s.items.isEmpty()) Box(Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
            Text(if (s.phase == "error") "打开题目页面，再点一次“读题”" else "认出题目后会列在这里", color = c.faint, fontSize = 12.sp)
        } else {
            val list = rememberLazyListState()
            LaunchedEffect(s.items.size) { if (s.busy) list.animateScrollToItem(s.items.size - 1) }
            LazyColumn(Modifier.weight(1f).fillMaxWidth().clip(RoundedCornerShape(Dimens.radius)), list,
                verticalArrangement = Arrangement.spacedBy(8.dp)) {
                itemsIndexed(s.items, key = { i, _ -> i }) { _, it -> Answer(it, s.busy, Modifier.animateItem()) }
            }
        }
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Text(if (s.busy) "只读你打开的这个页面" else "再点一次，会重新读", Modifier.weight(1f), color = c.faint, fontSize = 12.sp, maxLines = 1)
            if (s.busy) XButton(if (s.stopping) "正在停止…" else "停止", onStop, enabled = !s.stopping)
            else XButton("重新读题", onRead, kind = Kind.Primary)
        }
    }
}

@Composable
private fun Answer(it: ReadItem, busy: Boolean, modifier: Modifier) {
    val c = X.colors
    val good = it.state == "filled"
    val tone = when (it.state) { "filled" -> c.success; "failed" -> c.danger; "unsure" -> c.warning; else -> c.muted }
    val ground = stateColor(when (it.state) { "failed" -> c.dangerSoft; "unsure" -> c.warningSoft; else -> c.surface }, it.state)
    Row(modifier.fillMaxWidth().clip(RoundedCornerShape(Dimens.radius)).background(ground).padding(12.dp)) {
        Box(Modifier.size(22.dp).background(if (good) c.successSoft else if (it.state == "read" || it.state == "unconfirmed") c.fill else tone.copy(alpha = 0.18f), CircleShape),
            contentAlignment = Alignment.Center) {
            when {
                good -> Icon(Icons.Filled.Check, "已填", Modifier.size(14.dp), tint = tone)
                it.state == "failed" -> Icon(Icons.Filled.Close, "没填上", Modifier.size(13.dp), tint = tone)
                else -> Text("${it.no}", color = if (it.state == "unsure") c.warning else c.text, fontSize = 11.sp, fontWeight = FontWeight.Bold)
            }
        }
        Column(Modifier.weight(1f).padding(start = 10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(if (good || it.state == "failed") "${it.no}. ${it.title}" else it.title, color = c.muted, fontSize = 12.sp, lineHeight = 17.sp)
            if (it.answer.isEmpty() && it.state == "read" && busy) {
                Box(Modifier.padding(vertical = 5.dp).width(140.dp).height(8.dp).clip(Pill).background(c.fill).alpha(0.8f))
            } else Row(verticalAlignment = Alignment.Bottom) {
                Text(it.answer.ifEmpty { "没查到答案，请自己作答" }, Modifier.weight(1f), color = if (it.answer.isEmpty()) c.warning else c.text,
                    fontSize = 14.sp, lineHeight = 20.sp, fontWeight = if (it.answer.isEmpty()) FontWeight.Normal else FontWeight.SemiBold)
                val from = when (it.source) { "ai" -> "AI"; "tiku" -> "题库"; "review" -> "多 AI"; else -> "" }
                if (from.isNotEmpty() && it.answer.isNotEmpty()) Text(from, Modifier.padding(start = 8.dp), color = c.faint, fontSize = 11.sp)
            }
            if (it.state == "failed") Text("没填上，请自己填这一题", color = c.danger, fontSize = 11.sp)
            if (it.state == "unconfirmed") Text("已点，请看一眼是不是选上了", color = c.muted, fontSize = 11.sp)
        }
    }
}
