package io.github.kerxs.xxtplus

import android.view.WindowManager
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedContentTransitionScope
import androidx.compose.animation.ContentTransform
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.animateIntAsState
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.indication
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.outlined.Circle
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ProvideTextStyle
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.scale
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogWindowProvider
import kotlin.math.abs
import kotlinx.coroutines.delay

/** Buttons, the segmented control, chips: round at the ends whatever their height. */
val Pill = RoundedCornerShape(50)

val CardShape = RoundedCornerShape(Dimens.radiusLarge)

private class Fade(var state: Any?, var from: Color, var shown: Color)

/**
 * [color], faded to when it changes because [state] did (pressed, picked, done). When only the look
 * changes it is followed at once: a new look fades by itself (AppTheme).
 */
@Composable
fun stateColor(color: Color, state: Any?, spec: FiniteAnimationSpec<Float> = X.motion.fastSpec()): Color {
    val fade = remember { Fade(state, color, color) }
    val t = remember(state) {
        Animatable(if (fade.state == state) 1f else 0f).also { fade.state = state; fade.from = fade.shown }
    }
    LaunchedEffect(t) { t.animateTo(1f, spec) }
    return (if (X.motion.enabled) lerp(fade.from, color, t.value) else color).also { fade.shown = it }
}

// ---------------------------------------------------------------- cards

/** The heading of a card: above it, not in it. */
@Composable
fun GroupTitle(
    title: String, modifier: Modifier = Modifier, subtitle: String = "", icon: ImageVector? = null,
    trailing: (@Composable () -> Unit)? = null,
) {
    val c = X.colors
    Row(modifier.fillMaxWidth().padding(horizontal = 6.dp), horizontalArrangement = Arrangement.spacedBy(9.dp),
        verticalAlignment = Alignment.CenterVertically) {
        if (icon != null) Icon(icon, null, Modifier.align(Alignment.Top).padding(top = 1.dp).size(18.dp), tint = c.muted)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            if (title.isNotEmpty()) Text(title, Modifier.semantics { heading() }, color = c.muted, fontSize = 14.sp,
                fontWeight = FontWeight.SemiBold)
            if (subtitle.isNotEmpty()) Text(subtitle, color = c.faint, fontSize = 12.sp, lineHeight = 17.sp)
        }
        trailing?.invoke()
    }
}

/**
 * Same as the desktop card: surface, 18 radius, no border, its title above it; fades in and lifts
 * 14 px, staggered by [appearDelay]. [fill]: the card takes all of the height [modifier] gives.
 */
@Composable
fun XCard(
    modifier: Modifier = Modifier,
    title: String = "",
    subtitle: String = "",
    icon: ImageVector? = null,
    appearDelay: Int = 0,
    padding: Dp = Dimens.pad,
    gap: Dp = 10.dp,
    fill: Boolean = false,
    trailing: (@Composable () -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val m = X.motion
    val progress = remember { Animatable(if (m.enabled) 0f else 1f) }
    LaunchedEffect(Unit) {
        if (progress.value < 1f) {
            delay(appearDelay.toLong())
            progress.animateTo(1f, tween(m.slow, easing = OutCubic))
        }
    }
    Column(
        modifier.graphicsLayer { alpha = progress.value; translationY = (1f - progress.value) * 14.dp.toPx() },
        verticalArrangement = Arrangement.spacedBy(9.dp),
    ) {
        if (title.isNotEmpty() || subtitle.isNotEmpty()) GroupTitle(title, subtitle = subtitle, icon = icon, trailing = trailing)
        Column(
            (if (fill) Modifier.weight(1f) else Modifier).fillMaxWidth()
                .clip(CardShape).background(X.colors.surface).padding(padding),
            verticalArrangement = Arrangement.spacedBy(gap),
            content = content,
        )
    }
}

/** A card of rows, which reach its edges and have a [RowDivider] between them; what is no row stands in a [Cell]. */
@Composable
fun RowsCard(
    title: String = "", subtitle: String = "", icon: ImageVector? = null, appearDelay: Int = 0,
    trailing: (@Composable () -> Unit)? = null, content: @Composable ColumnScope.() -> Unit,
) = XCard(Modifier.fillMaxWidth(), title, subtitle, icon, appearDelay, padding = 0.dp, gap = 0.dp, trailing = trailing, content = content)

/** The line between two rows of a card; it does not touch the card's edges. */
@Composable
fun RowDivider(start: Dp = Dimens.pad) =
    Box(Modifier.fillMaxWidth().padding(start = start, end = Dimens.pad).height(1.dp).background(X.colors.border))

/** Text, fields and buttons in a card of rows. */
@Composable
fun Cell(gap: Dp = 8.dp, content: @Composable ColumnScope.() -> Unit) =
    Column(Modifier.fillMaxWidth().padding(horizontal = Dimens.pad, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(gap), content = content)

// ---------------------------------------------------------------- rows

@Composable
fun RowText(label: String, hint: String, modifier: Modifier = Modifier) {
    val c = X.colors
    Column(modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(label, color = c.text, fontSize = 15.sp)
        if (hint.isNotEmpty()) Text(hint, color = c.muted, fontSize = 12.sp, lineHeight = 17.sp)
    }
}

/** A setting to turn on or off: a tap anywhere in the row does it, and it is one switch to a screen reader. */
@Composable
fun SwitchRow(label: String, hint: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(
        Modifier.fillMaxWidth().toggleable(checked, role = Role.Switch, onValueChange = onChange)
            .heightIn(min = 56.dp).padding(horizontal = Dimens.pad, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        RowText(label, hint, Modifier.weight(1f))
        Switch(checked = checked, onCheckedChange = null, colors = switchColors())
    }
}

/** The option rows of a card or dialog. They light up when they are pressed, so they keep off its edges. */
@Composable
fun Options(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) =
    Column(modifier.fillMaxWidth().padding(6.dp).selectableGroup(), verticalArrangement = Arrangement.spacedBy(2.dp), content = content)

/**
 * One of several things to choose, in a row of its own: a picture, the name with its [tag], a hint and
 * a tick on the chosen one. Where several can be chosen ([multi]) a circle: ticked, or with its number
 * ([order]) where the order counts. Without [onClick] it is only there to read.
 */
@Composable
fun OptionRow(
    title: String,
    current: Boolean,
    onClick: (() -> Unit)?,
    hint: String = "",
    tag: String = "",
    multi: Boolean = false,
    order: Int = 0,
    oneLineHint: Boolean = false,
    picture: (@Composable () -> Unit)? = null,
    trailing: (@Composable () -> Unit)? = null,
) {
    val c = X.colors
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(Dimens.radius))
            .then(when {
                onClick == null -> Modifier.semantics(mergeDescendants = true) { }
                multi -> Modifier.toggleable(current, role = Role.Checkbox) { onClick() }
                    .semantics { if (order > 0) stateDescription = "已选中，第 $order 个查询" }
                else -> Modifier.selectable(current, role = Role.RadioButton, onClick = onClick)
            })
            .heightIn(min = if (hint.isEmpty()) 48.dp else 58.dp).padding(horizontal = 10.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        picture?.invoke()
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Text(title, Modifier.weight(1f, fill = false), color = c.text, fontSize = 15.sp,
                    fontWeight = if (current) FontWeight.SemiBold else FontWeight.Normal)
                if (tag.isNotEmpty()) Badge(tag, c.accent, c.accentSoft)
            }
            if (hint.isNotEmpty()) Text(hint, color = c.muted, fontSize = 12.sp, lineHeight = 17.sp,
                maxLines = if (oneLineHint) 1 else Int.MAX_VALUE, overflow = TextOverflow.Ellipsis)
        }
        trailing?.invoke()
        if (onClick != null) Tick(current, multi, order)
    }
}

/** One thing to agree to, among text: the circle of an option row and what it means; a tap on either ticks it. */
@Composable
fun CheckRow(text: String, checked: Boolean, onChange: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(Dimens.radius)).toggleable(checked, role = Role.Checkbox, onValueChange = onChange)
        .heightIn(min = 44.dp).padding(vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Tick(checked, multi = true)
        Text(text, Modifier.weight(1f), color = X.colors.text, fontSize = 13.sp, lineHeight = 18.sp)
    }
}

/** The end of an option row: a tick on the chosen one; [multi]: a circle, with the tick or a number in it. */
@Composable
private fun Tick(current: Boolean, multi: Boolean, order: Int = 0) {
    val c = X.colors
    val on by animateFloatAsState(if (current) 1f else 0f, X.motion.normalSpec(), label = "tick")
    Box(
        Modifier.size(22.dp).then(if (!multi) Modifier else Modifier.clip(CircleShape)
            .background(c.accent.copy(alpha = on)).border(1.5.dp, lerp(c.borderStrong, c.accent, on), CircleShape)),
        contentAlignment = Alignment.Center,
    ) {
        if (order > 0) Text("$order", color = c.accentText, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
        else Icon(Icons.Filled.Check, null, Modifier.size(if (multi) 14.dp else 20.dp).alpha(on),
            tint = if (multi) c.accentText else c.accent)
    }
}

/** A line of a menu: what it is, what is chosen there, and that it leads on. [alert]: something is missing there. */
@Composable
fun MenuLine(title: String, text: String, icon: ImageVector? = null, alert: Boolean = false, onClick: () -> Unit) {
    val c = X.colors
    Row(
        Modifier.fillMaxWidth().clickable(role = Role.Button, onClick = onClick).heightIn(min = 60.dp)
            .padding(start = Dimens.pad, end = 12.dp, top = 10.dp, bottom = 10.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        if (icon != null) Icon(icon, null, Modifier.size(22.dp), tint = c.muted)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(title, color = c.text, fontSize = 15.sp, fontWeight = FontWeight.Medium)
            Text(text, color = c.muted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        // same dot as the 设置 tab: this entry is why it shows
        if (alert) Box(Modifier.size(7.dp).clip(CircleShape).background(c.danger))
        Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, null, tint = c.faint)
    }
}

// ---------------------------------------------------------------- controls

enum class Kind { Primary, Secondary, Danger, Warning, Ghost }

/** Same as the desktop button: a pill, same kinds and colours, presses to 0.97, colours fade. */
@Composable
fun XButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    kind: Kind = Kind.Secondary,
    enabled: Boolean = true,
) {
    val c = X.colors
    val m = X.motion
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val base = when (kind) {
        Kind.Primary -> c.accent
        Kind.Danger -> c.dangerSoft
        Kind.Warning -> c.warningSoft
        Kind.Ghost -> c.fill.copy(alpha = 0f)
        Kind.Secondary -> c.fill
    }
    val press = when (kind) {
        Kind.Primary -> c.accentPressed
        Kind.Danger, Kind.Warning -> lerpDarker(base, c.dark)
        Kind.Ghost -> c.fill
        Kind.Secondary -> c.borderStrong
    }
    val fg = when (kind) {
        Kind.Primary -> c.accentText
        Kind.Danger -> c.danger
        Kind.Warning -> c.warning
        else -> c.text
    }
    val glass = kind != Kind.Ghost && UiPrefs.glass != "none"
    // glass swells under the finger, and its light goes out slowly
    val scale by animateFloatAsState(if (!pressed) 1f else if (glass) 1.03f else 0.97f, m.fastSpec(), label = "btnScale")
    val light by animateFloatAsState(if (glass && pressed) 1f else 0f, if (pressed) m.fastSpec() else m.slowSpec(), label = "btnLight")
    var finger by remember { mutableStateOf(Offset.Zero) }
    LaunchedEffect(source) { source.interactions.collect { if (it is PressInteraction.Press) finger = it.pressPosition } }
    val alpha by animateFloatAsState(if (enabled) 1f else 0.55f, m.fastSpec(), label = "btnAlpha")
    val ground = stateColor(if (glass && kind == Kind.Secondary) clearGround(c, pressed) else if (pressed && !glass) press else base, Triple(kind, pressed, glass))
    Box(
        modifier
            .scale(scale)
            .alpha(alpha)
            .defaultMinSize(minWidth = 64.dp, minHeight = 44.dp)
            .clip(Pill)
            .then(if (glass) Modifier else Modifier.background(ground))
            .clickable(interactionSource = source, indication = null, enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        if (glass) Box(Modifier.matchParentSize().underGlass(Pill).drawBehind { glassGround(ground, c.dark, finger, light) }.thick(Pill, c.dark))
        Text(text, Modifier.padding(horizontal = 16.dp, vertical = 10.dp), color = stateColor(fg, kind), fontSize = 14.sp,
            fontWeight = if (kind == Kind.Primary) FontWeight.SemiBold else FontWeight.Medium,
            maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

private fun lerpDarker(color: Color, dark: Boolean): Color {
    val f = if (dark) 1.25f else 0.93f
    return Color((color.red * f).coerceIn(0f, 1f), (color.green * f).coerceIn(0f, 1f), (color.blue * f).coerceIn(0f, 1f), color.alpha)
}

/** A button that is only an icon: 44 dp to tap. */
@Composable
fun IconTap(icon: ImageVector, label: String, onClick: () -> Unit, enabled: Boolean = true, tint: Color = X.colors.muted) {
    Box(Modifier.size(44.dp).clip(CircleShape).clickable(enabled = enabled, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center) {
        Icon(icon, label, Modifier.size(20.dp).alpha(if (enabled) 1f else 0.35f), tint = tint)
    }
}

/** A name to pick among many that need no row each (models): a small pill, tapped in 44 dp. */
@Composable
fun Chip(text: String, current: Boolean, onClick: () -> Unit) {
    val c = X.colors
    val source = remember { MutableInteractionSource() }
    Box(Modifier.selectable(current, source, null, role = Role.RadioButton, onClick = onClick).padding(vertical = 4.dp)) {
        Box(Modifier.clip(Pill).background(stateColor(if (current) c.accent else c.fill, current)).indication(source, LocalIndication.current)
            .heightIn(min = 36.dp).padding(horizontal = 14.dp, vertical = 8.dp), contentAlignment = Alignment.Center) {
            Text(text, color = stateColor(if (current) c.accentText else c.text, current), fontSize = 13.sp)
        }
    }
}

/** Same as the desktop status pill: idle / running (green, pulsing dot) / paused (accent). */
@Composable
fun StatusPill(kind: String, text: String) {
    val c = X.colors
    val m = X.motion
    val fg = when (kind) { "running" -> c.success; "paused" -> c.accent; "error" -> c.danger; else -> c.muted }
    val bg = when (kind) { "running" -> c.successSoft; "paused" -> c.accentSoft; "error" -> c.dangerSoft; else -> c.fill }
    val fgc = stateColor(fg, kind, m.normalSpec())
    val bgc = stateColor(bg, kind, m.normalSpec())
    val dotAlpha = if (kind == "running" && m.enabled) {
        rememberInfiniteTransition(label = "pulse").animateFloat(
            1f, 0.25f, infiniteRepeatable(tween(700), RepeatMode.Reverse), label = "dot",
        ).value
    } else 1f
    Row(
        Modifier.height(30.dp).clip(Pill).background(bgc).padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(8.dp).alpha(dotAlpha).background(fgc, CircleShape))
        Spacer(Modifier.width(7.dp))
        AnimatedContent(text, transitionSpec = { fadeIn(tween(m.fast)) togetherWith fadeOut(tween(m.fast)) }, label = "pillText") {
            Text(it, color = fgc, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
        }
    }
}

/**
 * Same as the desktop stat tile: label + value, accent flash on change (not the clock, whose value
 * changes every second), counters roll to the new number.
 */
@Composable
fun StatTile(label: String, value: String, modifier: Modifier = Modifier, count: Int? = null, appearDelay: Int = 0,
             flashes: Boolean = true, icon: ImageVector? = null) {
    val c = X.colors
    val m = X.motion
    val shown by animateIntAsState(count ?: 0, tween(if (m.enabled) 600 else 0, easing = OutCubic), label = "count")
    val flash = remember { Animatable(0f) }
    val key = count?.toString() ?: value
    var first by remember { mutableStateOf(true) }
    LaunchedEffect(key) {
        if (first) { first = false; return@LaunchedEffect }
        if (!m.enabled || !flashes || key.isEmpty()) return@LaunchedEffect
        flash.animateTo(0.9f, tween(120))
        flash.animateTo(0f, tween(520, easing = OutCubic))
    }
    val empty = count == null && value.isEmpty()
    XCard(modifier, appearDelay = appearDelay, padding = 6.dp) {
        Box {
            Box(Modifier.matchParentSize().alpha(flash.value).background(c.accentSoft, RoundedCornerShape(Dimens.radius)))
            Column(Modifier.fillMaxWidth().padding(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (icon != null) Icon(icon, null, Modifier.size(14.dp), tint = c.accent)
                    Text(label, color = c.muted, fontSize = 12.sp)
                }
                Text(if (count != null) shown.toString() else value.ifEmpty { "—" },
                    color = if (empty) c.faint else c.text, fontSize = 16.sp, fontWeight = FontWeight.SemiBold,
                    maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
    }
}

/** Same as the desktop segmented control: a pill with an accent highlight that slides to the picked segment. */
@Composable
fun Segmented(options: List<Pair<String, String>>, current: String, onPick: (String) -> Unit, modifier: Modifier = Modifier) {
    val c = X.colors
    val index = options.indexOfFirst { it.first == current }
    val at by animateFloatAsState(index.toFloat(), X.motion.normalSpec(), label = "segment")
    val glass = UiPrefs.glass != "none"
    BoxWithConstraints(modifier.fillMaxWidth().height(44.dp).clip(Pill).background(c.fill)) {
        val w = maxWidth / options.size
        // the highlight, with 液态玻璃 a drop of glass; the words lie on it
        if (index >= 0) Box(Modifier.offset { IntOffset((w * at).roundToPx(), 0) }.width(w).fillMaxHeight().padding(3.dp)
            .underGlass(Pill).drawBehind { if (glass) glassGround(c.accent, c.dark, Offset.Zero, 0f) else drawRect(c.accent) })
        Row(Modifier.matchParentSize().selectableGroup()) {
            options.forEachIndexed { i, (value, label) ->
                Box(
                    Modifier.weight(1f).fillMaxHeight().clip(Pill)
                        .selectable(i == index, remember { MutableInteractionSource() }, null, role = Role.RadioButton) { onPick(value) },
                    contentAlignment = Alignment.Center,
                ) {
                    // written in the highlight's colour while the highlight is under it
                    val under = if (index < 0) 0f else (1f - abs(at - i)).coerceIn(0f, 1f)
                    Text(label, color = lerp(c.muted, c.accentText, under), fontSize = 13.sp,
                        fontWeight = if (i == index) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1)
                }
            }
        }
    }
}

/** Progress bar: sunken track, accent fill that eases to the new value. */
@Composable
fun XProgress(fraction: Float, modifier: Modifier = Modifier, color: Color = X.colors.accent) {
    val m = X.motion
    val f by animateFloatAsState(fraction.coerceIn(0f, 1f), m.slowSpec(), label = "progress")
    Box(modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(3.dp)).background(X.colors.sunken)) {
        Box(Modifier.fillMaxHeight().fillMaxWidth(f).clip(RoundedCornerShape(3.dp)).background(color))
    }
}

/** Small rounded label (题型 / 来源 / 推荐). */
@Composable
fun Badge(text: String, fg: Color, bg: Color, modifier: Modifier = Modifier) {
    Box(modifier.clip(Pill).background(bg).padding(horizontal = 8.dp, vertical = 2.dp)) {
        Text(text, color = fg, fontSize = 11.sp, maxLines = 1)
    }
}

/** A few lines on their own ground, in a card or a dialog. */
@Composable
fun Panel(title: String, text: String) {
    val c = X.colors
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(Dimens.radius)).background(c.surfaceAlt)
        .padding(horizontal = 12.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(title, color = c.text, fontSize = 14.sp, fontWeight = FontWeight.Medium)
        Text(text, color = c.muted, fontSize = 12.sp, lineHeight = 17.sp)
    }
}

// ---------------------------------------------------------------- questions

private val TYPE_LABELS = mapOf("single" to "单选题", "multiple" to "多选题", "judgement" to "判断题", "completion" to "填空题")

/** Answers whose reveal animation already played (cleared with the questions on a new quiz). */
val RevealedAnswers: MutableSet<String> = java.util.Collections.synchronizedSet(mutableSetOf())

/** Same as the desktop question card: options light up when the answer is revealed; written answers type out. */
@Composable
fun QuestionCard(q: Question, pending: Boolean, revealDelay: Int) {
    val c = X.colors
    val m = X.motion
    // The reveal plays once per answer. Lazy list items are disposed when scrolled away; keeping
    // "already revealed" outside the item stops them replaying (late, staggered by position) on
    // every scroll back, which made scrolling the quiz stutter.
    val revealKey = "${q.index}/${q.answer}"
    var revealed by remember(revealKey) { mutableStateOf(!m.enabled || revealKey in RevealedAnswers) }
    LaunchedEffect(revealKey) {
        if (!revealed) {
            delay((revealDelay.coerceAtMost(600) + 260).toLong())
            revealed = true
        }
        RevealedAnswers += revealKey
    }
    val answer = q.answer
    val options: List<Pair<String, Boolean>> = when (q.type) {
        "judgement" -> listOf("正确" to (answer == "true"), "错误" to (answer == "false"))
        "single", "multiple" -> q.options.lines().map { it.trim() }.filter { it.isNotEmpty() }
            .map { it to (answer.isNotEmpty() && it.take(1).uppercase() in answer.uppercase()) }
        else -> emptyList()
    }
    val fromBank = q.source == "cover"
    val fromAI = fromBank && q.origin == "ai"
    Column(
        Modifier.fillMaxWidth().clip(CardShape).background(c.surface).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Text("${q.index}.", color = c.text, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
            Badge(TYPE_LABELS[q.type] ?: if (q.type.isEmpty()) "题目" else "简答题", c.accent, c.accentSoft)
            Spacer(Modifier.weight(1f))
            val (label, fg, bg) = when {
                pending -> Triple("查找中", c.muted, c.fill)
                fromAI -> Triple("AI匹配", c.accent, c.accentSoft)
                fromBank -> Triple("题库匹配", c.success, c.successSoft)
                else -> Triple("随机作答", c.warning, c.warningSoft)
            }
            val a by animateFloatAsState(if (revealed) 1f else 0f, m.normalSpec(), label = "src")
            Badge(label, fg, bg, Modifier.alpha(a))
        }
        Text(q.title, color = c.text, fontSize = 14.sp)
        if (options.isNotEmpty()) {
            options.forEach { (text, selected) ->
                val marked = revealed && selected
                val on by animateFloatAsState(if (marked) 1f else 0f, m.slowSpec(), label = "opt")
                val sc by animateFloatAsState(if (marked) 1f else 0.92f, tween(m.normal, easing = OutBack), label = "optS")
                Row(
                    Modifier.fillMaxWidth().heightIn(min = 38.dp).clip(RoundedCornerShape(10.dp))
                        .background(lerp(c.surfaceAlt, c.accentSoft, on)).padding(horizontal = 10.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Icon(if (marked) Icons.Filled.CheckCircle else Icons.Outlined.Circle, null, tint = lerp(c.faint, c.accent, on),
                        modifier = Modifier.size(16.dp).scale(sc))
                    Text(text, color = lerp(c.text, c.accent, on), fontSize = 13.sp)
                }
            }
        } else {
            // Typed out once; scrolled back into view it is already complete.
            var shown by remember(answer) { mutableIntStateOf(if (m.enabled && revealKey !in RevealedAnswers) 0 else answer.length) }
            LaunchedEffect(answer, revealed) {
                if (!revealed) return@LaunchedEffect
                val step = (1200 / maxOf(1, answer.length)).coerceIn(16, 45).toLong()
                while (shown < answer.length) { delay(step); shown++ }
            }
            val on by animateFloatAsState(if (answer.isNotEmpty() && shown > 0) 1f else 0f, m.slowSpec(), label = "ans")
            Box(Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp)).background(lerp(c.surfaceAlt, c.accentSoft, on))
                .padding(horizontal = 10.dp, vertical = 8.dp)) {
                Text(
                    if (answer.isEmpty()) (if (pending) "查找中…" else "（未填写）")
                    else answer.take(shown) + if (shown < answer.length) "▍" else "",
                    color = if (answer.isEmpty()) c.faint else c.accent, fontSize = 13.sp,
                )
            }
        }
    }
}

// ---------------------------------------------------------------- dialogs and pages

/** How much the page around a dialog is dimmed: a light one hardly, or it turns grey. */
fun dim(dark: Boolean) = if (dark) 0.5f else 0.12f

/** How many dialogs are open over the app's window. */
private var dialogs by mutableIntStateOf(0)

/**
 * The shade over a page with a dialog on it. Not the system's: under that one the time and the battery
 * are always white, which cannot be read on a light page.
 */
@Composable
fun Shade(on: Boolean = dialogs > 0) {
    val a by animateFloatAsState(if (on) dim(X.colors.dark) else 0f, X.motion.normalSpec(), label = "shade")
    if (a > 0f) Box(Modifier.fillMaxSize().background(Color.Black.copy(alpha = a)))
}

/** A dialog fades in and grows from 0.96, like the desktop's DialogFrame. */
@Composable
fun Modifier.popIn(): Modifier {
    val m = X.motion
    val t = remember { Animatable(if (m.enabled) 0f else 1f) }
    LaunchedEffect(Unit) { t.animateTo(1f, m.normalSpec()) }
    return graphicsLayer {
        alpha = t.value
        scaleX = 0.96f + 0.04f * t.value
        scaleY = scaleX
    }
}

/**
 * Every dialog: 22 radius, the title, what it says, and its buttons, [confirm] last. [options]: a list
 * of option rows, which go nearer to the edge than the text ([content]) above them. Both scroll together.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun XDialog(
    title: String,
    onDismiss: () -> Unit,
    confirm: @Composable () -> Unit,
    dismiss: (@Composable () -> Unit)? = null,
    options: (@Composable ColumnScope.() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) = Dialog(onDismissRequest = onDismiss) {
    val c = X.colors
    val shape = RoundedCornerShape(Dimens.radiusDialog)
    (LocalView.current.parent as? DialogWindowProvider)?.window?.let { w ->
        SideEffect { w.clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND) }
        BarsInTheLook(w, c.dark)
    }
    DisposableEffect(Unit) { dialogs++; onDispose { dialogs-- } }
    Column(
        Modifier.semantics { paneTitle = title }.popIn().widthIn(min = 280.dp, max = 560.dp).fillMaxWidth()
            .floating(shape).padding(top = 22.dp, bottom = 16.dp),
    ) {
        Text(title, Modifier.padding(horizontal = 22.dp).semantics { heading() }, color = c.text,
            style = MaterialTheme.typography.headlineSmall)
        Column(Modifier.weight(1f, fill = false).padding(top = 12.dp).verticalScroll(rememberScrollState())) {
            CompositionLocalProvider(LocalContentColor provides c.text) {
                ProvideTextStyle(MaterialTheme.typography.bodyMedium) {
                    Column(Modifier.fillMaxWidth().padding(horizontal = 22.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp), content = content)
                }
                if (options != null) Options(Modifier.padding(start = 6.dp, end = 6.dp, top = 6.dp), options)
            }
        }
        FlowRow(Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            dismiss?.invoke()
            confirm()
        }
    }
}

/** Desktop page switch: the new page slides in 36 px from the side it is on and fades in. */
fun <T> pageTransition(index: (T) -> Int, motion: Motion, distPx: Int): AnimatedContentTransitionScope<T>.() -> ContentTransform = {
    val forward = index(targetState) >= index(initialState)
    (slideInHorizontally(tween(motion.slow, easing = OutCubic)) { if (forward) distPx else -distPx } +
        fadeIn(tween(motion.normal, easing = OutCubic))) togetherWith
        (slideOutHorizontally(tween(motion.slow, easing = OutCubic)) { if (forward) -distPx else distPx } +
            fadeOut(tween(motion.fast)))
}

/** AnimatedContent with the desktop page switch. */
@Composable
fun <T> PageSwitch(target: T, index: (T) -> Int, modifier: Modifier = Modifier, content: @Composable (T) -> Unit) {
    val m = X.motion
    val dist = with(LocalDensity.current) { 36.dp.roundToPx() }
    AnimatedContent(target, modifier, transitionSpec = pageTransition(index, m, dist), label = "page") { content(it) }
}
