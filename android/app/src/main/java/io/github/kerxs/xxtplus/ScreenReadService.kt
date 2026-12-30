package io.github.kerxs.xxtplus

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.Rect
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import android.util.Base64
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import androidx.core.graphics.scale
import java.io.ByteArrayOutputStream
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import org.json.JSONArray
import org.json.JSONObject

/**
 * 屏幕读题 on the phone. Only active after the user turns the service on in the system's
 * accessibility settings and 屏幕读题 on in Lumi; then a small floating button sits at the edge
 * of the screen. One tap reads the app in front once (its accessibility tree: 超星 and web pages
 * in a browser both expose one), and the task core (screenread.rs) answers, fills, turns the page and —
 * when the settings allow and every answer is confirmed — submits. Nothing is read in the background.
 * What it shows is in ScreenPanel.kt.
 *
 * Screens that forbid capture (FLAG_SECURE) are left alone: "这个页面不允许读取".
 * The service does not listen to events (the config has no event types); it only acts on taps.
 */
class ScreenReadService : AccessibilityService() {
    /** A window of ours over the page. */
    private class Shown(val overlay: Overlay, val lp: WindowManager.LayoutParams)

    private val main = Handler(Looper.getMainLooper())
    private var button: Shown? = null
    private var panel: Shown? = null
    private val state = ReadState()
    @Volatile private var stop = false

    override fun onServiceConnected() {
        instance = this
        UiPrefs.load(this)  // the system may start the app only for this service
        refresh(this)
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {}
    override fun onInterrupt() {}

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        // turned: the button back to its edge, the panel to its height
        button?.let { toEdge(it, false) }
        panel?.let { it.lp.height = panelHeight(); place(it) }
    }

    override fun onDestroy() {
        instance = null
        stop = true
        showButton(false)
        super.onDestroy()
    }

    private fun wm() = getSystemService(WINDOW_SERVICE) as WindowManager
    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private val screenW get() = resources.displayMetrics.widthPixels
    private val screenH get() = resources.displayMetrics.heightPixels

    private fun place(s: Shown) { runCatching { wm().updateViewLayout(s.overlay.view, s.lp) } }

    private fun params(w: Int, h: Int) = WindowManager.LayoutParams(w, h, WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
        WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS or
            WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED, PixelFormat.TRANSLUCENT)

    private fun close(s: Shown?) {
        s ?: return
        runCatching { wm().removeView(s.overlay.view) }
        s.overlay.close()
    }

    // ---------------------------------------------------------------- the button

    /** Show the button when 屏幕读题 is on in Lumi's settings, remove it when off. */
    private fun showButton(on: Boolean) {
        if (!on) {
            close(button); button = null
            close(panel); panel = null
            return
        }
        if (button != null) return
        // with room for its shadow
        val size = dp(76)
        val lp = params(size, size).apply {
            gravity = Gravity.TOP or Gravity.START
            x = screenW - size
            y = screenH / 3
        }
        val s = Shown(Overlay(this) { ReadButton(state) }, lp)
        dragOrTap(s) { if (state.busy) showPanel() else read() }
        wm().addView(s.overlay.view, lp)
        button = s
    }

    @SuppressLint("ClickableViewAccessibility")
    private fun dragOrTap(s: Shown, tap: () -> Unit) {
        var downX = 0f
        var downY = 0f
        var startX = 0
        var startY = 0
        var moved = false
        s.overlay.view.setOnTouchListener { _, e ->
            when (e.action) {
                MotionEvent.ACTION_DOWN -> { downX = e.rawX; downY = e.rawY; startX = s.lp.x; startY = s.lp.y; moved = false }
                MotionEvent.ACTION_MOVE -> {
                    if (abs(e.rawY - downY) > dp(6) || abs(e.rawX - downX) > dp(6)) moved = true
                    if (moved) {
                        s.lp.x = (startX + (e.rawX - downX)).toInt()
                        s.lp.y = (startY + (e.rawY - downY)).toInt()
                        place(s)
                    }
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> if (moved) toEdge(s, UiPrefs.motion) else if (e.action == MotionEvent.ACTION_UP) tap()
            }
            true
        }
    }

    /** The button rests at the nearer side of the screen. */
    private fun toEdge(s: Shown, glide: Boolean) {
        val from = s.lp.x
        val to = if (from + s.lp.width / 2 < screenW / 2) 0 else screenW - s.lp.width
        s.lp.y = s.lp.y.coerceIn(dp(24), max(dp(24), screenH - s.lp.height - dp(24)))
        if (!glide || from == to) { s.lp.x = to; place(s); return }
        ValueAnimator.ofInt(from, to).apply {
            duration = 240
            interpolator = android.view.animation.PathInterpolator(0.22f, 1f, 0.36f, 1f)
            addUpdateListener { s.lp.x = it.animatedValue as Int; place(s) }
            start()
        }
    }

    // ---------------------------------------------------------------- the panel

    private fun panelHeight() = if (state.small) dp(82) else min(max((screenH * 0.48).toInt(), dp(380)), screenH - dp(80))

    private fun showPanel() {
        if (panel != null) return
        val lp = params(min(screenW, dp(480)), panelHeight()).apply { gravity = Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL }
        val s = Shown(Overlay(this) {
            ReadPanel(state, onRead = ::read, onStop = { stop = true; state.stopping = true },
                onClose = { close(panel); panel = null },
                onFold = { small -> state.small = small; panel?.let { it.lp.height = panelHeight(); place(it) } })
        }, lp)
        wm().addView(s.overlay.view, lp)
        panel = s
    }

    /** Our windows let a tap through to the page (and are not in its picture) while [what] runs. Off the main thread. */
    private fun <T> aside(hidden: Boolean, what: () -> T): T {
        fun set(on: Boolean) {
            val done = CountDownLatch(1)
            main.post {
                for (s in listOfNotNull(button, panel)) {
                    val flag = WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE
                    s.lp.flags = if (on) s.lp.flags or flag else s.lp.flags and flag.inv()
                    s.lp.alpha = if (on && hidden) 0f else 1f
                    place(s)
                }
                done.countDown()
            }
            done.await(1, TimeUnit.SECONDS)
        }
        set(true)
        Thread.sleep(50)
        return try { what() } finally { set(false) }
    }

    private fun read() {
        if (state.busy) return
        state.busy = true
        state.stopping = false
        stop = false
        state.items = listOf()
        state.phase = "reading"
        state.message = "正在读取页面…"
        showPanel()
        thread(name = "screen-read") {
            val result = runCatching { TaskBridge.screenRun(this, Reader()) }.getOrElse { JSONObject().put("error", it.message ?: "出错了").toString() }
            val err = runCatching { JSONObject(result).optString("error") }.getOrDefault("")
            main.post {
                state.busy = false
                state.stopping = false
                if (err.isNotEmpty()) { state.phase = "error"; state.message = err }
            }
        }
    }

    /** What the core calls back (jni_exports.rs KotlinScreen), on the reading thread. */
    inner class Reader {
        private val nodes = ArrayList<AccessibilityNodeInfo>()
        /** The window that was found to allow capture. */
        private var allowed = -1
        /** The last picture of the page and where it is on the screen. */
        private var shot: Bitmap? = null
        private var shotAt = Rect()
        private var shotTime = 0L
        /** [shot] was taken with the reading of the page, and nothing was done to it since: good for one look. */
        private var fresh = false
        /** There is a web page that has not given its elements yet (it makes them when first asked). */
        private var building = false

        /** The app window in front (not this service's own button and panel). */
        private fun target(): AccessibilityWindowInfo? {
            val app = windows.filter { it.type == AccessibilityWindowInfo.TYPE_APPLICATION }
            return app.firstOrNull { it.isActive } ?: app.firstOrNull { it.isFocused } ?: app.firstOrNull()
        }

        private fun root(w: AccessibilityWindowInfo?): AccessibilityNodeInfo? {
            // with its descendants in the same answer: every node asked for by itself takes a round trip
            val all = if (Build.VERSION.SDK_INT >= 33) AccessibilityNodeInfo.FLAG_PREFETCH_DESCENDANTS_HYBRID else 0
            val r = if (Build.VERSION.SDK_INT >= 33) w?.getRoot(all) else w?.root
            return r ?: rootInActiveWindow?.takeIf { it.packageName != packageName }
        }

        fun snapshot(): String {
            val w = target()
            // A window that forbids capture is not read either (the screenshot tells us).
            if (Build.VERSION.SDK_INT >= 30 && (w == null || w.id != allowed)) {
                if (!picture(w)) return "!这个页面不允许读取（页面设置了防截屏）"
                allowed = w?.id ?: -1
                fresh = true
            }
            val root = root(w) ?: return "!读不到屏幕。请先打开题目页面，再点读题按钮"
            nodes.clear()
            building = false
            val out = JSONArray()
            walk(root, out, 0, false)
            val r = Rect().also { root.getBoundsInScreen(it) }
            return JSONObject().put("nodes", out).put("area", JSONArray(listOf(r.left, r.top, r.width(), r.height()))).put("secure", false)
                .put("building", building).toString()
        }

        /** [web]: inside a web page, where also what has to be scrolled to can be read and clicked. */
        private fun walk(n: AccessibilityNodeInfo, out: JSONArray, depth: Int, web: Boolean) {
            if (depth > 80 || out.length() > 6000 || (!n.isVisibleToUser && !web)) return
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
                if (role == "edit") o.put("value", if (n.isShowingHintText) "" else n.text?.toString() ?: "")
                nodes.add(n)
                out.put(o)
                // a radio's or a button's label is in its own text, a field's words are its value; the
                // children repeat it
                if (role == "edit" || (role != "text" && text.isNotEmpty())) return
            }
            val inWeb = web || cls.endsWith("WebView")
            if (cls.endsWith("WebView") && n.childCount == 0) building = true
            for (i in 0 until n.childCount) n.getChild(i)?.let { walk(it, out, depth + 1, inWeb) }
        }

        fun act(json: String): String {
            val a = runCatching { JSONObject(json) }.getOrNull() ?: return "操作格式不对"
            fresh = false
            return when (a.optString("do")) {
                "click" -> click(node(a.optString("node")) ?: return "页面已经变了，请重新读取")
                "set_text" -> write(node(a.optString("node")) ?: return "页面已经变了，请重新读取", a.optString("text"))
                "click_at" -> tap(a.optDouble("x").toFloat(), a.optDouble("y").toFloat())
                "type_at" -> {
                    val e = tap(a.optDouble("x").toFloat(), a.optDouble("y").toFloat())
                    if (e.isNotEmpty()) return e
                    Thread.sleep(350)
                    val field = root(target())?.findFocus(AccessibilityNodeInfo.FOCUS_INPUT) ?: return "光标放不进这个输入框"
                    write(field, a.optString("text"))
                }
                else -> "不认识的操作"
            }
        }

        /**
         * The node's own click first. A web page's radio button or check box may take the action
         * and not change (and its clickable parent is the whole page): when the state did not
         * flip, tap it like a finger would. Words stand in a block that takes the click.
         */
        private fun click(n: AccessibilityNodeInfo): String {
            if (n.isCheckable) {
                val before = n.isChecked
                if (n.performAction(AccessibilityNodeInfo.ACTION_CLICK)) repeat(18) {
                    Thread.sleep(50)
                    n.refresh()
                    if (n.isChecked != before) return ""
                }
            } else {
                var at: AccessibilityNodeInfo? = n
                for (up in 0..4) {
                    val b = at ?: break
                    val r = Rect().also { b.getBoundsInScreen(it) }
                    if (up > 0 && r.width().toLong() * r.height() > screenW.toLong() * screenH / 3) break
                    if (b.isClickable && b.performAction(AccessibilityNodeInfo.ACTION_CLICK)) return ""
                    at = b.parent
                }
            }
            val r = shown(n)
            if (r.isEmpty) return "这个选项点不到"
            return tap(r.exactCenterX(), r.exactCenterY())
        }

        private fun write(n: AccessibilityNodeInfo, text: String): String {
            if (inEditor(n) && paste(n, text)) return ""
            val args = Bundle().apply { putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, text) }
            return if (n.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, args)) "" else "这个输入框写不进去"
        }

        /** A web page's editable block (an editor), not one of its fields: the browser names the role. */
        private fun inEditor(n: AccessibilityNodeInfo): Boolean {
            val role = n.extras.getCharSequence("AccessibilityNodeInfo.chromeRole")?.toString() ?: return false
            return role.isNotEmpty() && !role.contains("textField", true)
        }

        /**
         * Words set into an editable block are seen, but the page is told of an empty one, and a page that
         * keeps the answer then keeps nothing. Pasted ones arrive like the user's own. The keyboard stays
         * down meanwhile.
         */
        private fun paste(n: AccessibilityNodeInfo, text: String): Boolean {
            val keyboard = softKeyboardController
            keyboard.showMode = SHOW_MODE_HIDDEN
            try {
                if (!n.performAction(AccessibilityNodeInfo.ACTION_FOCUS) && !n.isFocused) return false
                Thread.sleep(80)
                n.refresh()
                val old = if (n.isShowingHintText) 0 else n.text?.length ?: 0
                if (old > 0) n.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, Bundle().apply {
                    putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, 0)
                    putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, old)
                })
                (getSystemService(CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("Lumi", text))
                if (!n.performAction(AccessibilityNodeInfo.ACTION_PASTE)) return false
                repeat(16) {
                    Thread.sleep(50)
                    n.refresh()
                    if (n.text?.toString()?.trim() == text.trim()) return true
                }
                return false
            } finally {
                n.performAction(AccessibilityNodeInfo.ACTION_CLEAR_FOCUS)
                keyboard.showMode = SHOW_MODE_AUTO
            }
        }

        /** Where a node is, scrolled to when it is outside the screen. */
        private fun shown(n: AccessibilityNodeInfo): Rect {
            if (!n.isVisibleToUser && n.performAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_SHOW_ON_SCREEN.id)) {
                Thread.sleep(250)
                n.refresh()
                fresh = false
            }
            return Rect().also { n.getBoundsInScreen(it) }
        }

        fun place(id: String): String {
            val r = shown(node(id) ?: return "")
            return if (r.isEmpty) "" else JSONArray(listOf(r.left, r.top, r.width(), r.height())).toString()
        }

        private fun node(id: String) = id.toIntOrNull()?.let { nodes.getOrNull(it) }?.also { it.refresh() }

        private fun tap(x: Float, y: Float): String {
            val path = Path().apply { moveTo(x, y) }
            val g = GestureDescription.Builder().addStroke(GestureDescription.StrokeDescription(path, 0, 60)).build()
            // the panel would take the tap
            return aside(false) {
                val done = CountDownLatch(1)
                var ok = false
                val sent = dispatchGesture(g, object : GestureResultCallback() {
                    override fun onCompleted(d: GestureDescription?) { ok = true; done.countDown() }
                    override fun onCancelled(d: GestureDescription?) { done.countDown() }
                }, main)
                if (sent) done.await(3, TimeUnit.SECONDS)
                if (ok) "" else "点击被系统拦截"
            }
        }

        fun stopped(): String = if (stop) "1" else ""

        /** The colours of areas of the page: "[[x, y, w, h], …]" to "[[r, g, b, …], …]", "" when it cannot be seen. */
        fun tint(areas: String): String {
            if (Build.VERSION.SDK_INT < 30) return ""
            if (!(fresh && shot != null) && !picture(target())) return ""
            fresh = false
            val b = shot ?: return ""
            val list = runCatching { JSONArray(areas) }.getOrNull() ?: return ""
            val out = JSONArray()
            for (i in 0 until list.length()) {
                val a = list.getJSONArray(i)
                val x0 = max(0, a.getDouble(0).toInt() - shotAt.left)
                val y0 = max(0, a.getDouble(1).toInt() - shotAt.top)
                val w = min(b.width, (a.getDouble(0) + a.getDouble(2)).toInt() - shotAt.left) - x0
                val h = min(b.height, (a.getDouble(1) + a.getDouble(3)).toInt() - shotAt.top) - y0
                if (w < CELL || h < CELL) return ""
                val small = Bitmap.createBitmap(b, x0, y0, w, h).scale(w / CELL, h / CELL)
                val px = IntArray(small.width * small.height).also { small.getPixels(it, 0, small.width, 0, 0, small.width, small.height) }
                val cells = JSONArray()
                for (p in px) { cells.put(p shr 16 and 255); cells.put(p shr 8 and 255); cells.put(p and 255) }
                out.put(cells)
            }
            return out.toString()
        }

        /** The page as a data URL for the AI, no larger than it needs. */
        fun screenshot(): String {
            if (Build.VERSION.SDK_INT < 30 || !picture(target(), bare = true)) return ""
            val b = shot ?: return ""
            val k = min(1f, 1600f / max(b.width, b.height))
            val small = if (k < 1f) b.scale((b.width * k).toInt(), (b.height * k).toInt()) else b
            val bytes = ByteArrayOutputStream().also { small.compress(Bitmap.CompressFormat.JPEG, 88, it) }.toByteArray()
            return "data:image/jpeg;base64," + Base64.encodeToString(bytes, Base64.NO_WRAP)
        }

        fun report(json: String) {
            val v = runCatching { JSONObject(json) }.getOrNull() ?: return
            main.post { state.take(v) }
        }

        /**
         * A new picture into [shot] (null when the system gives none now). False: the window forbids
         * capture. [bare]: without our button and panel, where the system can only take the whole screen.
         */
        private fun picture(w: AccessibilityWindowInfo?, bare: Boolean = false): Boolean {
            if (Build.VERSION.SDK_INT < 30) return true
            // the system refuses a second one too soon
            val alone = Build.VERSION.SDK_INT >= 34 && w != null
            val gap = if (alone) 340 else 1010
            val wait = shotTime + gap - SystemClock.uptimeMillis()
            if (wait > 0) Thread.sleep(wait)
            val done = CountDownLatch(1)
            var secure = false
            var got: Bitmap? = null
            val back = object : TakeScreenshotCallback {
                override fun onSuccess(s: ScreenshotResult) {
                    got = runCatching { Bitmap.wrapHardwareBuffer(s.hardwareBuffer, s.colorSpace)?.copy(Bitmap.Config.ARGB_8888, false) }.getOrNull()
                    s.hardwareBuffer.close()
                    done.countDown()
                }
                override fun onFailure(code: Int) {
                    secure = code == ERROR_TAKE_SCREENSHOT_SECURE_WINDOW
                    done.countDown()
                }
            }
            val take = {
                if (alone) takeScreenshotOfWindow(w.id, { it.run() }, back)
                else takeScreenshot(android.view.Display.DEFAULT_DISPLAY, { it.run() }, back)
                done.await(3, TimeUnit.SECONDS)
            }
            shotTime = SystemClock.uptimeMillis()
            if (alone || !bare) take() else aside(true, take)
            shot = got
            shotAt = Rect().also { if (alone) w.getBoundsInScreen(it) }
            return !secure
        }
    }

    companion object {
        private const val CELL = 8
        /** The running service (tests reach its [Reader] through it). */
        @Volatile var instance: ScreenReadService? = null
            private set

        /** Whether the user turned the service on in the system's accessibility settings. */
        fun isOn(ctx: Context): Boolean {
            val list = Settings.Secure.getString(ctx.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES) ?: return false
            return list.split(':').any { it.endsWith("/" + ScreenReadService::class.java.name) || it.endsWith("/.ScreenReadService") }
        }

        /** After settings change: show or hide the floating button. */
        fun refresh(ctx: Context) {
            val s = instance ?: return
            thread(name = "screen-read-settings") {
                val on = runCatching { JSONObject(TaskBridge.loadSettings(ctx)).opt("screen.enabled")?.toString() == "true" }
                    .getOrDefault(false)
                s.main.post { s.showButton(on) }
            }
        }
    }
}
