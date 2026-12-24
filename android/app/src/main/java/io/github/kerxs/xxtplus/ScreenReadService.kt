package io.github.kerxs.xxtplus

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.annotation.SuppressLint
import android.content.Context
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.util.Base64
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.compose.ui.graphics.toArgb
import java.io.ByteArrayOutputStream
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.math.abs
import org.json.JSONArray
import org.json.JSONObject

/**
 * 屏幕读题 on the phone. Only active after the user turns the service on in the system's
 * accessibility settings and 屏幕读题 on in Lumi; then a small floating button sits at the edge
 * of the screen. One tap reads the app in front once (its accessibility tree: 超星 and web pages
 * in a browser both expose one), and the task core (screenread.rs) answers, fills and — when
 * the settings allow and every answer is confirmed — submits. Nothing is read in the background.
 *
 * Screens that forbid capture (FLAG_SECURE) are left alone: "这个页面不允许读取".
 * The service does not listen to events (the config has no event types); it only acts on taps.
 */
class ScreenReadService : AccessibilityService() {
    private val main = Handler(Looper.getMainLooper())
    private var bubble: TextView? = null
    private var panel: FrameLayout? = null
    private var panelBody: LinearLayout? = null
    private var panelTitle: TextView? = null
    private var panelMessage: TextView? = null
    private var rereadButton: Button? = null
    // what the panel says, to say it again in another look
    private var said = JSONObject()
    private var items = JSONArray()
    @Volatile private var busy = false

    override fun onServiceConnected() {
        instance = this
        UiPrefs.load(this)  // the system may start the app only for this service
        refresh(this)
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {}
    override fun onInterrupt() {}

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        dress()
    }

    override fun onDestroy() {
        instance = null
        removeViews()
        super.onDestroy()
    }

    private fun wm() = getSystemService(WINDOW_SERVICE) as WindowManager

    /** The app's own look (设置 → 外观与动画), which may follow the system. */
    private fun colors() = UiPrefs.look(UiPrefs.isDark(
        (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES))

    /** The button and the panel in the look of now. */
    private fun dress() {
        bubble?.let { paint(it) }
        panel?.let { it.removeAllViews(); it.addView(panelContent()); draw() }
    }

    private fun paint(v: TextView) {
        val c = colors()
        v.setTextColor(c.accentText.toArgb())
        v.background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(c.accent.toArgb()) }
    }

    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()

    private fun removeViews() {
        for (v in listOf(bubble, panel)) v?.let { runCatching { wm().removeView(it) } }
        bubble = null
        panel = null
    }

    /** Show the button when 屏幕读题 is on in Lumi's settings, remove it when off. */
    private fun showBubble(on: Boolean) {
        if (!on) {
            removeViews()
            return
        }
        if (bubble != null) return
        val size = dp(48)
        val v = TextView(this).apply {
            text = "读题"
            textSize = 13f
            gravity = Gravity.CENTER
            paint(this)
            elevation = dp(6).toFloat()
            contentDescription = "Lumi 课光 屏幕读题"
        }
        val lp = WindowManager.LayoutParams(size, size, WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.TRANSLUCENT).apply {
            gravity = Gravity.TOP or Gravity.END
            x = dp(8)
            y = resources.displayMetrics.heightPixels / 3
        }
        dragOrTap(v, lp) { read() }
        wm().addView(v, lp)
        bubble = v
    }

    @SuppressLint("ClickableViewAccessibility")
    private fun dragOrTap(v: View, lp: WindowManager.LayoutParams, tap: () -> Unit) {
        var downX = 0f
        var downY = 0f
        var startY = 0
        var moved = false
        v.setOnTouchListener { _, e ->
            when (e.action) {
                MotionEvent.ACTION_DOWN -> { downX = e.rawX; downY = e.rawY; startY = lp.y; moved = false }
                MotionEvent.ACTION_MOVE -> {
                    if (abs(e.rawY - downY) > dp(6) || abs(e.rawX - downX) > dp(6)) moved = true
                    if (moved) { lp.y = (startY + (e.rawY - downY)).toInt().coerceAtLeast(0); wm().updateViewLayout(v, lp) }
                }
                MotionEvent.ACTION_UP -> if (!moved) tap()
            }
            true
        }
    }

    private fun showPanel() {
        if (panel != null) { panel?.visibility = View.VISIBLE; return }
        val frame = FrameLayout(this).apply { addView(panelContent()); setPadding(dp(10), 0, dp(10), dp(10)) }
        val lp = WindowManager.LayoutParams(WindowManager.LayoutParams.MATCH_PARENT, (resources.displayMetrics.heightPixels * 0.42).toInt(),
            WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY, WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE,
            PixelFormat.TRANSLUCENT).apply { gravity = Gravity.BOTTOM }
        wm().addView(frame, lp)
        panel = frame
    }

    /** The panel as the app's dialogs look: 22 radius, pill buttons, and rows without a border on it. */
    private fun panelContent(): View {
        val c = colors()
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(16), dp(16), dp(12))
            background = GradientDrawable().apply {
                cornerRadius = dp(22).toFloat(); setColor(c.bg.toArgb()); setStroke(dp(1), c.border.toArgb())
            }
            elevation = dp(8).toFloat()
        }
        panelTitle = TextView(this).apply { textSize = 16f; setTextColor(c.text.toArgb()); paint.isFakeBoldText = true; text = "屏幕读题" }
        panelMessage = TextView(this).apply { textSize = 13f; setTextColor(c.muted.toArgb()); setPadding(0, dp(4), 0, dp(8)) }
        panelBody = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val scroll = ScrollView(this).apply { addView(panelBody) }
        val buttons = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.END; setPadding(0, dp(8), 0, 0) }
        fun button(label: String, primary: Boolean, onClick: () -> Unit) = Button(this).apply {
            text = label
            isAllCaps = false
            stateListAnimator = null
            setPadding(dp(18), 0, dp(18), 0)
            setTextColor((if (primary) c.accentText else c.text).toArgb())
            background = GradientDrawable().apply { cornerRadius = dp(22).toFloat(); setColor((if (primary) c.accent else c.fill).toArgb()) }
            setOnClickListener { onClick() }
        }
        rereadButton = button("重新读取", false) { read() }.apply { isEnabled = !busy }
        buttons.addView(rereadButton, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, dp(44)).apply { marginEnd = dp(8) })
        buttons.addView(button("关闭", true) { panel?.visibility = View.GONE }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, dp(44)))
        root.addView(panelTitle)
        root.addView(panelMessage)
        root.addView(scroll, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f))
        root.addView(buttons)
        return root
    }

    /** One panel update from the core: {"phase", "message", "items": [{no, title, answer, source, state}]}. */
    private fun render(json: String) = main.post {
        said = runCatching { JSONObject(json) }.getOrNull() ?: return@post
        said.optJSONArray("items")?.let { items = it }
        draw()
    }

    private fun draw() {
        val c = colors()
        val phase = said.optString("phase")
        if (phase.isEmpty()) return
        panelTitle?.text = "屏幕读题 · " + when (phase) {
            "submitted" -> "已交卷"; "not_submitted" -> "未交卷"; "error" -> "出错"
            "filled" -> if (busy) "正在填写" else "已填写"; "answering" -> "正在作答"; else -> "正在读取"
        }
        panelMessage?.text = said.optString("message")
        panelMessage?.setTextColor(when (phase) { "error" -> c.danger; "not_submitted" -> c.warning; else -> c.muted }.toArgb())
        val body = panelBody ?: return
        body.removeAllViews()
        for (i in 0 until items.length()) {
            val it = items.getJSONObject(i)
            val state = it.optString("state")
            val answer = it.optString("answer")
            val source = when (it.optString("source")) { "ai" -> "AI"; "tiku" -> "题库"; "review" -> "多 AI"; else -> "" }
            val mark = when (state) { "filled" -> " · 已填"; "failed" -> " · 没填上"; "unconfirmed" -> " · 已点（未确认）"; "unsure" -> " · 请自己作答"; else -> "" }
            body.addView(TextView(this).apply {
                textSize = 13f
                setTextColor(c.text.toArgb())
                setPadding(dp(12), dp(8), dp(12), dp(8))
                text = "${it.optInt("no")}. ${it.optString("title")}\n" +
                    (if (answer.isEmpty()) "没查到答案" else "答案：$answer") + "   $source$mark"
                background = GradientDrawable().apply {
                    cornerRadius = dp(12).toFloat()
                    setColor(when (state) { "failed" -> c.dangerSoft; "unsure" -> c.warningSoft; else -> c.surface }.toArgb())
                }
            }, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { bottomMargin = dp(6) })
        }
    }

    private fun read() {
        if (busy) return
        busy = true
        showPanel()
        rereadButton?.isEnabled = false
        items = JSONArray()
        render(JSONObject().put("phase", "reading").put("message", "正在读取页面…").toString())
        thread(name = "screen-read") {
            val result = runCatching { TaskBridge.screenRun(this, Reader()) }.getOrElse { JSONObject().put("error", it.message ?: "出错了").toString() }
            busy = false
            val err = runCatching { JSONObject(result).optString("error") }.getOrDefault("")
            main.post { rereadButton?.isEnabled = true }
            if (err.isNotEmpty()) render(JSONObject().put("phase", "error").put("message", err).toString())
        }
    }

    /** What the core calls back (jni_exports.rs KotlinScreen), on the reading thread. */
    inner class Reader {
        private val nodes = ArrayList<AccessibilityNodeInfo>()
        private var lastShot: String = ""

        /** The app window in front (not this service's own button and panel). */
        private fun target(): AccessibilityNodeInfo? {
            val app = windows.filter { it.type == AccessibilityWindowInfo.TYPE_APPLICATION }
            val w = app.firstOrNull { it.isActive } ?: app.firstOrNull { it.isFocused } ?: app.firstOrNull()
            return w?.root ?: rootInActiveWindow?.takeIf { it.packageName != packageName }
        }

        fun snapshot(): String {
            // A window that forbids capture is not read either (the screenshot tells us).
            if (Build.VERSION.SDK_INT >= 30) {
                val shot = takeShot()
                if (shot == SECURE) return "!这个页面不允许读取（页面设置了防截屏）"
                lastShot = shot
            }
            val root = target() ?: return "!读不到屏幕。请先打开题目页面，再点读题按钮"
            nodes.clear()
            val out = JSONArray()
            walk(root, out, 0)
            val r = Rect().also { root.getBoundsInScreen(it) }
            return JSONObject().put("nodes", out).put("area", JSONArray(listOf(r.left, r.top, r.width(), r.height()))).put("secure", false).toString()
        }

        private fun walk(n: AccessibilityNodeInfo, out: JSONArray, depth: Int) {
            if (depth > 80 || out.length() > 6000 || !n.isVisibleToUser) return
            val cls = n.className?.toString() ?: ""
            val role = when {
                cls.endsWith("RadioButton") -> "radio"
                cls.endsWith("CheckBox") || (n.isCheckable && !cls.endsWith("Switch")) -> "checkbox"
                cls.endsWith("EditText") || n.isEditable -> "edit"
                cls.endsWith("Button") -> "button"
                cls.endsWith("Image") || cls.endsWith("ImageView") -> "image"
                n.childCount == 0 -> "text"
                n.isClickable && !n.text.isNullOrBlank() -> "button"
                else -> ""
            }
            val text = (n.text ?: n.contentDescription)?.toString()?.trim() ?: ""
            if (role.isNotEmpty() && (text.isNotEmpty() || role != "text")) {
                val r = Rect().also { n.getBoundsInScreen(it) }
                val o = JSONObject().put("id", nodes.size.toString()).put("role", role)
                    .put("text", if (role == "edit") (n.hintText?.toString() ?: "") else text)
                    .put("rect", JSONArray(listOf(r.left, r.top, r.width(), r.height())))
                    .put("enabled", n.isEnabled)
                if (role == "radio" || role == "checkbox") o.put("checked", n.isChecked)
                if (role == "edit") o.put("value", n.text?.toString() ?: "")
                nodes.add(n)
                out.put(o)
                // a radio's or a button's label is in its own text; its children repeat it
                if (role != "text" && text.isNotEmpty()) return
            }
            for (i in 0 until n.childCount) n.getChild(i)?.let { walk(it, out, depth + 1) }
        }

        fun act(json: String): String {
            val a = runCatching { JSONObject(json) }.getOrNull() ?: return "操作格式不对"
            return when (a.optString("do")) {
                "click" -> {
                    val n = node(a.optString("node")) ?: return "页面已经变了，请重新读取"
                    click(n)
                }
                "set_text" -> {
                    val n = node(a.optString("node")) ?: return "页面已经变了，请重新读取"
                    val args = Bundle().apply { putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, a.optString("text")) }
                    if (n.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, args)) "" else "这个输入框写不进去"
                }
                "click_at" -> tap(a.optDouble("x").toFloat(), a.optDouble("y").toFloat())
                else -> "不认识的操作"
            }
        }

        /**
         * The node's own click first. A web page's radio button or check box may take the action
         * and not change (and its clickable parent is the whole page): when the state did not
         * flip, tap it like a finger would.
         */
        private fun click(n: AccessibilityNodeInfo): String {
            val checkable = n.isCheckable
            val before = n.isChecked
            if (n.performAction(AccessibilityNodeInfo.ACTION_CLICK)) {
                if (!checkable) return ""
                repeat(6) {
                    Thread.sleep(150)
                    n.refresh()
                    if (n.isChecked != before) return ""
                }
            }
            val r = Rect().also { n.getBoundsInScreen(it) }
            if (r.isEmpty) return "这个选项点不到"
            return tap(r.exactCenterX(), r.exactCenterY())
        }

        private fun node(id: String) = id.toIntOrNull()?.let { nodes.getOrNull(it) }?.also { it.refresh() }

        private fun tap(x: Float, y: Float): String {
            val path = Path().apply { moveTo(x, y) }
            val g = GestureDescription.Builder().addStroke(GestureDescription.StrokeDescription(path, 0, 60)).build()
            val done = CountDownLatch(1)
            var ok = false
            main.post {
                // the panel would take the tap: out of the way while tapping
                panel?.visibility = View.GONE
                val sent = dispatchGesture(g, object : GestureResultCallback() {
                    override fun onCompleted(d: GestureDescription?) { ok = true; main.post { panel?.visibility = View.VISIBLE }; done.countDown() }
                    override fun onCancelled(d: GestureDescription?) { main.post { panel?.visibility = View.VISIBLE }; done.countDown() }
                }, null)
                if (!sent) { panel?.visibility = View.VISIBLE; done.countDown() }
            }
            done.await(3, TimeUnit.SECONDS)
            return if (ok) "" else "点击被系统拦截"
        }

        fun screenshot(): String = lastShot.takeIf { it.startsWith("data:") } ?: ""

        fun report(json: String) { render(json) }

        /** The screen as a PNG data URL; SECURE for a window that forbids capture; "" otherwise. */
        private fun takeShot(): String {
            if (Build.VERSION.SDK_INT < 30) return ""
            val done = CountDownLatch(1)
            var result = ""
            takeScreenshot(android.view.Display.DEFAULT_DISPLAY, mainExecutor, object : TakeScreenshotCallback {
                override fun onSuccess(s: ScreenshotResult) {
                    result = runCatching {
                        val hw = Bitmap.wrapHardwareBuffer(s.hardwareBuffer, s.colorSpace)
                        val bmp = hw?.copy(Bitmap.Config.ARGB_8888, false)
                        s.hardwareBuffer.close()
                        val bytes = ByteArrayOutputStream().also { bmp?.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
                        if (bytes.isEmpty()) "" else "data:image/png;base64," + Base64.encodeToString(bytes, Base64.NO_WRAP)
                    }.getOrDefault("")
                    done.countDown()
                }
                override fun onFailure(code: Int) {
                    result = if (code == ERROR_TAKE_SCREENSHOT_SECURE_WINDOW) SECURE else ""
                    done.countDown()
                }
            })
            done.await(5, TimeUnit.SECONDS)
            return result
        }
    }

    companion object {
        private const val SECURE = "secure"
        /** The running service (tests reach its [Reader] through it). */
        @Volatile var instance: ScreenReadService? = null
            private set

        /** Whether the user turned the service on in the system's accessibility settings. */
        fun isOn(ctx: Context): Boolean {
            val list = Settings.Secure.getString(ctx.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES) ?: return false
            return list.split(':').any { it.endsWith("/" + ScreenReadService::class.java.name) || it.endsWith("/.ScreenReadService") }
        }

        /** After the app's look changed: the button and the panel follow. */
        fun restyle() { instance?.let { s -> s.main.post { s.dress() } } }

        /** After settings change: show or hide the floating button. */
        fun refresh(ctx: Context) {
            val s = instance ?: return
            thread(name = "screen-read-settings") {
                val on = runCatching { JSONObject(TaskBridge.loadSettings(ctx)).opt("screen.enabled")?.toString() == "true" }
                    .getOrDefault(false)
                s.main.post { s.showBubble(on) }
            }
        }
    }
}
