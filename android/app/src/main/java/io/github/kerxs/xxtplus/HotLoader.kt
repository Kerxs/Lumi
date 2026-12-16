package io.github.kerxs.xxtplus

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import org.json.JSONObject
import java.io.File
import java.security.MessageDigest

/**
 * Hot fixes of the task core (rust/crates/xxt-core/src/hotpatch.rs): a newer libxxtplus.so for
 * this exact app version, downloaded and signature-checked by the core (`hotfixRefresh`), written
 * to `data/hotpatch/next.json`. One library per process, so it is chosen before the first call:
 * the app version must match, the file's SHA-256 must match, and the process must not have died
 * loading it before (a `loading-<pid>` file left by a process that is gone). Anything wrong: the
 * built-in library, and that hot fix is not used again.
 */
object HotLoader {
    /** The hot fix this process runs; 0 = the built-in core. */
    @Volatile var running = 0
        private set
    @Volatile private var loaded = false
    private var marker: File? = null
    private var crashed = 0

    // UI (MainActivity / 关于): "Version 1.0.2[-Hotfix 0.0.1]" of what is ready, the notice to show
    var label by mutableStateOf("")
    var notice by mutableStateOf<Pair<String, String>?>(null)
    /** The hot fix download (0..1) the brand icon's ring shows; null when nothing downloads. */
    var progress by mutableStateOf<Float?>(null)
    /** A hot fix just made ready: its notice, shown once the ring is full (HotfixBadge.kt). */
    var pending by mutableStateOf<Pair<String, String>?>(null)

    fun label(ctx: Context): String = label.ifEmpty { "Version ${Updater.displayVersion(ctx)}" }

    /** 调试工具 / `-e hotfixDemo 1` (debug builds): a made-up 2-second download, then the notice. */
    suspend fun demo(ctx: Context) {
        for (i in 0..20) { progress = i / 20f; kotlinx.coroutines.delay(100) }
        pending = "Version ${Updater.displayVersion(ctx)}-Hotfix 0.0.1" to "解决了一些已知问题。"
        kotlinx.coroutines.delay(400 + 300 + 240L)
        notice = pending
        pending = null
    }

    /** Debug builds (调试工具, `-e hotfixDemo 1`). */
    fun debuggable(ctx: Context) = (ctx.applicationInfo.flags and android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE) != 0

    private fun dir(ctx: Context) = File(TaskBridge.dataDir(ctx), "hotpatch")

    @Synchronized
    fun load(ctx: Context) {
        if (loaded) return
        val app = ctx.applicationContext
        val dir = dir(app)
        crashed = leftByDeadProcess(dir)
        runCatching { choose(app, dir) }.onFailure {
            marker?.delete()
            marker = null
            if (running > 0) crashed = running
            running = 0
        }
        if (!loaded) {
            System.loadLibrary("xxtplus")
            loaded = true
        }
    }

    /** NativeBridge touched before [load]: the built-in library. */
    @Synchronized
    fun ensureLoaded() {
        if (!loaded) {
            System.loadLibrary("xxtplus")
            loaded = true
        }
    }

    private fun choose(ctx: Context, dir: File) {
        val next = File(dir, "next.json")
        if (!next.isFile) return
        val j = JSONObject(next.readText())
        val n = j.optInt("n", 0)
        val version = runCatching { ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName }.getOrNull() ?: ""
        if (n <= 0 || n == crashed || j.optString("app") != version) return
        val program = j.optString("program")
        if (program.isEmpty()) {
            // values only: the built-in library with the hot fix's values
            running = n
            return
        }
        val file = File(program)
        if (!file.isFile || file.parentFile?.canonicalPath?.startsWith(dir.canonicalPath) != true) return
        if (sha256(file) != j.optString("sha256")) return
        file.setWritable(false)
        running = n
        marker = File(dir, "loading-${android.os.Process.myPid()}").also { it.writeText(n.toString()) }
        System.load(file.absolutePath)
        loaded = true
    }

    /** After NativeBridge.setup: tell the core what runs here, and what failed before. */
    fun started() {
        marker?.delete()
        marker = null
        if (crashed > 0) runCatching { NativeBridge.hotfixCrashed(crashed.toString()) }
        crashed = 0
        runCatching { NativeBridge.hotfixLoaded(running.toString()) }
    }

    /** A hot fix whose process died while loading it (its marker is still there, its pid is gone). */
    private fun leftByDeadProcess(dir: File): Int {
        var n = 0
        dir.listFiles { f -> f.name.startsWith("loading-") }?.forEach { f ->
            val pid = f.name.removePrefix("loading-").toIntOrNull() ?: 0
            if (pid != android.os.Process.myPid() && !File("/proc/$pid").exists()) {
                n = f.readText().trim().toIntOrNull() ?: 0
                f.delete()
            }
        }
        return n
    }

    private fun sha256(f: File): String {
        val md = MessageDigest.getInstance("SHA-256")
        f.inputStream().use { input ->
            val buf = ByteArray(1 shl 16)
            while (true) {
                val r = input.read(buf)
                if (r < 0) break
                md.update(buf, 0, r)
            }
        }
        return md.digest().joinToString("") { "%02x".format(it) }
    }
}
