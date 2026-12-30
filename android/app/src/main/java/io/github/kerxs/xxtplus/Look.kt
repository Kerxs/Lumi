package io.github.kerxs.xxtplus

import android.content.Context
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.BlurOn
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Notifications
import androidx.compose.material.icons.filled.Palette
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Visibility
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** “深色”, “纯黑” or “浅色”: the look on screen now. */
private fun lookName(c: XColors) = if (!c.dark) "浅色" else if (UiPrefs.black) "纯黑" else "深色"

private fun accentName() = UiPrefs.accent?.name ?: "黑白"

/** What the 设置 menu says about it: “深色 · 蓝 · 动画开”. */
fun lookSummary(): String {
    val look = when (UiPrefs.theme) { "system" -> "跟随系统"; "light" -> "浅色"; else -> if (UiPrefs.black) "纯黑" else "深色" }
    return "$look · ${accentName()} · " + if (UiPrefs.motion) "动画开" else "动画关"
}

/** 外观与动画: the desktop's page (settings.slint "look", look.slint). */
@Composable
fun AppearancePage() {
    val ctx = LocalContext.current
    val c = X.colors
    fun set(change: () -> Unit) { change(); UiPrefs.save(ctx) }

    Row(Modifier.fillMaxWidth().padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        LookPicture(2.3.dp, c)
        LookNow(c)
    }
    LookCards()
    RowsCard("动画", icon = Icons.Filled.PlayArrow) {
        SwitchRow("界面动画", "页面和卡片的过渡；关掉后立即切换", UiPrefs.motion) { set { UiPrefs.motion = it } }
        RowDivider()
        SwitchRow("启动动画", "打开应用时播放图标动画", UiPrefs.splash) { set { UiPrefs.splash = it } }
    }
    RowsCard("提醒", icon = Icons.Filled.Notifications) {
        SwitchRow("运行结束提醒", "任务结束时用系统通知告诉你", UiPrefs.alertOnFinish) { set { UiPrefs.alertOnFinish = it } }
    }
}

/** What there is to choose, on the page above and in the guide after updating. */
@Composable
fun LookCards() {
    val ctx = LocalContext.current
    val c = X.colors
    fun set(change: () -> Unit) { change(); UiPrefs.save(ctx) }

    RowsCard("明暗", icon = Icons.Filled.Visibility) {
        Options {
            LookRow("跟随系统", UiPrefs.theme == "system", dark = false, split = true) { set { UiPrefs.theme = "system" } }
            LookRow("浅色", UiPrefs.theme == "light", dark = false) { set { UiPrefs.theme = "light" } }
            LookRow("深色", UiPrefs.theme == "dark", dark = true) { set { UiPrefs.theme = "dark" } }
        }
    }
    RowsCard("深色背景", icon = Icons.Filled.VisibilityOff) {
        Options {
            LookRow("深灰", !UiPrefs.black, dark = true, black = false) { set { UiPrefs.black = false } }
            LookRow("纯黑", UiPrefs.black, dark = true, black = true, hint = "OLED 屏幕更省电") { set { UiPrefs.black = true } }
        }
    }
    XCard(Modifier.fillMaxWidth(), "主题颜色", "用在按钮、进度条和选中的地方", Icons.Filled.Palette, padding = 12.dp, gap = 0.dp) { AccentPicker() }
    RowsCard("液态玻璃", "按钮等可以点的地方变成玻璃，边缘有一圈细亮光", Icons.Filled.BlurOn) {
        Options {
            LookRow("关闭", UiPrefs.glass == "none", dark = c.dark) { set { UiPrefs.glass = "none" } }
            LookRow("标准", UiPrefs.glass == "standard", dark = c.dark, hint = "更柔和，玻璃上的字更清楚") { set { UiPrefs.glass = "standard" } }
            LookRow("极致", UiPrefs.glass == "ultra", dark = c.dark, hint = "更透") { set { UiPrefs.glass = "ultra" } }
        }
        if (UiPrefs.glass != "none") {
            RowDivider()
            SwitchRow("底板也用液态玻璃", "底栏和标题栏变成透明玻璃，弹窗和读题卡变成磨砂玻璃，透出下面的内容。关闭时底板是实色", UiPrefs.glassPanes) { set { UiPrefs.glassPanes = it } }
        }
        val limits = glassLimits()
        if (UiPrefs.glass != "none" && limits.isNotEmpty()) Cell { Text(limits, color = c.warning, fontSize = 12.sp, lineHeight = 17.sp) }
    }
}

/** What is chosen, beside the big picture. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun LookNow(c: XColors) = Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
    Text("外观", color = c.text, fontSize = 24.sp, fontWeight = FontWeight.Bold)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        LookChip(lookName(c) + if (UiPrefs.theme == "system") " · 跟随系统" else "")
        LookChip(accentName(), dot = c.accent)
    }
}

@Composable
private fun LookChip(text: String, dot: Color? = null) {
    val c = X.colors
    Row(Modifier.clip(Pill).background(c.surface).padding(horizontal = 12.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(7.dp)) {
        if (dot != null) Box(Modifier.size(12.dp).background(dot, CircleShape))
        Text(text, color = c.text, fontSize = 12.sp, maxLines = 1)
    }
}

@Composable
private fun LookRow(title: String, current: Boolean, dark: Boolean, black: Boolean = UiPrefs.black, split: Boolean = false,
                    hint: String = "", glass: Int = 0, onClick: () -> Unit) =
    OptionRow(title, current, onClick, hint,
        picture = { LookPicture(1.dp, UiPrefs.look(dark, black), if (split) UiPrefs.look(true, black) else null, glass) })

/** The app in small, 60 by 42 of [unit], in the look [one]; with [other] (跟随系统) the right half is in that. */
@Composable
private fun LookPicture(unit: Dp, one: XColors, other: XColors? = null, glass: Int = glassLevel(UiPrefs.glass)) {
    val shape = RoundedCornerShape(unit * 7)
    Canvas(Modifier.size(unit * 60, unit * 42).clip(shape).border(1.dp, X.colors.borderStrong, shape)) {
        window(one, glass)
        if (other != null) clipRect(left = size.width / 2) { window(other, glass) }
    }
}

private val PASSING = listOf(0xFF3B82F6, 0xFFA855F7, 0xFFEC4899, 0xFFF97316).map { Color(it) }

private fun DrawScope.window(c: XColors, glass: Int) {
    val u = size.width / 60f
    val line = if (c.dark) Color(0x30FFFFFF) else Color(0x22000000)
    fun box(color: Color, x: Float, y: Float, w: Float, h: Float, r: Float) =
        drawRoundRect(color, Offset(x * u, y * u), Size(w * u, h * u), CornerRadius(r * u))
    drawRect(c.bg)
    for (i in 0..1) {
        val x = 5f + i * 26
        box(c.surface, x, 5f, 24f, 11f, 2.5f)
        box(line, x + 3, 8f, 10f, 2f, 1f)
        box(line, x + 3, 11.5f, 18f, 1.6f, 0.8f)
        box(c.accent, x + 3, 11.5f, 18f * if (i == 0) 0.7f else 0.4f, 1.6f, 0.8f)
    }
    for (i in 0..2) box(if (i == 0) c.accent else line, 5f + i * 17, 20f, 16f, 6f, 3f)
    if (glass == 0) box(c.surface, 5f, 30f, 50f, 8f, 4f) else {
        // glass: colours under the bar, drawn long by its edge
        PASSING.forEachIndexed { i, colour -> box(colour.copy(alpha = if (glass > 1) 0.85f else 0.5f), 12f + i * 10, 28.4f, 6f, if (glass > 1) 5.6f else 4.6f, 2.4f) }
        box(c.surface.copy(alpha = 0.45f), 5f, 30f, 50f, 8f, 4f)
        drawRoundRect(line, Offset(5 * u, 30 * u), Size(50 * u, 8 * u), CornerRadius(4 * u), Stroke(0.7f * u))
    }
    for (i in 0..3) box(if (i == 0) c.accent else line, 11f + i * 11.6f, 32.4f, 3.2f, 3.2f, 1.6f)
}

// ---------------------------------------------------------------- 主题颜色

/** The colours to pick from, by name; the core's list (palette.rs), 黑白 ("") first. */
private suspend fun presets(ctx: Context): List<Pair<String, String>> = withContext(Dispatchers.IO) {
    runCatching {
        JSONObject(TaskBridge.palette(ctx, "")).getJSONArray("presets").objects().map { it.getString("name") to it.getString("color") }
    }.getOrDefault(emptyList())
}

/** The presets, and with “+” a rainbow and a field for any other colour. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AccentPicker() {
    val ctx = LocalContext.current
    val c = X.colors
    val m = X.motion
    val list by produceState(listOf("黑白" to "")) { presets(ctx).takeIf { it.isNotEmpty() }?.let { value = it } }
    val now = UiPrefs.accent?.color ?: ""
    val custom = list.size > 1 && list.none { it.second == now }
    var open by remember { mutableStateOf<Boolean?>(null) }     // null: open when the colour is one of the user's own
    // while a code is typed the field keeps what was typed (#38f), not what it became (#3388FF)
    var typed by remember { mutableStateOf<String?>(null) }
    var wrong by remember { mutableStateOf(false) }

    fun pick(text: String): Boolean = UiPrefs.pickAccent(ctx, text).also { if (it) UiPrefs.save(ctx) }

    FlowRow(Modifier.fillMaxWidth().selectableGroup(), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
        list.forEach { (name, color) ->
            // 黑白 shows both of its sides
            val fill = if (color.isEmpty()) Brush.horizontalGradient(0.5f to Color(0xFF111111), 0.5f to Color(0xFFF5F5F5))
                else Brush.linearGradient(listOf(Accent.color(color), Accent.color(color)))
            Swatch(name, now == color, fill, ring = if (color.isEmpty()) c.text else Accent.color(color),
                tick = if (color.isEmpty()) null else Color.White) {
                typed = null; wrong = false; open = false
                pick(color)
            }
        }
        Swatch("自定义", custom, Brush.linearGradient(if (custom) listOf(c.accent, c.accent) else listOf(c.fill, c.fill)), ring = c.accent,
            tick = if (custom) c.accentText else c.text, icon = if (custom) Icons.Filled.Check else Icons.Filled.Add) { open = !(open ?: custom) }
    }
    AnimatedVisibility(open ?: custom, enter = fadeIn(tween(m.normal)) + expandVertically(tween(m.normal)),
        exit = fadeOut(tween(m.fast)) + shrinkVertically(tween(m.normal))) {
        Column(Modifier.padding(start = 4.dp, end = 4.dp, top = 6.dp, bottom = 4.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Rainbow(UiPrefs.accent?.hue ?: 0f) { hue -> typed = null; wrong = false; pick("hue=$hue") }
            OutlinedTextField(
                value = typed ?: now,
                onValueChange = {
                    typed = it
                    wrong = it.isNotBlank() && !pick(it)   // an empty field is on its way to a colour, not 黑白
                },
                singleLine = true, modifier = Modifier.width(150.dp), placeholder = { Text("#3B82F6") },
                shape = RoundedCornerShape(Dimens.radius), colors = fieldColors(),
                keyboardOptions = KeyboardOptions(KeyboardCapitalization.Characters, autoCorrectEnabled = false, keyboardType = KeyboardType.Ascii),
            )
            if (wrong) Text("颜色写成 #RRGGBB，例如 #3B82F6", color = c.warning, fontSize = 12.sp)
        }
    }
}

/** A round colour; the chosen one has a ring and a tick. */
@Composable
private fun Swatch(name: String, current: Boolean, fill: Brush, ring: Color, tick: Color?, icon: ImageVector? = null, onClick: () -> Unit) {
    val m = X.motion
    val on by animateFloatAsState(if (current) 1f else 0f, tween(m.normal, easing = OutBack), label = "swatch")
    val edge = if (X.colors.dark) Color(0x26FFFFFF) else Color(0x18000000)
    Box(Modifier.size(48.dp).clip(CircleShape).selectable(current, role = Role.RadioButton, onClick = onClick)
        .semantics { contentDescription = name }, contentAlignment = Alignment.Center) {
        Canvas(Modifier.size(42.dp)) {
            val w = 2.dp.toPx()
            drawCircle(ring.copy(alpha = on.coerceIn(0f, 1f)), 16.dp.toPx() + (4.dp.toPx() * on) , style = Stroke(w))
            drawCircle(fill, 15.dp.toPx())
            drawCircle(edge, 15.dp.toPx() - 0.5.dp.toPx(), style = Stroke(1.dp.toPx()))
        }
        if (tick != null) Icon(icon ?: Icons.Filled.Check, null,
            Modifier.size(16.dp).alpha(if (icon != null) 1f else on.coerceIn(0f, 1f)), tint = tick)
    }
}

private val RAINBOW = listOf(0xFFF04242, 0xFFF0F042, 0xFF42F042, 0xFF42F0F0, 0xFF4242F0, 0xFFF042F0, 0xFFF04242).map { Color(it) }

/** A bow of every colour; the one under the finger is used while it moves. */
@Composable
private fun Rainbow(hue: Float, pick: (Float) -> Unit) {
    val c = X.colors
    // a fixed height: a Canvas with only a least one is 0 high, to draw in and to touch
    Canvas(Modifier.fillMaxWidth().height(44.dp)
        .semantics {
            contentDescription = "自定义颜色"
            progressBarRangeInfo = ProgressBarRangeInfo(hue, 0f..360f)
            setProgress { pick(it.coerceIn(0f, 360f)); true }
        }
        .pointerInput(Unit) {
            val r = 11.dp.toPx()
            fun at(x: Float) = pick(((x - r) / (size.width - 2 * r)).coerceIn(0f, 1f) * 360f)
            // a finger that goes up or down scrolls the page and changes nothing
            awaitEachGesture {
                val down = awaitFirstDown()
                val drag = awaitHorizontalTouchSlopOrCancellation(down.id) { change, _ -> change.consume(); at(change.position.x) }
                if (drag != null) horizontalDrag(drag.id) { it.consume(); at(it.position.x) }
                else if (currentEvent.changes.none { it.isConsumed }) at(down.position.x)
            }
        }) {
        val h = 22.dp.toPx()
        val y = (size.height - h) / 2
        drawRoundRect(Brush.horizontalGradient(RAINBOW, h / 2, size.width - h / 2), Offset(0f, y), Size(size.width, h), CornerRadius(h / 2))
        val x = h / 2 + (size.width - h) * (hue / 360f).coerceIn(0f, 1f)
        val at = Offset(x, size.height / 2)
        drawCircle(Color(0x40000000), h / 2 + 1.dp.toPx(), at)
        drawCircle(Color.White, h / 2, at)
        drawCircle(c.accent, h / 2 - 3.dp.toPx(), at)
    }
}
