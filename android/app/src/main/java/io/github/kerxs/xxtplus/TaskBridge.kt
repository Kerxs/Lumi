package io.github.kerxs.xxtplus

import android.content.Context
import android.os.Build
import java.io.File
import org.json.JSONObject

/** libxxtplus.so (rust/crates/xxt-android): the task core shared with the desktop app. */
object NativeBridge {
    // normally HotLoader.load picked the library (a hot fix or the built-in one) already
    init { HotLoader.ensureLoaded() }

    @JvmStatic external fun setup(dataDir: String, dataKey: String, ocrModel: String, version: String, os: String)
    @JvmStatic external fun settingsSchema(): String
    /** 主题颜色: the shades of a colour for both looks (xxt_core::palette::theme). */
    @JvmStatic external fun palette(color: String): String
    /** 新年快乐 on its days, else empty (xxt_core::greeting); [day] is yyyy-MM-dd. */
    @JvmStatic external fun greeting(day: String): String
    @JvmStatic external fun loadSettings(config: String, template: String): String
    /** "" when saved, else the error. */
    @JvmStatic external fun saveSettings(config: String, template: String, values: String): String
    @JvmStatic external fun setupProblem(values: String): String
    @JvmStatic external fun guideProblem(values: String): String
    @JvmStatic external fun sectionAlerts(values: String): String
    @JvmStatic external fun resetConfig(config: String, template: String): String
    @JvmStatic external fun feedback(values: String, description: String, withLog: String): String
    @JvmStatic external fun debugState(): String
    @JvmStatic external fun debugSet(name: String, on: String)
    @JvmStatic external fun clearStats()
    @JvmStatic external fun addCustomProvider(saved: String, name: String, endpoint: String): String
    @JvmStatic external fun removeCustomProvider(saved: String, endpoint: String): String
    /** The model list, where several can be chosen: {"set", "models", "note", "canEnable", "full"}. */
    @JvmStatic external fun modelList(values: String, action: String, arg: String): String
    @JvmStatic external fun listModels(endpoint: String, key: String, proxy: String): String
    @JvmStatic external fun testAi(endpoint: String, key: String, model: String, proxy: String): String
    @JvmStatic external fun detectLanModels(host: String): String
    @JvmStatic external fun listCourses(config: String): String
    @JvmStatic external fun dataStats(): String
    /** Hot fixes (HotLoader.kt): check / download, what this process runs, what failed, the notice. */
    @JvmStatic external fun hotfixRefresh(config: String): String
    @JvmStatic external fun hotfixLoaded(n: String)
    @JvmStatic external fun hotfixCrashed(n: String)
    @JvmStatic external fun hotfixNotice(): String
    /** The notice of the hot fix hotfixRefresh just downloaded ("" when none), once. */
    @JvmStatic external fun hotfixReadyNotice(): String
    /** The hot fix download in per mille, -1 when nothing downloads. */
    @JvmStatic external fun hotfixProgress(): Int
    @JvmStatic external fun clearLogs(): Int
    @JvmStatic external fun exportLogs(outDir: String): String
    @JvmStatic external fun clearAccountData(config: String)
    /** Blocks until the run ends; events go to `sink.emit(json)` from the run's threads. */
    @JvmStatic external fun run(config: String, dataDir: String, pauseFile: String, sink: Any): Int
    @JvmStatic external fun answer(text: String)
    @JvmStatic external fun networkChanged()
    @JvmStatic external fun stop()
    /** 验证码识别 (tests): "" when it cannot be read. */
    @JvmStatic external fun readCaptcha(png: ByteArray): String
    /** 屏幕读题: blocks until done; calls back `screen` (ScreenReadService.Screen) on this thread. */
    @JvmStatic external fun screenRun(config: String, screen: Any): String
    /** 自动读题: does the screen show questions that were not read yet? */
    @JvmStatic external fun screenNewExam(screen: Any): Boolean
}

/**
 * What the app asks of the task core. Both the UI process (settings) and the :worker process (the
 * run) load the library; [ready] prepares it once per process.
 */
object TaskBridge {
    private const val TEMPLATE = "config_template.ini"
    // xz-compressed (6.1 MB instead of 6.5 deflated in the APK); the core unpacks it in memory
    private const val OCR_MODEL = "ocr/common_old.onnx.xz"

    @Volatile private var prepared = false

    fun configFile(ctx: Context) = File(ctx.filesDir, "config.ini")
    fun templateFile(ctx: Context) = File(ctx.filesDir, TEMPLATE)
    fun dataDir(ctx: Context) = File(ctx.filesDir, "data")
    fun pauseFile(ctx: Context) = File(ctx.filesDir, "pause.flag")
    fun cookiesFile(ctx: Context) = File(dataDir(ctx), "cookies.txt")

    /** Call off the main thread the first time: copies the captcha model out of the APK. */
    @Synchronized
    fun ready(ctx: Context): NativeBridge {
        if (!prepared) {
            val app = ctx.applicationContext
            copyAssets(app)
            HotLoader.load(app)
            val version = runCatching { app.packageManager.getPackageInfo(app.packageName, 0).versionName }.getOrNull() ?: ""
            // The account and keys in config.ini are stored encrypted with this key (DataKey.kt).
            NativeBridge.setup(dataDir(app).absolutePath, DataKey.hex(app), File(app.filesDir, OCR_MODEL).absolutePath,
                version, "Android ${Build.VERSION.RELEASE}")
            HotLoader.started()
            prepared = true
        }
        return NativeBridge
    }

    /** Files the core opens by path; refreshed whenever the APK changes. */
    private fun copyAssets(ctx: Context) {
        val files = listOf(TEMPLATE, OCR_MODEL)
        val stamp = File(ctx.filesDir, ".assets-version")
        val version = ctx.packageManager.getPackageInfo(ctx.packageName, 0).lastUpdateTime.toString()
        if (stamp.exists() && stamp.readText() == version && files.all { File(ctx.filesDir, it).exists() }) return
        for (path in files) {
            val target = File(ctx.filesDir, path)
            target.parentFile?.mkdirs()
            val part = File(target.path + ".part")
            ctx.assets.open(path).use { input -> part.outputStream().use { input.copyTo(it) } }
            part.renameTo(target)
        }
        // left by old installs: no longer read
        File(ctx.filesDir, "resource").deleteRecursively()
        // an uncompressed model left by old installs (13 MB)
        File(ctx.filesDir, "ocr/common_old.onnx").delete()
        stamp.writeText(version)
    }

    fun settingsSchema(ctx: Context): String = ready(ctx).settingsSchema()
    /** A colour as the user writes it ("#3B82F6", "38f"), "" (黑白) or "hue=210". */
    fun palette(ctx: Context, color: String): String = ready(ctx).palette(color)

    /** What the guide wishes today, by the phone's own date. */
    fun greeting(ctx: Context): String =
        ready(ctx).greeting(java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.ROOT).format(java.util.Date()))
    /** 屏幕读题 once (ScreenReadService): the summary JSON or {"error"}. Off the main thread. */
    fun screenRun(ctx: Context, screen: Any): String = ready(ctx).screenRun(configFile(ctx).absolutePath, screen)
    fun screenNewExam(ctx: Context, screen: Any): Boolean = ready(ctx).screenNewExam(screen)
    fun loadSettings(ctx: Context): String =
        ready(ctx).loadSettings(configFile(ctx).absolutePath, templateFile(ctx).absolutePath)

    fun saveSettings(ctx: Context, valuesJson: String) {
        val error = ready(ctx).saveSettings(configFile(ctx).absolutePath, templateFile(ctx).absolutePath, valuesJson)
        if (error.isNotEmpty()) throw java.io.IOException(error)
    }

    fun setupProblem(ctx: Context, valuesJson: String): String = ready(ctx).setupProblem(valuesJson)
    fun guideProblem(ctx: Context, valuesJson: String): String = ready(ctx).guideProblem(valuesJson)
    fun sectionAlerts(ctx: Context, valuesJson: String): Set<String> =
        ready(ctx).sectionAlerts(valuesJson).split(",").filter { it.isNotEmpty() }.toSet()
    fun feedback(ctx: Context, valuesJson: String, description: String, withLog: Boolean): String =
        ready(ctx).feedback(valuesJson, description, if (withLog) "1" else "0")
    fun clearStats(ctx: Context) = ready(ctx).clearStats()
    /// 调试工具 (debug builds): {"available", "offline", "fakeClass"}; set("offline" / "fakeClass", on).
    fun debugState(ctx: Context): String = ready(ctx).debugState()
    fun debugSet(ctx: Context, name: String, on: Boolean) = ready(ctx).debugSet(name, if (on) "1" else "0")

    fun addCustomProvider(ctx: Context, saved: String, name: String, endpoint: String): String =
        ready(ctx).addCustomProvider(saved, name, endpoint)

    fun removeCustomProvider(ctx: Context, saved: String, endpoint: String): String =
        ready(ctx).removeCustomProvider(saved, endpoint)

    fun modelList(ctx: Context, valuesJson: String, action: String = "", arg: String = ""): JSONObject =
        JSONObject(ready(ctx).modelList(valuesJson, action, arg))

    fun listModels(ctx: Context, endpoint: String, key: String, proxy: String): String =
        ready(ctx).listModels(endpoint, key, proxy)

    /** 测试一下: "" when the model answered, else the reason. Network: call off the main thread. */
    fun testAi(ctx: Context, endpoint: String, key: String, model: String, proxy: String = ""): String =
        ready(ctx).testAi(endpoint, key, model, proxy)

    /** 检测局域网模型: {"ok", "found": [{"endpoint", "models"}], "error"}. Network: off the main thread. */
    fun detectLanModels(ctx: Context, host: String): String = ready(ctx).detectLanModels(host)

    /** 识别课程: logs in with the saved account; slow (network), call off the main thread. */
    fun listCourses(ctx: Context): String = ready(ctx).listCourses(configFile(ctx).absolutePath)

    fun dataStats(ctx: Context): String = ready(ctx).dataStats()

    /** 自动热更新: check and download (network, off the main thread); used from the next start. "Version …" of what is ready. */
    fun hotfixRefresh(ctx: Context): String = ready(ctx).hotfixRefresh(configFile(ctx).absolutePath)

    /** label to notes the first time this process runs a hot fix, else null. */
    fun hotfixNotice(ctx: Context): Pair<String, String>? = notice(ready(ctx).hotfixNotice())

    /** label to notes of the hot fix the last hotfixRefresh made ready (shown at once), else null. */
    fun hotfixReadyNotice(ctx: Context): Pair<String, String>? = notice(ready(ctx).hotfixReadyNotice())

    /** 0..1 while a hot fix downloads, null otherwise. */
    fun hotfixProgress(ctx: Context): Float? = ready(ctx).hotfixProgress().takeIf { it >= 0 }?.let { it / 1000f }

    private fun notice(json: String): Pair<String, String>? = json.takeIf { it.isNotEmpty() }?.let {
        val j = org.json.JSONObject(it)
        j.optString("label") to j.optString("notes")
    }
    fun clearLogs(ctx: Context): Int = ready(ctx).clearLogs()

    /** 分享日志: the newest logs zipped into cache/share/ (file_paths.xml); null when there are none. */
    fun exportLogs(ctx: Context): File? =
        ready(ctx).exportLogs(File(ctx.cacheDir, "share").absolutePath).takeIf { it.isNotEmpty() }?.let { File(it) }

    fun clearAccountData(ctx: Context) = ready(ctx).clearAccountData(configFile(ctx).absolutePath)

    fun resetConfig(ctx: Context) {
        val error = ready(ctx).resetConfig(configFile(ctx).absolutePath, templateFile(ctx).absolutePath)
        if (error.isNotEmpty()) throw java.io.IOException(error)
    }
}
