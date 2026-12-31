package io.github.kerxs.xxtplus

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.AutoMode
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.DocumentScanner
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material.icons.filled.Notifications
import androidx.compose.material.icons.filled.Palette
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Quiz
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.Security
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.SystemUpdate
import androidx.compose.material.icons.filled.TaskAlt
import androidx.compose.material.icons.filled.Tune
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextFieldColors
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.DialogWindowProvider
import kotlin.math.roundToInt
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/**
 * config.ini values, edited with the shared field list (xxt-core resource/schema.json, the same as
 * the desktop settings page) plus the basic account / run fields; read and written by the core.
 */
object SettingsModel {
    var loaded by mutableStateOf(false)
    var schema: JSONObject = JSONObject()
        private set
    val values = mutableStateMapOf<String, String>()
    /** 更多 AI 选项 unfolded (fields marked "more" in the schema); folded each time the app starts. */
    var moreOpen by mutableStateOf(false)

    suspend fun load(ctx: Context) = withContext(Dispatchers.IO) {
        val s = JSONObject(TaskBridge.settingsSchema(ctx))
        val v = JSONObject(TaskBridge.loadSettings(ctx))
        withContext(Dispatchers.Main) {
            schema = s
            values.clear()
            v.keys().forEach { values[it] = v.optString(it) }
            loaded = true
        }
    }

    internal fun json() = JSONObject(values.toMap()).toString()

    /** A tap in the model list ("pick", "toggle") or a new API Key ("key"): the core says what changes. */
    internal fun models(ctx: Context, action: String, arg: String) {
        val set = TaskBridge.modelList(ctx, json(), action, arg).optJSONObject("set") ?: return
        set.keys().forEach { values[it] = set.optString(it) }
    }

    suspend fun save(ctx: Context) = withContext(Dispatchers.IO) {
        TaskBridge.saveSettings(ctx, json())
        ScreenReadService.refresh(ctx)
    }

    /** Why 开始运行 cannot start ("" = ready). Same rule and wording as the desktop. */
    suspend fun problem(ctx: Context): String = withContext(Dispatchers.IO) { TaskBridge.setupProblem(ctx, json()) }

    /** Settings entries that need attention (red dots on the entry and on the 设置 tab). */
    var alerts by mutableStateOf(emptySet<String>())
        private set

    suspend fun refreshAlerts(ctx: Context) {
        alerts = withContext(Dispatchers.IO) { TaskBridge.sectionAlerts(ctx, json()) }
    }

    /** The guide's 答题来源 step (stricter: 题库 needs its token / address). */
    suspend fun guideProblem(ctx: Context): String = withContext(Dispatchers.IO) { TaskBridge.guideProblem(ctx, json()) }

    fun basic(): List<JSONObject> = schema.optJSONArray("basic").objects()
    fun group(id: String): JSONObject? = schema.optJSONArray("groups").objects().firstOrNull { it.optString("id") == id }
    fun groups(): List<JSONObject> = schema.optJSONArray("groups").objects()
}

fun JSONArray?.objects(): List<JSONObject> = if (this == null) emptyList() else (0 until length()).map { getJSONObject(it) }

private fun split(value: String?) = (value ?: "").split(",").map { it.trim() }.filter { it.isNotEmpty() }

/** Same rules as the desktop settings ("show" in the schema). */
private fun visible(field: JSONObject, values: Map<String, String>): Boolean {
    val show = field.opt("show") ?: return true
    val conds = when (show) {
        is JSONArray -> show.objects()
        is JSONObject -> listOf(show)
        else -> return true
    }
    return conds.all { c ->
        val v = values[c.optString("key")] ?: ""
        when {
            c.has("has") -> {
                val wanted = when (val h = c.get("has")) {
                    is JSONArray -> (0 until h.length()).map { h.getString(it) }
                    else -> listOf(h.toString())
                }
                split(v).any { it in wanted }
            }
            c.has("eq") -> v == c.optString("eq")
            c.has("ne") -> v != c.optString("ne")
            c.has("on") -> (v.lowercase() in listOf("true", "1", "yes", "on")) == c.optBoolean("on")
            // 接口地址 only for an address that is not one of the services to pick (cloudmodels::is_listed)
            c.has("unlisted") -> {
                val e = v.trim().trimEnd('/')
                SettingsModel.schema.optJSONArray("aiProviders").objects().none { it.optString("endpoint") == e } &&
                    customProviders(values[CUSTOM_PROVIDERS] ?: "").none { it.second.trim().trimEnd('/') == e }
            }
            else -> true
        }
    }
}

// ---------------------------------------------------------------- desktop-coloured controls

@Composable
fun fieldColors(): TextFieldColors {
    val c = X.colors
    return OutlinedTextFieldDefaults.colors(
        focusedBorderColor = c.accent, unfocusedBorderColor = c.border, focusedLabelColor = c.accent,
        unfocusedLabelColor = c.muted, focusedContainerColor = c.surface, unfocusedContainerColor = c.surface,
        cursorColor = c.accent, focusedTextColor = c.text, unfocusedTextColor = c.text,
        focusedSupportingTextColor = c.muted, unfocusedSupportingTextColor = c.muted,
        unfocusedPlaceholderColor = c.faint, focusedPlaceholderColor = c.faint,
        focusedSuffixColor = c.muted, unfocusedSuffixColor = c.muted, errorBorderColor = c.danger,
        errorSupportingTextColor = c.danger, errorLabelColor = c.danger,
    )
}

@Composable
fun switchColors() = X.colors.let { c ->
    SwitchDefaults.colors(checkedTrackColor = c.accent, checkedThumbColor = c.accentText,
        uncheckedTrackColor = c.fill, uncheckedThumbColor = c.muted, uncheckedBorderColor = c.borderStrong)
}

// ---------------------------------------------------------------- cards

/** The icons of the settings: their entry in the menu, and the card that carries their name elsewhere. */
fun sectionIcon(id: String): ImageVector = when (id) {
    "account" -> Icons.Filled.Person
    "auto" -> Icons.Filled.AutoMode
    "tiku" -> Icons.Filled.Quiz
    "answer" -> Icons.Filled.TaskAlt
    "screen" -> Icons.Filled.DocumentScanner
    "notify" -> Icons.Filled.Notifications
    "ui" -> Icons.Filled.Palette
    "data" -> Icons.Filled.Security
    "update" -> Icons.Filled.SystemUpdate
    "about" -> Icons.Filled.Info
    else -> Icons.Filled.Tune
}

private class FieldGroup(val heading: JSONObject?, val fields: MutableList<JSONObject> = mutableListOf())

/**
 * One group of the form. Every heading in it starts a card and is that card's title, like on the
 * desktop (fields.rs); what stands before the first one gets the group's own title, or none when the
 * page's header already says it ([titled] false).
 */
@Composable
fun SettingsGroupCards(group: JSONObject, titled: Boolean = true, appearDelay: Int = 0) {
    val m = X.motion
    val values = SettingsModel.values
    val groups = remember(group) {
        val list = mutableListOf(FieldGroup(null))
        group.optJSONArray("fields").objects().forEach {
            if (it.optString("type") == "heading") list += FieldGroup(it) else list.last().fields += it
        }
        list.filter { it.fields.isNotEmpty() }
    }
    Column {
        groups.forEachIndexed { i, g ->
            // Rows under a heading that is not shown (the rarely needed AI ones after 硅基流动) belong to the card above it.
            val more = groups.drop(i + 1).takeWhile { !visible(it.heading!!, values) }.flatMap { it.fields }
            AnimatedVisibility(g.heading == null || visible(g.heading, values),
                enter = fadeIn(tween(m.normal)) + expandVertically(tween(m.normal)),
                exit = fadeOut(tween(m.fast)) + shrinkVertically(tween(m.normal))) {
                Column(Modifier.padding(top = if (i == 0) 0.dp else Dimens.gapCards)) {
                    val rows: @Composable ColumnScope.() -> Unit = { FieldRows(g.fields + more) }
                    if (g.heading != null) RowsCard(g.heading.optString("label"), appearDelay = appearDelay, content = rows)
                    else if (titled) RowsCard(group.optString("title"), group.optString("subtitle"),
                        sectionIcon(group.optString("id")), appearDelay, content = rows)
                    else RowsCard(appearDelay = appearDelay, content = rows)
                }
            }
        }
    }
}

/** 账号 and 运行参数: these fields, as rows of a card. [first]: they begin it. */
@Composable
fun BasicFields(ids: List<String>, first: Boolean = true) =
    FieldRows(SettingsModel.basic().filter { it.optString("id") in ids }, first)

/** The fields with these ids (any group, "more" ones included) that their `show` rule lets through now. */
fun shownFields(ids: List<String>): List<JSONObject> {
    val all = SettingsModel.groups().flatMap { it.optJSONArray("fields").objects() }
    return ids.mapNotNull { id -> all.firstOrNull { it.optString("id") == id } }.filter { visible(it, SettingsModel.values) }
}

/** Given fields from any group, "more" ones included (the update guide's settings). */
@Composable
fun FieldsById(ids: List<String>) = shownFields(ids).forEachIndexed { i, f ->
    if (i > 0) RowDivider()
    FieldView(f)
}

private val DRAWN = setOf("switch", "percent", "number", "choice", "text", "secret", "providers", "aiprovider", "model",
    "backupproviders", "more", "aitest")   // the others are display-only types the phone does not use

/** Fields as rows of a card, a line above each that shows but the first. Dependent ones appear / disappear (fade + height). */
@Composable
private fun FieldRows(fields: List<JSONObject>, first: Boolean = true) {
    val m = X.motion
    val drawn = fields.filter { it.optString("type") in DRAWN }
    val shown = drawn.filter { visible(it, SettingsModel.values) && (!it.optBoolean("more") || SettingsModel.moreOpen) }
    drawn.forEach { f ->
        key(f.optString("id") + f.optString("type")) {
            AnimatedVisibility(f in shown,
                enter = fadeIn(tween(m.normal)) + expandVertically(tween(m.normal)),
                exit = fadeOut(tween(m.fast)) + shrinkVertically(tween(m.normal))) {
                Column {
                    if (!first || f !== shown.firstOrNull()) RowDivider()
                    FieldView(f)
                }
            }
        }
    }
}

@Composable
private fun Hint(text: String, modifier: Modifier = Modifier) {
    if (text.isNotEmpty()) Text(text, modifier, color = X.colors.muted, fontSize = 12.sp, lineHeight = 17.sp)
}

/** One field as a row of a card. */
@Composable
fun FieldView(f: JSONObject) {
    val c = X.colors
    val id = f.optString("id")
    val values = SettingsModel.values
    val value = values[id] ?: f.optString("default")
    val label = f.optString("label")
    val hint = f.optString("hint")
    when (f.optString("type")) {
        "switch" -> {
            // "confirm": read this before it turns on (屏幕读题)
            val confirm = f.optString("confirm")
            var asking by remember { mutableStateOf(false) }
            SwitchRow(label, hint, value.lowercase() == "true") {
                if (it && confirm.isNotEmpty()) asking = true else values[id] = if (it) "true" else "false"
            }
            if (asking) XDialog("打开$label", { asking = false },
                confirm = { XButton("我知道了，打开", { asking = false; values[id] = "true" }, kind = Kind.Primary) },
                dismiss = { XButton("取消", { asking = false }, kind = Kind.Ghost) },
            ) { Text(confirm) }
        }
        "percent" -> Cell(gap = 4.dp) {
            val v = value.toFloatOrNull() ?: 0f
            Row {
                Text(label, color = c.text, fontSize = 15.sp, modifier = Modifier.weight(1f))
                Text("${(v * 100).roundToInt()}%", color = c.accent, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
            }
            Slider(value = v, onValueChange = { values[id] = String.format(java.util.Locale.US, "%.2f", (it * 20).roundToInt() / 20f) },
                valueRange = 0f..1f, steps = 19,
                colors = SliderDefaults.colors(thumbColor = c.accent, activeTrackColor = c.accent, inactiveTrackColor = c.fill,
                    activeTickColor = c.accentText.copy(alpha = 0.4f), inactiveTickColor = c.borderStrong))
            Hint(hint)
        }
        "number" -> Cell {
            val decimals = f.optInt("decimals", 0)
            val min = f.optDouble("min"); val max = f.optDouble("max")
            val n = value.toDoubleOrNull()
            val bad = n == null || (!min.isNaN() && n < min) || (!max.isNaN() && n > max)
            val below = if (bad) "范围 ${fmt(min)} – ${fmt(max)}" else hint
            OutlinedTextField(
                value = value, onValueChange = { values[id] = it.trim() },
                label = { Text(label) }, singleLine = true, modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(Dimens.radius), colors = fieldColors(),
                suffix = { Text(f.optString("suffix")) },
                keyboardOptions = KeyboardOptions(keyboardType = if (decimals > 0) KeyboardType.Decimal else KeyboardType.Number),
                supportingText = if (below.isEmpty()) null else ({ Text(below) }),
                isError = bad,
            )
        }
        "choice" -> {
            val objects = f.optJSONArray("options").objects()
            if (id == "tiku.ai_mode") Column {
                // the same three cards as the update guide
                Text(label, Modifier.padding(start = Dimens.pad, end = Dimens.pad, top = 14.dp), color = c.text, fontSize = 15.sp)
                ModeCards(pickable = true)
            } else if (objects.size <= 3) Cell {
                Text(label, color = c.text, fontSize = 15.sp)
                Segmented(objects.map { it.optString("value") to it.optString("label") }, value, { values[id] = it })
                Hint(objects.firstOrNull { it.optString("value") == value }?.optString("hint").orEmpty().ifEmpty { hint })
            } else Column {
                RowText(label, hint, Modifier.padding(start = Dimens.pad, end = Dimens.pad, top = 14.dp))
                Options {
                    objects.forEach { o ->
                        val v = o.optString("value")
                        OptionRow(o.optString("label"), v == value, { values[id] = v }, hint = o.optString("hint"))
                    }
                }
            }
        }
        "text", "secret" -> Cell {
            val ctx = LocalContext.current
            OutlinedTextField(
                value = value, onValueChange = {
                    // the models added from the list are asked with the same key
                    if (id == "tiku.key") SettingsModel.models(ctx, "key", it)
                    values[id] = it
                }, label = { Text(label) },
                singleLine = true, modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(Dimens.radius), colors = fieldColors(),
                visualTransformation = if (f.optString("type") == "secret") PasswordVisualTransformation() else VisualTransformation.None,
                supportingText = if (hint.isEmpty()) null else ({ Text(hint) }),
            )
        }
        "providers" -> ProvidersField(f)
        "aiprovider" -> AiProviderField(label)
        "model" -> ModelPicker(label, value) { values[id] = it }
        "backupproviders" -> BackupProvidersField()
        "more" -> MoreRow(label, hint)
        "aitest" -> AiTestRow()
    }
}

private fun fmt(d: Double) = if (d.isNaN()) "" else if (d == d.toLong().toDouble()) d.toLong().toString() else d.toString()

/** 答题方式: mode (none / 题库 / AI / both) + the providers of those kinds, 题库 first. */
@Composable
private fun ProvidersField(f: JSONObject) {
    val id = f.optString("id")
    val values = SettingsModel.values
    val options = f.optJSONArray("options").objects()
    val kindOf = options.associate { it.optString("value") to it.optString("kind") }
    val picked = split(values[id])
    val kinds = picked.map { kindOf[it] ?: "tiku" }.toSet()
    val mode = when { kinds.isEmpty() -> "none"; kinds == setOf("tiku") -> "tiku"; kinds == setOf("ai") -> "ai"; else -> "both" }

    fun store(list: List<String>) {
        val tiku = list.filter { (kindOf[it] ?: "tiku") == "tiku" }
        val ai = list.filter { kindOf[it] == "ai" }
        values[id] = (tiku + ai).joinToString(",")
    }

    fun applyMode(m: String) {
        val tiku = picked.filter { (kindOf[it] ?: "tiku") == "tiku" }
        val ai = picked.filter { kindOf[it] == "ai" }
        val parts = mutableListOf<String>()
        if (m == "tiku" || m == "both") parts += tiku.ifEmpty { listOf("TikuYanxi") }
        if (m == "ai" || m == "both") parts += ai.ifEmpty { listOf("AI") }
        store(parts)
    }

    Column {
        val modes = f.optJSONArray("modes").objects()
        val shownKinds = when (mode) { "tiku" -> setOf("tiku"); "ai" -> setOf("ai"); "both" -> setOf("tiku", "ai"); else -> emptySet() }
        val choices = options.filter { it.optString("kind") in shownKinds && (!it.optBoolean("legacy") || it.optString("value") in picked) }
        val aiOnly = mode == "ai" && choices.size == 1 && choices[0].optString("value") in picked
        Cell {
            Text(f.optString("label"), color = X.colors.text, fontSize = 15.sp)
            Segmented(modes.map { it.optString("value") to it.optString("label") }, mode, { applyMode(it) })
            Hint(modes.firstOrNull { it.optString("value") == mode }?.optString("hint").orEmpty())
        }
        if (!aiOnly && mode != "none") {
            // the number: which is asked first
            Options {
                choices.forEach { o ->
                    val v = o.optString("value")
                    val index = picked.indexOf(v)
                    OptionRow(o.optString("label"), index >= 0, { store(if (index >= 0) picked - v else picked + v) },
                        hint = o.optString("hint"), multi = true, order = index + 1)
                }
            }
            Hint(f.optString("hint"), Modifier.padding(start = Dimens.pad, end = Dimens.pad, bottom = 14.dp))
        }
    }
}

private const val CUSTOM_PROVIDERS = "tiku.custom_providers"

/** Saved 自定义服务商: [{name, endpoint}] as JSON in tiku.custom_providers. */
private fun customProviders(saved: String): List<Pair<String, String>> = runCatching {
    JSONArray(saved.ifBlank { "[]" }).objects().map { it.optString("name") to it.optString("endpoint") }
        .filter { it.first.isNotBlank() && it.second.isNotBlank() }
}.getOrDefault(emptyList())

/** One service in the picker: a built-in company or a saved custom one. */
private data class Service(val name: String, val endpoint: String, val console: String, val custom: Boolean)

/**
 * 模型服务商: one row with the service in use; tapping it opens 选择服务商, a two-level menu
 * (国内 / 海外 / 自定义 → the services of that category) like the desktop ProviderPickerDialog.
 */
@Composable
private fun AiProviderField(label: String) {
    val ctx = LocalContext.current
    val c = X.colors
    val values = SettingsModel.values
    val endpoint = (values["tiku.endpoint"] ?: "").trim().trimEnd('/')
    val saved = values[CUSTOM_PROVIDERS] ?: ""
    val custom = remember(saved) { customProviders(saved) }
    val builtIn = SettingsModel.schema.optJSONArray("aiProviders").objects()
    val current = builtIn.firstOrNull { it.optString("endpoint") == endpoint }
    val currentName = current?.optString("name") ?: custom.firstOrNull { it.second == endpoint }?.first ?: ""
    var picking by remember { mutableStateOf(false) }

    Column {
        Row(Modifier.fillMaxWidth().clickable(role = Role.Button) { picking = true }
            .padding(start = Dimens.pad, end = 12.dp, top = 12.dp, bottom = 12.dp),
            verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(label, color = c.muted, fontSize = 12.sp)
                Text(currentName.ifEmpty { if (endpoint.isEmpty()) "未选择" else "请重新选择" },
                    color = if (currentName.isNotEmpty()) c.text else c.muted, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                Text(endpoint.ifEmpty { "国内、海外常用服务，或你自己的服务" }, color = c.muted, fontSize = 12.sp,
                    maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            Text("更换", color = c.muted, fontSize = 13.sp)
            Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, null, tint = c.faint)
        }
        val console = current?.optString("console").orEmpty()
        if (console.isNotEmpty()) Box(Modifier.padding(start = 6.dp, bottom = 6.dp).clip(Pill)
            .clickable(role = Role.Button) { openLink(ctx, console) }.heightIn(min = 44.dp).padding(horizontal = 10.dp),
            contentAlignment = Alignment.Center) {
            Text("获取 API Key ↗", color = c.accent, fontSize = 13.sp, fontWeight = FontWeight.Medium)
        }
    }

    if (picking) ProviderPicker(endpoint, builtIn, custom, saved) { picking = false }
}

private fun openLink(ctx: Context, url: String) {
    runCatching { ctx.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
}

/** 选择服务商: full screen; first the categories, then the services of the chosen one. */
@Composable
private fun ProviderPicker(
    endpoint: String, builtIn: List<JSONObject>, custom: List<Pair<String, String>>, saved: String,
    onPick: ((String) -> Unit)? = null, onClose: () -> Unit,
) {
    val ctx = LocalContext.current
    val c = X.colors
    val scope = rememberCoroutineScope()
    val values = SettingsModel.values
    val regions = SettingsModel.schema.optJSONArray("aiRegions").objects()
        .map { it.optString("id") to it.optString("label") } + ("custom" to "自定义服务")
    fun servicesOf(id: String): List<Service> =
        if (id == "custom") custom.map { Service(it.first, it.second, "", true) }
        else builtIn.filter { it.optString("region") == id }
            .map { Service(it.optString("name"), it.optString("endpoint"), it.optString("console"), false) }
    var category by remember { mutableStateOf("") }
    var adding by remember { mutableStateOf(false) }
    var removing by remember { mutableStateOf<Service?>(null) }

    fun back() { if (category.isEmpty()) onClose() else category = "" }
    // onPick: 备用服务商 — the address goes to that dialog, the primary service stays as it is
    fun pick(e: String) { if (onPick != null) onPick(e) else values["tiku.endpoint"] = e; onClose() }

    Dialog(onDismissRequest = { back() }, properties = DialogProperties(usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) {
        BarsInTheLook((LocalView.current.parent as? DialogWindowProvider)?.window, c.dark)
        Column(Modifier.fillMaxSize().background(c.bg).safeDrawingPadding().verticalScroll(rememberScrollState()).padding(Dimens.pad),
            verticalArrangement = Arrangement.spacedBy(Dimens.gap)) {
            Row(Modifier.offset(x = (-12).dp), verticalAlignment = Alignment.CenterVertically) {
                IconTap(Icons.AutoMirrored.Filled.ArrowBack, "返回", { back() }, tint = c.text)
                Spacer(Modifier.size(4.dp))
                PageHeader(if (category == "lan") "局域网模型"
                    else regions.firstOrNull { it.first == category }?.second?.substringBefore("（") ?: "选择服务商")
            }
            if (category.isEmpty()) {
                RowsCard {
                    regions.forEachIndexed { i, (id, title) ->
                        val inUse = servicesOf(id).any { it.endpoint == endpoint }
                        if (i > 0) RowDivider()
                        MenuLine(title.substringBefore("（"), when {
                            inUse -> "正在使用：" + servicesOf(id).first { it.endpoint == endpoint }.name
                            id == "custom" && custom.isEmpty() -> "中转站、公司网关等，自己添加"
                            else -> "${servicesOf(id).size} 个服务"
                        }) { category = id }
                    }
                    // a model server on a computer in the same Wi-Fi (the primary service only)
                    if (onPick == null) {
                        RowDivider()
                        MenuLine("局域网模型", if (isLanEndpoint(endpoint)) "正在使用：$endpoint"
                            else "同一 Wi-Fi 电脑上的 llama.cpp、Ollama、LM Studio") { category = "lan" }
                    }
                }
                Text("都需要兼容 OpenAI 接口。海外服务在国内通常需要网络代理。", color = c.muted, fontSize = 12.sp)
            } else if (category == "lan") {
                LanModelsField("在电脑上先启动模型服务（llama.cpp、Ollama、LM Studio 等），填电脑的局域网地址后检测，点一个模型即可使用")
            } else {
                val list = servicesOf(category)
                if (list.isNotEmpty()) RowsCard {
                    Options {
                        list.forEach { s ->
                            OptionRow(s.name, s.endpoint == endpoint, { pick(s.endpoint) }, hint = s.endpoint, oneLineHint = true,
                                trailing = if (s.custom) ({ IconTap(Icons.Filled.Delete, "删除", { removing = s }) }) else null)
                        }
                    }
                }
                if (category == "custom") {
                    if (list.isEmpty()) Text("还没有自定义服务。中转站、公司内部网关等兼容 OpenAI 接口的服务，可以在这里添加。",
                        color = c.muted, fontSize = 13.sp)
                    XButton("添加自定义服务", { adding = true }, Modifier.fillMaxWidth(), Kind.Primary)
                } else {
                    Text("选好后到“API Key”里填写这个服务的密钥。", color = c.muted, fontSize = 12.sp)
                }
            }
        }
        Shade(adding || removing != null)
    }

    if (adding) {
        var name by remember { mutableStateOf("") }
        var url by remember { mutableStateOf("") }
        var error by remember { mutableStateOf("") }
        XDialog("添加自定义服务", { adding = false },
            confirm = {
                XButton("保存并使用", {
                    scope.launch {
                        val result = withContext(Dispatchers.IO) {
                            JSONObject(TaskBridge.addCustomProvider(ctx, saved, name, url))
                        }
                        if (result.optBoolean("ok")) {
                            values[CUSTOM_PROVIDERS] = result.optString("value")
                            adding = false
                            pick(result.optString("endpoint"))
                        } else {
                            error = result.optString("error")
                        }
                    }
                }, kind = Kind.Primary)
            },
            dismiss = { XButton("取消", { adding = false }, kind = Kind.Ghost) },
        ) {
            OutlinedTextField(name, { name = it.take(24) }, label = { Text("名称") }, singleLine = true,
                modifier = Modifier.fillMaxWidth(), shape = RoundedCornerShape(Dimens.radius), colors = fieldColors())
            OutlinedTextField(url, { url = it.trim() }, label = { Text("接口地址") }, singleLine = true,
                placeholder = { Text("https://api.example.com/v1 或 http://192.168.1.10:8080/v1") },
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
                modifier = Modifier.fillMaxWidth(), shape = RoundedCornerShape(Dimens.radius), colors = fieldColors())
            Text(error.ifEmpty { "地址填到 /v1，不要带 /chat/completions" },
                color = if (error.isEmpty()) c.muted else c.danger, fontSize = 12.sp)
        }
    }

    removing?.let { s ->
        XDialog("删除自定义服务", { removing = null },
            confirm = {
                XButton("删除", {
                    scope.launch {
                        values[CUSTOM_PROVIDERS] = withContext(Dispatchers.IO) {
                            TaskBridge.removeCustomProvider(ctx, saved, s.endpoint)
                        }
                        if (onPick == null && endpoint == s.endpoint) values["tiku.endpoint"] = ""
                        removing = null
                    }
                }, kind = Kind.Danger)
            },
            dismiss = { XButton("取消", { removing = null }, kind = Kind.Ghost) },
        ) { Text("删除“${s.name}”（${s.endpoint}）？") }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ModelPicker(label: String, model: String, set: (String) -> Unit) {
    val ctx = LocalContext.current
    val c = X.colors
    val scope = rememberCoroutineScope()
    val values = SettingsModel.values
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf("") }
    var hidden by remember { mutableStateOf(0) }
    val models = remember { mutableStateListOf<String>() }
    val endpoint = values["tiku.endpoint"] ?: ""
    val key = values["tiku.key"] ?: ""
    fun fetch() {
        busy = true; error = ""
        scope.launch {
            val result = withContext(Dispatchers.IO) { JSONObject(TaskBridge.listModels(ctx, endpoint, key, values["tiku.http_proxy"] ?: "")) }
            busy = false
            if (result.optBoolean("ok")) {
                models.clear()
                val arr = result.optJSONArray("models") ?: JSONArray()
                for (i in 0 until arr.length()) models.add(arr.getString(i))
                hidden = result.optInt("hidden")
            } else {
                error = result.optString("error")
            }
        }
    }
    // No "获取" step to learn: the list comes by itself shortly after the service and key are there.
    LaunchedEffect(endpoint, key) {
        models.clear(); error = ""
        if (endpoint.isNotBlank() && key.isNotBlank()) { kotlinx.coroutines.delay(900); fetch() }
    }
    // 模型: one field (type a name, or tap one from the list under it), the list refreshed from its icon
    Cell {
        OutlinedTextField(
            value = model, onValueChange = set, label = { Text(label) },
            singleLine = true, modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(Dimens.radius), colors = fieldColors(),
            trailingIcon = {
                IconButton({ fetch() }, enabled = !busy && endpoint.isNotBlank()) {
                    Icon(Icons.Filled.Refresh, "重新获取模型列表", tint = if (busy) c.faint else c.muted)
                }
            },
            supportingText = {
                Text(when {
                    busy -> "正在获取模型列表…"
                    error.isNotEmpty() -> "获取模型列表失败：$error"
                    models.isNotEmpty() -> "${models.size} 个能答题的模型，点一个即可使用" +
                        if (hidden > 0) "（已隐藏 $hidden 个向量、语音、绘图等模型）" else ""
                    else -> "填写模型名称；填好服务商和 API Key 后会列出可用的模型"
                }, color = if (error.isNotEmpty() && !busy) c.danger else c.muted)
            },
        )
        if (models.isNotEmpty()) {
            val state = remember(SettingsModel.json()) { TaskBridge.modelList(ctx, SettingsModel.json()) }
            val chosen = state.optJSONArray("models").let { a -> List(a?.length() ?: 0) { a!!.getString(it) } }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                models.forEach { m ->
                    val place = chosen.indexOf(m) + 1
                    ModelChip(m, place, if (place > 0) chosen.size > 1 else !state.optBoolean("full"),
                        { SettingsModel.models(ctx, "pick", m) }) { SettingsModel.models(ctx, "toggle", m) }
                }
            }
            Hint(state.optString("note"))
            if (state.optBoolean("canEnable")) XButton("启用多 AI 审题", { values["tiku.ai_review"] = "true" }, kind = Kind.Primary)
        }
    }
}

/** A model: its name makes it the first choice, the mark behind it adds it to those chosen or takes it away. */
@Composable
private fun ModelChip(name: String, place: Int, can: Boolean, pick: () -> Unit, toggle: () -> Unit) {
    val c = X.colors
    val on = place > 0
    val front = if (place == 1) c.accentText else if (on) c.accent else c.text
    Row(Modifier.padding(vertical = 4.dp).clip(RoundedCornerShape(18.dp))
        .background(if (place == 1) c.accent else if (on) c.accentSoft else c.fill).heightIn(min = 36.dp),
        verticalAlignment = Alignment.CenterVertically) {
        Text(if (place > 1) "$place · $name" else name,
            Modifier.weight(1f, fill = false).selectable(place == 1, role = Role.RadioButton, onClick = pick)
                .padding(start = 14.dp, top = 8.dp, bottom = 8.dp), color = front, fontSize = 13.sp)
        Box(Modifier.size(40.dp, 36.dp).clickable(can, role = Role.Button, onClick = toggle), contentAlignment = Alignment.Center) {
            Icon(if (on) Icons.Filled.Close else Icons.Filled.Add, (if (on) "移除 " else "添加 ") + name, Modifier.size(16.dp),
                tint = front.copy(alpha = if (can) 1f else 0.35f))
        }
    }
}

// ---------------------------------------------------------------- 备用服务商

private const val BACKUPS = "tiku.backup_providers"
private const val MAX_BACKUPS = 8

private data class Backup(val endpoint: String, val key: String, val model: String)

private fun backups(saved: String): List<Backup> = runCatching {
    JSONArray(saved.ifBlank { "[]" }).objects()
        .map { Backup(it.optString("endpoint").trim().trimEnd('/'), it.optString("key").trim(), it.optString("model").trim()) }
        .filter { it.endpoint.isNotEmpty() }
}.getOrDefault(emptyList())

private fun storeBackups(list: List<Backup>) {
    SettingsModel.values[BACKUPS] = if (list.isEmpty()) "" else JSONArray(list.take(MAX_BACKUPS).map {
        JSONObject().put("endpoint", it.endpoint).put("key", it.key).put("model", it.model)
    }).toString()
}

/** Same rules as core aiproviders::problem on a phone: https, or http on the home network. */
private fun backupProblem(b: Backup): String = when {
    b.endpoint.isEmpty() -> "还没选择服务商"
    !b.endpoint.startsWith("https://") && !isLanEndpoint(b.endpoint) -> "手机上只能使用 https 地址，或家里局域网的 http 地址"
    b.model.isEmpty() -> "还没填写模型名称"
    b.key.isEmpty() -> "还没填写 API Key"
    else -> ""
}

/**
 * 备用服务商: tried in order when the primary service fails (connection, timeout, wrong key, quota,
 * server error). Each row moves up / down, becomes the primary (swapping with it), or is edited / removed.
 */
@Composable
private fun BackupProvidersField() {
    val c = X.colors
    val values = SettingsModel.values
    val list = backups(values[BACKUPS] ?: "")
    val names = SettingsModel.schema.optJSONArray("aiProviders").objects().associate { it.optString("endpoint") to it.optString("name") } +
        customProviders(values[CUSTOM_PROVIDERS] ?: "").associate { it.second to it.first }
    var editing by remember { mutableStateOf<Int?>(null) }      // -1: adding

    fun move(i: Int, d: Int) {
        val l = list.toMutableList(); val j = i + d
        if (j in l.indices) { val t = l[i]; l[i] = l[j]; l[j] = t; storeBackups(l) }
    }
    fun promote(i: Int) {
        val chosen = list[i]
        val old = Backup((values["tiku.endpoint"] ?: "").trim().trimEnd('/'), values["tiku.key"] ?: "", values["tiku.model"] ?: "")
        val rest = list.toMutableList()
        if (old.endpoint.isNotEmpty()) rest[i] = old else rest.removeAt(i)
        values["tiku.endpoint"] = chosen.endpoint; values["tiku.key"] = chosen.key; values["tiku.model"] = chosen.model
        storeBackups(rest)
    }

    Cell(gap = 10.dp) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            RowText("备用服务商", "上面的服务商出错（连不上、超时、Key 无效、额度不足）时按顺序换下一个", Modifier.weight(1f))
            XButton("添加", { editing = -1 }, enabled = list.size < MAX_BACKUPS)
        }
        list.forEachIndexed { i, b ->
            val problem = backupProblem(b)
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(Dimens.radius)).background(c.surfaceAlt)
                .padding(start = 12.dp, end = 4.dp, top = 10.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    Badge("${i + 2}", c.accent, c.accentSoft)
                    Column(Modifier.weight(1f).padding(end = 8.dp)) {
                        Text(names[b.endpoint] ?: b.endpoint, color = c.text,
                            fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Text(problem.ifEmpty { b.model }, color = if (problem.isEmpty()) c.muted else c.warning,
                            fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                }
                // a line of their own: beside the name there is no room for five that can be hit
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                    IconTap(Icons.Filled.KeyboardArrowUp, "上移", { move(i, -1) }, i > 0)
                    IconTap(Icons.Filled.KeyboardArrowDown, "下移", { move(i, 1) }, i < list.lastIndex)
                    IconTap(Icons.Filled.Star, "设为首选", { promote(i) })
                    IconTap(Icons.Filled.Edit, "编辑", { editing = i })
                    IconTap(Icons.Filled.Delete, "删除", { storeBackups(list.filterIndexed { j, _ -> j != i }) }, tint = c.danger)
                }
            }
        }
        if (list.isEmpty()) Text("还没有备用服务商：上面的服务商出错时，AI 答不了的题会随机作答或留空。", color = c.faint, fontSize = 12.sp)
    }

    editing?.let { i -> BackupEditor(i, list.getOrNull(i)) { editing = null } }
}

/** Add (index -1) or change one backup: service, API Key, model (typed or from the service's list). */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun BackupEditor(index: Int, entry: Backup?, onClose: () -> Unit) {
    val ctx = LocalContext.current
    val c = X.colors
    val scope = rememberCoroutineScope()
    val values = SettingsModel.values
    var endpoint by remember { mutableStateOf(entry?.endpoint ?: "") }
    var key by remember { mutableStateOf(entry?.key ?: "") }
    var model by remember { mutableStateOf(entry?.model ?: "") }
    var error by remember { mutableStateOf("") }
    var picking by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    val models = remember { mutableStateListOf<String>() }
    val saved = values[CUSTOM_PROVIDERS] ?: ""
    val custom = remember(saved) { customProviders(saved) }
    val builtIn = SettingsModel.schema.optJSONArray("aiProviders").objects()
    val name = builtIn.firstOrNull { it.optString("endpoint") == endpoint }?.optString("name")
        ?: custom.firstOrNull { it.second == endpoint }?.first ?: ""

    XDialog(if (index < 0) "添加备用服务商" else "编辑备用服务商 ${index + 2}", onClose,
        confirm = {
            XButton("保存", {
                val b = Backup(endpoint.trim().trimEnd('/'), key.trim(), model.trim())
                error = backupProblem(b)
                if (error.isEmpty()) {
                    val list = backups(values[BACKUPS] ?: "").toMutableList()
                    if (index in list.indices) list[index] = b else list.add(b)
                    storeBackups(list)
                    onClose()
                }
            }, kind = Kind.Primary)
        },
        dismiss = { XButton("取消", onClose, kind = Kind.Ghost) },
    ) {
        Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(Dimens.radius)).background(c.surfaceAlt)
            .clickable(role = Role.Button) { picking = true }.heightIn(min = 52.dp).padding(start = 14.dp, end = 10.dp, top = 10.dp, bottom = 10.dp),
            verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(name.ifEmpty { if (endpoint.isEmpty()) "选择服务商" else "请重新选择" },
                    color = if (name.isEmpty()) c.muted else c.text, fontSize = 15.sp, fontWeight = FontWeight.Medium)
                if (endpoint.isNotEmpty()) Text(endpoint, color = c.muted, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, null, tint = c.faint)
        }
        OutlinedTextField(value = key, onValueChange = { key = it }, label = { Text("API Key") }, singleLine = true,
            modifier = Modifier.fillMaxWidth(), shape = RoundedCornerShape(Dimens.radius), colors = fieldColors(),
            visualTransformation = PasswordVisualTransformation())
        OutlinedTextField(value = model, onValueChange = { model = it }, label = { Text("模型名称") }, singleLine = true,
            modifier = Modifier.fillMaxWidth(), shape = RoundedCornerShape(Dimens.radius), colors = fieldColors())
        XButton(if (busy) "正在获取…" else "获取可用模型", {
            busy = true; error = ""
            scope.launch {
                val result = withContext(Dispatchers.IO) { JSONObject(TaskBridge.listModels(ctx, endpoint, key, values["tiku.http_proxy"] ?: "")) }
                busy = false
                if (result.optBoolean("ok")) {
                    models.clear()
                    val arr = result.optJSONArray("models") ?: JSONArray()
                    for (j in 0 until arr.length()) models.add(arr.getString(j))
                } else error = result.optString("error")
            }
        }, Modifier.fillMaxWidth(), enabled = !busy && endpoint.isNotEmpty())
        if (models.isNotEmpty()) {
            val q = model.trim().lowercase()
            val shown = if (q.isEmpty() || model.trim() in models) models else models.filter { q in it.lowercase() }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                shown.take(60).forEach { m -> Chip(m, model == m) { model = m } }
            }
        }
        if (error.isNotEmpty()) Text(error, color = c.warning, fontSize = 12.sp)
    }

    if (picking) ProviderPicker(endpoint, builtIn, custom, saved, onPick = { e ->
        if (e != endpoint) models.clear()
        endpoint = e
    }) { picking = false }
}

// ---------------------------------------------------------------- 更多 AI 选项 / 测试

/** One row that unfolds the rarely needed AI settings (图片、合并提问、请求间隔 …). */
@Composable
private fun MoreRow(label: String, hint: String) {
    val c = X.colors
    val open = SettingsModel.moreOpen
    val turn by animateFloatAsState(if (open) 180f else 0f, tween(X.motion.normal), label = "more")
    Row(Modifier.fillMaxWidth().clickable(role = Role.Button) { SettingsModel.moreOpen = !open }
        .heightIn(min = 56.dp).padding(horizontal = Dimens.pad, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        RowText(label, if (open) "" else "$hint，一般不用改", Modifier.weight(1f))
        Icon(Icons.Filled.KeyboardArrowDown, null, tint = c.faint, modifier = Modifier.graphicsLayer { rotationZ = turn })
    }
}

/** 测试: asks the chosen model one tiny question, so a wrong key / model shows now, not during the run. */
@Composable
private fun AiTestRow() {
    val ctx = LocalContext.current
    val c = X.colors
    val scope = rememberCoroutineScope()
    val values = SettingsModel.values
    val endpoint = values["tiku.endpoint"] ?: ""
    val key = values["tiku.key"] ?: ""
    val model = values["tiku.model"] ?: ""
    var state by remember(endpoint, key, model) { mutableStateOf("idle") }
    var message by remember(endpoint, key, model) { mutableStateOf("") }
    Cell {
        XButton(if (state == "running") "正在测试…" else "测试一下", {
            state = "running"
            scope.launch {
                val started = System.currentTimeMillis()
                val reason = withContext(Dispatchers.IO) { TaskBridge.testAi(ctx, endpoint, key, model, values["tiku.http_proxy"] ?: "") }
                state = if (reason.isEmpty()) "ok" else "error"
                message = reason.ifEmpty { "可以使用，%.1f 秒回答".format((System.currentTimeMillis() - started) / 1000.0) }
            }
        }, Modifier.fillMaxWidth(), kind = if (state == "ok") Kind.Secondary else Kind.Primary,
            enabled = state != "running" && endpoint.isNotBlank() && model.isNotBlank())
        Text(when (state) { "idle" -> "选好模型后点一下，确认 API Key 和模型都能用"; "ok" -> "✓ $message"; else -> message },
            color = when (state) { "ok" -> c.success; "error" -> c.danger; else -> c.muted }, fontSize = 12.sp)
    }
}

/** http on the home network (192.168.x / 10.x / 172.16–31.x): the same rule as the core's aichat::is_lan. */
fun isLanEndpoint(url: String): Boolean {
    val host = runCatching { Uri.parse(url.trim()).host }.getOrNull() ?: return false
    val p = host.split('.').mapNotNull { it.toIntOrNull() }
    if (p.size != 4 || host.count { it == '.' } != 3) return false
    return p[0] == 10 || (p[0] == 192 && p[1] == 168) || (p[0] == 172 && p[1] in 16..31)
}

/**
 * 检测局域网模型: a model server (llama.cpp, Ollama, LM Studio…) on a computer in the same Wi-Fi.
 * Asks the address the user types on the common ports; picking a model saves the server as a
 * custom provider and makes it the 答题模型.
 */
@Composable
private fun LanModelsField(hint: String) {
    val ctx = LocalContext.current
    val c = X.colors
    val scope = rememberCoroutineScope()
    val values = SettingsModel.values
    var host by remember { mutableStateOf(runCatching { Uri.parse(values["tiku.endpoint"] ?: "").host }.getOrNull()
        ?.takeIf { isLanEndpoint(values["tiku.endpoint"] ?: "") }.orEmpty()) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf("") }
    val found = remember { mutableStateListOf<Pair<String, String>>() }   // endpoint to model
    RowsCard {
        Cell(gap = 10.dp) {
        OutlinedTextField(host, { host = it.trim() }, label = { Text("电脑的局域网地址") }, singleLine = true,
            placeholder = { Text("192.168.1.10") },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri),
            modifier = Modifier.fillMaxWidth(), shape = RoundedCornerShape(Dimens.radius), colors = fieldColors())
        XButton(if (busy) "正在检测…" else "检测", {
            busy = true; error = ""; found.clear()
            scope.launch {
                val r = withContext(Dispatchers.IO) { runCatching { JSONObject(TaskBridge.detectLanModels(ctx, host)) }.getOrNull() }
                busy = false
                if (r?.optBoolean("ok") == true) {
                    r.optJSONArray("found").objects().forEach { s ->
                        val arr = s.optJSONArray("models") ?: JSONArray()
                        for (j in 0 until arr.length()) found.add(s.optString("endpoint") to arr.getString(j))
                    }
                } else {
                    error = r?.optString("error").orEmpty().ifEmpty { "检测失败" }
                }
            }
        }, Modifier.fillMaxWidth(), kind = Kind.Secondary, enabled = !busy && host.isNotBlank())
        Text(error.ifEmpty { hint }, color = if (error.isEmpty()) c.muted else c.danger, fontSize = 12.sp, lineHeight = 17.sp)
        }
        if (found.isNotEmpty()) {
            RowDivider()
            Options {
                found.forEach { (endpoint, model) ->
                    val chosen = values["tiku.endpoint"] == endpoint && values["tiku.model"] == model
                    OptionRow(model, chosen, {
                        scope.launch {
                            val saved = values[CUSTOM_PROVIDERS] ?: ""
                            val r = withContext(Dispatchers.IO) {
                                runCatching { JSONObject(TaskBridge.addCustomProvider(ctx, saved, "局域网 ${Uri.parse(endpoint).host}", endpoint)) }.getOrNull()
                            }
                            if (r?.optBoolean("ok") == true) values[CUSTOM_PROVIDERS] = r.optString("value")
                            values["tiku.endpoint"] = endpoint
                            values["tiku.model"] = model
                        }
                    }, hint = endpoint.removePrefix("http://").removeSuffix("/v1"), oneLineHint = true)
                }
            }
        }
    }
}

/** AI services set up: the primary one and the 备用服务商 (多 AI 审题 needs two, three to settle a split). */
fun aiServiceCount(): Int {
    val v = SettingsModel.values
    val primary = if ((v["tiku.endpoint"] ?: "").isNotBlank()) 1 else 0
    return primary + backups(v[BACKUPS] ?: "").size
}
