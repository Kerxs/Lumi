package io.github.kerxs.xxtplus

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.AutoAwesome
import androidx.compose.material.icons.filled.BlurOn
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Hub
import androidx.compose.material.icons.filled.Quiz
import androidx.compose.material3.Icon
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers

@Composable
fun PageHeader(title: String, subtitle: String = "") {
    val c = X.colors
    Column {
        Text(title, Modifier.semantics { heading() }, color = c.text, fontSize = 22.sp, fontWeight = FontWeight.Bold)
        if (subtitle.isNotEmpty()) Text(subtitle, color = c.muted, fontSize = 12.sp, lineHeight = 17.sp)
    }
}

// 设置 is in SettingsPages.kt (二级菜单).

// ------------------------------------------------------------------ 后台保活

/** Re-reads system state whenever the user comes back from a settings page. */
@Composable
internal fun rememberResumeTick(): Int {
    var tick by remember { mutableIntStateOf(0) }
    val owner = LocalLifecycleOwner.current
    DisposableEffect(owner) {
        val observer = LifecycleEventObserver { _, e -> if (e == Lifecycle.Event.ON_RESUME) tick++ }
        owner.lifecycle.addObserver(observer)
        onDispose { owner.lifecycle.removeObserver(observer) }
    }
    return tick
}

fun openAccessibilitySettings(ctx: android.content.Context) {
    ctx.startActivity(android.content.Intent(android.provider.Settings.ACTION_ACCESSIBILITY_SETTINGS)
        .addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK))
}

@Composable
fun KeepAliveContent() {
    val ctx = LocalContext.current
    val c = X.colors
    val tick = rememberResumeTick()
    val ignoring = remember(tick) { KeepAlive.isIgnoringBatteryOptimizations(ctx) }
    val notifications = remember(tick) { hasNotificationPermission(ctx) }
    val vendor = remember { KeepAlive.vendor() }
    var autostart by remember { mutableStateOf(KeepAlive.autostartConfirmed(ctx)) }
    val askNotify = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { }  // re-read on resume

    Column(verticalArrangement = Arrangement.spacedBy(Dimens.gapCards)) {
        Text("视频要按真实时长上报进度，任务会运行很久。请完成下面三项，任务才能在息屏和切到后台时继续运行；运行时建议连接充电器。",
            color = c.text, fontSize = 14.sp)
        StepCard(
            title = "1. 允许通知",
            body = "运行时显示常驻通知（可在通知里暂停 / 停止），需要选择课程或确认时提醒你。",
            consequence = KeepAlive.CONSEQUENCE_NOTIFY, done = notifications, action = "允许通知", appearDelay = 0,
            onAction = {
                if (android.os.Build.VERSION.SDK_INT >= 33) askNotify.launch(android.Manifest.permission.POST_NOTIFICATIONS)
                else KeepAlive.openNotificationSettings(ctx)
            },
        )
        StepCard(
            title = "2. 关闭电池优化",
            body = "让系统在息屏后不限制本应用的网络和计时。点按钮后在系统弹窗里选“允许”。",
            consequence = KeepAlive.CONSEQUENCE_BATTERY, done = ignoring, action = "关闭电池优化", appearDelay = 60,
            onAction = { KeepAlive.requestIgnoreBatteryOptimizations(ctx) },
        )
        XCard(Modifier.fillMaxWidth(), title = "3. 允许后台运行", appearDelay = 120,
            trailing = { StatusPill(if (autostart) "running" else "idle", if (autostart) "已确认" else "未设置") }) {
            Text("${vendor.name}：这个开关在手机厂商的设置里，应用不能替你打开，也查不到有没有打开。有的手机叫它“自启动”，作用是允许应用留在后台；Lumi 课光不会在开机时自己打开。步骤：",
                color = c.text, fontSize = 13.sp)
            vendor.steps.forEach { Text("• $it", color = c.text, fontSize = 13.sp) }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                XButton("打开后台设置", { KeepAlive.openAutostartSettings(ctx) }, Modifier.weight(1f))
                XButton("应用详情", { KeepAlive.openAppDetails(ctx) }, Modifier.weight(1f))
            }
            Text("如果按钮打开的不是对应页面，请在系统设置里按上面的路径查找（不同系统版本位置略有不同）。",
                color = c.muted, fontSize = 12.sp)
            CheckRow("我已按上面的步骤设置好", autostart) { autostart = it; KeepAlive.setAutostartConfirmed(ctx, it) }
            Consequence(KeepAlive.CONSEQUENCE_AUTOSTART, visible = !autostart)
        }
        // 屏幕读题: only once it is on in the settings
        val screenOn by produceState(false, tick) {
            value = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
                runCatching { org.json.JSONObject(TaskBridge.loadSettings(ctx)).opt("screen.enabled")?.toString() == "true" }.getOrDefault(false)
            }
        }
        val serviceOn = remember(tick) { ScreenReadService.isOn(ctx) }
        if (screenOn) StepCard(
            title = "4. 屏幕读题",
            body = "在系统的无障碍设置里找到“Lumi 课光 屏幕读题”并打开（有的手机在“已下载的应用”或“更多服务”里）。打开后屏幕边上出现“读题”按钮，点一下读取当前屏幕上的题目。",
            consequence = "不打开这个无障碍服务：读不到屏幕上的题目，也没有读题按钮。",
            done = serviceOn, action = "打开无障碍设置", appearDelay = 180,
            onAction = { openAccessibilitySettings(ctx) },
        )
        Text("即使都设置好，也不能保证所有机型都不会被系统停止。被停止后重新点“开始运行”即可，超星会保留已看的进度。",
            color = c.muted, fontSize = 12.sp)
    }
}

@Composable
private fun Consequence(text: String, visible: Boolean = true) {
    val c = X.colors
    val m = X.motion
    AnimatedVisibility(visible, enter = fadeIn(tween(m.normal)) + expandVertically(tween(m.normal)),
        exit = fadeOut(tween(m.fast)) + shrinkVertically(tween(m.normal))) {
        Box(Modifier.fillMaxWidth().clip(RoundedCornerShape(Dimens.radius)).background(c.dangerSoft)
            .padding(horizontal = 10.dp, vertical = 8.dp)) {
            Text(text, color = c.danger, fontSize = 12.sp)
        }
    }
}

@Composable
private fun StepCard(title: String, body: String, consequence: String, done: Boolean, action: String,
                     appearDelay: Int, onAction: () -> Unit) {
    val m = X.motion
    XCard(Modifier.fillMaxWidth(), title = title, appearDelay = appearDelay,
        trailing = { StatusPill(if (done) "running" else "idle", if (done) "已完成" else "未设置") }) {
        Text(body, color = X.colors.text, fontSize = 13.sp)
        Consequence(consequence, visible = !done)
        AnimatedVisibility(!done, enter = fadeIn(tween(m.normal)) + expandVertically(tween(m.normal)),
            exit = fadeOut(tween(m.fast)) + shrinkVertically(tween(m.normal))) {
            XButton(action, onAction, Modifier.fillMaxWidth(), Kind.Primary)
        }
    }
}

@Composable
fun KeepAliveScreen() {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(LocalBarSpace.current).padding(Dimens.pad),
        verticalArrangement = Arrangement.spacedBy(Dimens.gapCards)) {
        PageHeader("权限设置", "通知、电池优化、后台运行：息屏和切到后台时任务才不会停")
        KeepAliveContent()
    }
}

// ------------------------------------------------------------------ 开始引导

const val DISCLAIMER = "1. 本软件基于开源项目 Samueli924/chaoxing，遵循 GPL-3.0 协议，仅供学习交流使用，禁止用于任何盈利用途，修改或衍生版本必须同样开源。\n" +
    "2. 本软件与任何课程平台官方都没有关联，不代表其立场。\n" +
    "3. 使用自动化工具可能违反课程平台的用户协议及所在学校的课程或学术诚信规定，可能导致账号受限、封禁或成绩作废。是否使用、如何使用由你自行判断，相关后果由你自行承担。\n" +
    "4. 账号、密码、API Key 和 cookies 加密保存在本应用的私有目录（密钥由系统密钥库保管），请保管好手机，不要在他人的设备上使用。\n" +
    "5. 本软件按“现状”提供，不对运行结果、答题正确率或任何直接、间接损失作任何保证或承担责任。\n" +
    "6. 他人或组织使用本软件进行的任何违法违规行为，与作者无关。"

private fun normalize(s: String) = s.replace(Regex("\\s+"), "")

/** Same as the desktop guide's step indicator: dots fill and turn into checks, connectors fill as you advance. */
@Composable
private fun StepIndicator(count: Int, step: Int) {
    val c = X.colors
    val m = X.motion
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        for (i in 0 until count) {
            val reached = i <= step
            val bg = stateColor(if (reached) c.accent else c.fill, reached, m.normalSpec())
            val sc by animateFloatAsState(if (i == step) 1.08f else 1f, tween(m.normal, easing = OutBack), label = "dotS")
            Box(Modifier.size(26.dp).scale(sc).clip(CircleShape).background(bg), contentAlignment = Alignment.Center) {
                if (i < step) Icon(Icons.Filled.Check, null, tint = c.accentText, modifier = Modifier.size(14.dp))
                else Text("${i + 1}", color = if (reached) c.accentText else c.muted, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
            }
            if (i < count - 1) {
                val fill by animateFloatAsState(if (i < step) 1f else 0f, m.slowSpec(), label = "line")
                Box(Modifier.weight(1f).padding(horizontal = 4.dp).height(2.dp).clip(RoundedCornerShape(1.dp)).background(c.borderStrong)) {
                    Box(Modifier.fillMaxHeight().fillMaxWidth(fill).background(c.accent))
                }
            }
        }
    }
}

/**
 * The guide: 欢迎与声明 → 外观 → 账号 → 答题来源 → 权限设置, or after updating only the pages that are new
 * (`Guide.plan`). Push notifications are not a guide step on the phone: they default to 本机通知, and
 * the notification permission is part of 权限设置.
 */
@Composable
fun OnboardingScreen(brandHidden: Boolean, plan: Pair<List<Int>, Boolean>, onDone: () -> Unit) {
    val ctx = LocalContext.current
    val c = X.colors
    val scope = rememberCoroutineScope()
    val titles = mapOf(Guide.DISCLAIMER_PAGE to "欢迎与声明", Guide.NEWS_PAGE to "Lumi 1.2.0 新内容", Guide.LOOK_PAGE to "选一个喜欢的外观",
        Guide.ACCOUNT_PAGE to "账号", Guide.AUTO_PAGE to "自动完成", Guide.SOURCE_PAGE to "答题来源", Guide.ANSWERS_PAGE to "答题更准，费用自己定",
        Guide.SCREEN_PAGE to "屏幕读题", Guide.TELEMETRY_PAGE to "匿名统计", Guide.PERMISSIONS_PAGE to "权限设置")
    // Old installs may have "false" stored for the statistics that the user never chose (it was
    // the old default): the first time the guide is shown the switch is on; after that it is theirs.
    LaunchedEffect(Unit) {
        val prefs = ctx.getSharedPreferences("app", android.content.Context.MODE_PRIVATE)
        if (!prefs.getBoolean("telemetry_asked", false)) {
            prefs.edit().putBoolean("telemetry_asked", true).apply()
            SettingsModel.values["common.telemetry"] = "true"
        }
    }
    // the pages shown this time (Guide.plan); `pos` walks through them, `step` is the page. Kept as they
    // were at first: when the guide ends the plan is empty at once, and this still slides away.
    val (pages, newOnly) = remember { plan }
    var pos by rememberSaveable { mutableIntStateOf(0) }
    val step = pages[pos.coerceIn(0, pages.lastIndex)]
    var typed by rememberSaveable { mutableStateOf("") }
    var problem by remember { mutableStateOf("") }

    // Only the answer-source step blocks 下一步 (like the desktop guide); it can be skipped with 稍后配置.
    LaunchedEffect(step, SettingsModel.values.toMap()) {
        problem = if (step == Guide.SOURCE_PAGE) SettingsModel.guideProblem(ctx) else ""
    }

    val target = remember { normalize(DISCLAIMER) }
    val canNext = when (step) {
        Guide.DISCLAIMER_PAGE -> normalize(typed) == target
        Guide.SOURCE_PAGE -> problem.isEmpty()
        else -> true
    }

    var unfinished by remember { mutableStateOf<List<Pair<String, String>>>(emptyList()) }

    fun next() = scope.launch {
        SettingsModel.save(ctx)
        when {
            pos < pages.lastIndex -> pos++
            // the keep-alive reminder belongs to the permissions page; the short "what is new" guide skips it
            step == Guide.PERMISSIONS_PAGE && KeepAlive.missing(ctx).isNotEmpty() -> unfinished = KeepAlive.missing(ctx)
            else -> onDone()
        }
    }

    if (unfinished.isNotEmpty()) XDialog("权限设置还没有完成", { unfinished = emptyList() },
        confirm = { XButton("去完成设置", { unfinished = emptyList() }, kind = Kind.Primary) },
        dismiss = { XButton("仍然开始", { unfinished = emptyList(); onDone() }, kind = Kind.Ghost) },
    ) {
        Text("以下设置还没有完成，可能导致：")
        unfinished.forEach { (_, consequence) -> Consequence(consequence) }
        Text("之后可以在“权限”页面继续设置。", color = c.muted, fontSize = 12.sp)
    }

    val greeting by produceState("") { value = withContext(Dispatchers.IO) { TaskBridge.greeting(ctx) } }
    if (greeting.isNotEmpty()) Fireworks(ready = !brandHidden, Modifier.fillMaxSize().zIndex(1f))
    Column(Modifier.fillMaxSize().systemBarsPadding().padding(horizontal = Dimens.pad).padding(top = 10.dp, bottom = Dimens.pad)) {
        // Same rhythm as the desktop guide card: brand · divider · steps · page.
        Box(Modifier.fillMaxWidth()) {
            BrandRow(brandHidden)
            if (greeting.isNotEmpty()) Row(Modifier.align(Alignment.CenterEnd).clip(CircleShape).background(c.accent).padding(horizontal = 12.dp, vertical = 6.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                Icon(Icons.Filled.AutoAwesome, null, Modifier.size(14.dp), tint = c.accentText)
                Text(greeting, color = c.accentText, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            }
        }
        Spacer(Modifier.height(14.dp))
        Box(Modifier.fillMaxWidth().height(1.dp).background(c.border))
        Spacer(Modifier.height(18.dp))
        StepIndicator(pages.size, pos)
        Spacer(Modifier.height(20.dp))
        PageSwitch(step, { pages.indexOf(it) }) { s ->
            PageHeader(titles.getValue(s), (if (newOnly) "有新内容" else "开始引导") + " · 第 ${pages.indexOf(s) + 1} / ${pages.size} 步")
        }
        Spacer(Modifier.height(Dimens.gap))
        PageSwitch(step, { pages.indexOf(it) }, Modifier.weight(1f).fillMaxWidth()) { s ->
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(Dimens.gapCards)) {
                when (s) {
                    Guide.DISCLAIMER_PAGE -> {
                        Text("Lumi 课光 帮你自动完成超星里的视频、章节检测和作业。先读一遍下面的声明并完整填写一遍，再选外观、填账号、选答题来源、完成权限设置，就可以开始了。",
                            color = c.muted, fontSize = 13.sp)
                        XCard(Modifier.fillMaxWidth()) {
                            SelectionContainer { Text(DISCLAIMER, color = c.text, fontSize = 13.sp, lineHeight = 20.sp) }
                        }
                        Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                                Text("请在下面完整输入一遍上面的声明（空格和换行不计），也可以一键填写：", Modifier.weight(1f), color = c.muted, fontSize = 12.sp)
                                XButton("一键填写", { typed = DISCLAIMER }, enabled = !canNext)
                            }
                            val done = normalize(typed).length
                            OutlinedTextField(value = typed, onValueChange = { typed = it },
                                modifier = Modifier.fillMaxWidth().heightIn(min = 120.dp), shape = RoundedCornerShape(Dimens.radius),
                                placeholder = { Text("在这里输入免责声明全文") }, colors = fieldColors())
                            XProgress(done.toFloat() / target.length, color = if (canNext) c.success else c.accent)
                            Text("$done / ${target.length}", color = c.muted, fontSize = 12.sp)
                        }
                    }
                    Guide.ACCOUNT_PAGE -> RowsCard("超星账号", "课程可以在“课程任务”页“识别课程”后选择，或开始运行时再选", sectionIcon("account")) {
                        BasicFields(listOf("common.use_cookies", "common.username", "common.password"))
                        if (SettingsModel.values["common.use_cookies"] == "true") {
                            RowDivider()
                            Cell { Text("请在“设置 → 账号”里导入 cookies.txt。", color = c.warning, fontSize = 12.sp) }
                        }
                    }
                    Guide.AUTO_PAGE -> {
                        XCard(Modifier.fillMaxWidth(), title = "总是自动完成") {
                            Text("• 视频（含音频）：按 1 倍速完整观看，平台确认后完成", color = c.text, fontSize = 14.sp)
                            Text("• 章节检测：用下一步设置的题库或 AI 查答案，达到覆盖率时提交", color = c.text, fontSize = 14.sp)
                        }
                        // the page's header says 自动完成 already
                        SettingsModel.group("auto")?.let { SettingsGroupCards(it, titled = false, appearDelay = 60) }
                        Text("作业会用答题来源自动作答，打开“作业自动提交”时直接提交；随堂练习只在上课时开放几分钟，需要你自己完成，发现后会提醒。之后可以在“设置 → 自动完成”里修改。",
                            color = c.muted, fontSize = 12.sp)
                    }
                    Guide.SOURCE_PAGE -> {
                        // the page's header says 答题来源 already
                        SettingsModel.group("tiku")?.let { SettingsGroupCards(it, titled = false) }
                        SettingsModel.group("answer")?.let { SettingsGroupCards(it, appearDelay = 60) }
                        if (problem.isNotEmpty()) Consequence(problem)
                        if (!newOnly) {
                            // What used to be two pages of their own: both have defaults, shown to look over.
                            SettingsModel.group("auto")?.let { SettingsGroupCards(it, appearDelay = 120) }
                            RowsCard("匿名统计", "默认开启，只有数字，不含账号、课程、题目和日志", sectionIcon("data")) {
                                SwitchRow("发送匿名统计", "之后可以在“设置 → 数据与隐私”里随时关闭",
                                    SettingsModel.values["common.telemetry"] != "false") {
                                    SettingsModel.values["common.telemetry"] = if (it) "true" else "false"
                                }
                            }
                        }
                    }
                    Guide.TELEMETRY_PAGE -> {
                        // the page's header says 匿名统计 already
                        RowsCard(subtitle = "默认开启，可以现在就关掉") {
                            Cell {
                                Text("为了知道哪些功能容易出问题、该先修什么，Lumi 课光 会统计匿名的使用数据。之后也能在“设置 → 数据与隐私”里随时更改。",
                                    color = c.muted, fontSize = 13.sp)
                                Text("只统计数字：各类任务成功 / 失败的次数和耗时、验证码和网络错误的次数、启动时间和内存占用、版本和系统版本；程序出错时再加上错误类型和出错的代码位置。", color = c.text, fontSize = 13.sp)
                                Text("不收集账号、密码、cookies、课程和题目内容、答案、AI 对话、文件和日志。", color = c.text, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                            }
                            RowDivider()
                            SwitchRow("发送匿名统计", "关闭后立即停止，并删除本机还没发送的数据",
                                SettingsModel.values["common.telemetry"] != "false") {
                                SettingsModel.values["common.telemetry"] = if (it) "true" else "false"   // saved by 下一步 / 完成
                            }
                        }
                    }
                    // The same four as the desktop's NewsPage, LookPage, AnswersPage and ScreenReadPage.
                    Guide.NEWS_PAGE -> {
                        Text("换了新外观，答题更准，还能读屏幕上的题。接下来几步可以直接设置。", color = c.muted, fontSize = 13.sp)
                        GuidePicture { LookPicture(3.2.dp, c, glass = 2) }
                        RowsCard {
                            Options {
                                NewRow(Icons.Filled.AutoAwesome, "全新外观", "新图标、新卡片和更连贯的动画。默认深色，也有浅色、纯黑和自选的主题颜色；以前选过的不变")
                                NewRow(Icons.Filled.BlurOn, "底部悬浮导航栏", "“运行”改名“课程任务”。导航栏能换成液态玻璃，按住可以拖着换页")
                                NewRow(Icons.Filled.Hub, "模型可以多选", "同一个服务商也能添加几个模型，选满 3 个就可以启用多 AI 审题")
                                NewRow(Icons.Filled.Quiz, "屏幕读题", "随堂练习、课堂活动和考试，自动读题、作答、填写。默认关闭")
                            }
                        }
                        XCard(Modifier.fillMaxWidth(), title = "其他改进", appearDelay = 60) {
                            Text("· 填空题逐空提交，不再存成空白；选择题对答案更准。\n· 章节检测遇到验证码、已截止或次数用完时不再反复提交，会提醒你处理，其他章节照常进行。\n· 任务通知展开后能看到完整的课程、章节和文件名。\n· 视频按 1 倍速看完，去掉已经失效的倍速；应用被系统冻结的时间不再算成观看时长。",
                                color = c.text, fontSize = 13.sp, lineHeight = 20.sp)
                        }
                    }
                    Guide.LOOK_PAGE -> {
                        Text("点一下马上生效，之后也能在“设置 → 外观与动画”里修改。", color = c.muted, fontSize = 13.sp)
                        GuidePicture { LookPicture(3.2.dp, c) }
                        LookCards()
                    }
                    Guide.ANSWERS_PAGE -> {
                        Text("之后也能在“设置 → 答题来源”里修改。", color = c.muted, fontSize = 13.sp)
                        GuidePicture { ModelsPicture() }
                        // the settings only show while AI answers questions (their `show` rule)
                        val review = listOf("tiku.ai_review")
                        val ai = shownFields(review).isNotEmpty()
                        if (ai) RowsCard("答题模式") { ModeCards(pickable = true) }
                        RowsCard("多个模型一起审题", appearDelay = 60) {
                            NumberedSteps("在模型列表里点“添加”，选满 3 个", "两个分别作答，不一致请第三个裁决", "仍没有多数就算没查到，不靠猜提交")
                            if (ai) {
                                RowDivider()
                                FieldsById(review)
                            }
                        }
                        val n = aiServiceCount()
                        Text(when {
                            !ai -> "你目前没有使用 AI 答题，可以在“设置 → 答题来源”里开启。"
                            n >= 3 -> "已添加 $n 个模型：可以审题，也能裁决。"
                            n == 2 -> "已添加 2 个模型：可以审题；再添加一个才能裁决答案不同的题。"
                            else -> "现在只有 1 个模型：先到“设置 → 答题来源”的模型列表里多添加几个。"
                        }, color = c.muted, fontSize = 13.sp)
                    }
                    Guide.SCREEN_PAGE -> {
                        val resumed = rememberResumeTick()
                        Text("随堂练习、课堂活动和考试，也能帮你读题、作答、填写。", color = c.muted, fontSize = 13.sp)
                        GuidePicture { ReadPicture() }
                        RowsCard {
                            NumberedSteps("打开题目页面", "点屏幕边上的“读题”按钮，之后遇到新题自己读", "读题、查答案、填写，悬浮窗里一次看一题")
                            RowDivider()
                            FieldsById(listOf("screen.enabled"))
                        }
                        AnimatedVisibility(SettingsModel.values["screen.enabled"] == "true") {
                            ScreenServiceCard(remember(resumed) { ScreenReadService.isOn(ctx) })
                        }
                        Text("· 每题都填上、查到答案的题够多才自动交卷，交卷前倒数 5 秒，随时可以停止。\n· 答案来自“答题来源”里的题库或 AI。设置了防截屏的页面不会读取。\n· 也可以之后在“设置 → 屏幕读题”里打开。",
                            color = c.muted, fontSize = 13.sp, lineHeight = 20.sp)
                    }
                    else -> {
                        // Honest expectations before the first run (same notice on the desktop).
                        Box(Modifier.fillMaxWidth().clip(RoundedCornerShape(Dimens.radius)).background(c.warningSoft)
                            .padding(horizontal = 12.dp, vertical = 10.dp)) {
                            Text("自动化不能保证 100% 成功：视频可能因验证码、网络或平台规则中断，章节检测和作业可能答错；随堂练习、阅读、问卷、讨论等内容需要你手动完成。" +
                                if (RunState.pushConfigured()) "" else
                                    "\n还没有可用的通知：建议允许通知（下方第 1 项），或在“设置 → 通知推送”配置推送服务，任务出错或需要手动处理时能及时知道，以免浪费时间。",
                                color = c.warning, fontSize = 13.sp)
                        }
                        KeepAliveContent()
                    }
                }
            }
        }
        Spacer(Modifier.height(14.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            if (pos > 0) XButton("上一步", { pos-- })
            Spacer(Modifier.weight(1f))
            // What is new can be skipped at once (a changed disclaimer still has to be written out).
            if (newOnly && step != Guide.DISCLAIMER_PAGE) XButton("跳过", { onDone() }, kind = Kind.Ghost)
            else if (step == Guide.ACCOUNT_PAGE || step == Guide.SOURCE_PAGE) XButton("稍后配置", { next() }, kind = Kind.Ghost)
            XButton(when {
                pos < pages.lastIndex -> "下一步"
                newOnly -> "完成"
                else -> "开始使用"
            }, { next() }, kind = Kind.Primary, enabled = canNext)
        }
    }
}

// ---------------------------------------------------------------- the pictures of the guide's pages (desktop onboarding.slint)

/** In the middle, over the cards of its page. */
@Composable
private fun GuidePicture(content: @Composable () -> Unit) =
    Box(Modifier.fillMaxWidth().padding(vertical = 6.dp).clearAndSetSemantics { }, contentAlignment = Alignment.Center) { content() }

/** 多 AI 审题: three models answer, two agree. */
@Composable
private fun ModelsPicture() {
    val c = X.colors
    val shape = RoundedCornerShape(Dimens.radius)
    Column(Modifier.width(216.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf("B", "B", "C").forEach { a ->
                val agreed = a == "B"
                Column(Modifier.weight(1f).clip(shape).background(c.surface).border(1.dp, if (agreed) c.accent else c.border, shape).padding(vertical = 12.dp),
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Icon(Icons.Filled.AutoAwesome, null, Modifier.size(16.dp), tint = c.muted)
                    Text(a, color = if (agreed) c.text else c.muted, fontSize = 17.sp, fontWeight = FontWeight.Bold)
                }
            }
        }
        Box(Modifier.fillMaxWidth().clip(CircleShape).background(c.accent).padding(vertical = 9.dp), contentAlignment = Alignment.Center) {
            Text("两个一致，采用 B", color = c.accentText, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
        }
    }
}

/** The reading window in small: one question, its options, what is going on. */
@Composable
private fun ReadPicture() {
    val c = X.colors
    val shape = RoundedCornerShape(18.dp)
    @Composable
    fun RowScope.bar(color: Color, height: Dp) = Box(Modifier.weight(1f).height(height).clip(CircleShape).background(color))
    Column(Modifier.width(216.dp).clip(shape).background(c.surface).border(1.dp, c.border, shape).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            repeat(5) { i -> bar(if (i < 2) c.success else if (i == 2) c.accent else c.borderStrong, 4.dp) }
        }
        Row { bar(c.borderStrong, 6.dp) }
        Row { bar(c.borderStrong, 6.dp); Spacer(Modifier.width(60.dp)) }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            listOf("A", "B", "C", "D").forEach { o ->
                val picked = o == "B"
                Box(Modifier.size(32.dp).clip(CircleShape).background(if (picked) c.accent else c.surfaceAlt), contentAlignment = Alignment.Center) {
                    Text(o, color = if (picked) c.accentText else c.muted, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }
        Text("正在答题 · 第 3 题", color = c.muted, fontSize = 11.sp)
    }
}

// ---------------------------------------------------------------- 答题模式, and the rows of what is new

private data class Mode(val key: String, val name: String, val line: String, val cost: Int, val costText: String)

private val MODES = listOf(
    Mode("economy", "经济", "一次问 10 题，只要答案，最省", 1, "费用 ×1"),
    Mode("balanced", "均衡", "一次问 5 题，每题先写一句依据", 2, "约 ×1.5"),
    Mode("quality", "质量", "一次问 3 题，写清依据并复核，最准", 3, "约 ×2.2"),
)

/** The three answer modes as cards (the guide after updating and 设置 → 答题来源); [pickable]: tapping one sets `tiku.ai_mode`. */
@Composable
internal fun ModeCards(pickable: Boolean) {
    val c = X.colors
    val shape = RoundedCornerShape(Dimens.radius)
    val current = SettingsModel.values["tiku.ai_mode"]?.trim()?.lowercase()
        .takeIf { it in MODES.map { m -> m.key } } ?: "balanced"
    Column(Modifier.fillMaxWidth().padding(horizontal = Dimens.pad, vertical = 12.dp).selectableGroup(),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        MODES.forEach { m ->
            val on = pickable && m.key == current
            Row(
                Modifier.fillMaxWidth().clip(shape).background(c.surfaceAlt)
                    .border(if (on) 2.dp else 1.dp, if (on) c.accent else c.borderStrong, shape)
                    .then(if (pickable) Modifier.selectable(on, role = Role.RadioButton) { SettingsModel.values["tiku.ai_mode"] = m.key }
                        else Modifier.semantics(mergeDescendants = true) { })
                    .padding(horizontal = 14.dp, vertical = 12.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(m.name, color = c.text, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
                        if (m.key == "balanced") Badge("推荐", c.accent, c.accentSoft)
                    }
                    Text(m.line, color = c.muted, fontSize = 13.sp)
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        repeat(3) { i -> Box(Modifier.size(8.dp).clip(CircleShape).background(if (i < m.cost) c.accent else c.borderStrong)) }
                        Text(m.costText, Modifier.padding(start = 2.dp), color = c.muted, fontSize = 12.sp)
                    }
                }
                if (pickable) Box(Modifier.size(18.dp).border(if (on) 5.dp else 1.5.dp, if (on) c.accent else c.borderStrong, CircleShape))
            }
        }
    }
}

/** One thing that is new, on the update pages. */
@Composable
private fun NewRow(icon: ImageVector, title: String, text: String) = OptionRow(title, false, null, text, picture = {
    val c = X.colors
    Box(Modifier.size(34.dp).clip(RoundedCornerShape(9.dp)).background(c.accentSoft), contentAlignment = Alignment.Center) {
        Icon(icon, null, Modifier.size(18.dp), tint = c.accent)
    }
})

/** What happens one after the other, as numbered rows of a card. */
@Composable
private fun NumberedSteps(vararg steps: String) {
    val c = X.colors
    steps.forEachIndexed { i, text ->
        if (i > 0) RowDivider(start = 50.dp)
        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).padding(horizontal = Dimens.pad, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(Modifier.size(22.dp).clip(CircleShape).background(c.accent), contentAlignment = Alignment.Center) {
                Text("${i + 1}", color = c.accentText, fontSize = 12.sp, fontWeight = FontWeight.Bold)
            }
            Text(text, color = c.text, fontSize = 14.sp)
        }
    }
}
