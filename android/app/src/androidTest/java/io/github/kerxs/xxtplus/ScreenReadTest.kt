package io.github.kerxs.xxtplus

import android.content.Intent
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import java.net.ServerSocket
import java.util.Collections
import kotlin.concurrent.thread

/**
 * 屏幕读题 on a phone, end to end: the made-up exam page (the desktop tests' exam.html) in a
 * WebView, the accessibility service switched on through the shell (an emulator allows that),
 * the task core answering from a fake TikuAdapter in this test, and the page's own 交卷 request
 * checked: every answer right, submitted once. With answers for 2 of 5 it fills but must not submit.
 */
@RunWith(AndroidJUnit4::class)
class ScreenReadTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val app = instrumentation.targetContext
    private var file = "exam.html"
    private val page by lazy { instrumentation.context.assets.open(file).use { it.readBytes() } }
    private val submitted = Collections.synchronizedList(mutableListOf<JSONObject>())
    private val asked = Collections.synchronizedList(mutableListOf<String>())
    @Volatile private var pageServed = false
    private var answers = ALL
    private lateinit var server: ServerSocket
    private var servicesBefore = ""

    @Before
    fun start() {
        // the page is a debug-build activity of the app (src/debug); a release build under test has
        // none, and R8 has renamed the service's internals the test reaches into
        assumeTrue("no ExamPageActivity in this build", app.packageManager.resolveActivity(examIntent(0), 0) != null)
        server = ServerSocket(0, 50, java.net.InetAddress.getByName("127.0.0.1"))
        thread(isDaemon = true) { while (!server.isClosed) runCatching { serve(server.accept()) } }
        servicesBefore = shell("settings get secure enabled_accessibility_services").trim().takeIf { it != "null" } ?: ""
        shell("settings put secure enabled_accessibility_services ${app.packageName}/${ScreenReadService::class.java.name}")
        shell("settings put secure accessibility_enabled 1")
        val until = System.currentTimeMillis() + 15_000
        while (ScreenReadService.instance == null && System.currentTimeMillis() < until) Thread.sleep(200)
        assertNotNull("the accessibility service did not start", ScreenReadService.instance)
        TaskBridge.ready(app)
    }

    @After
    fun stop() {
        if (!::server.isInitialized) return // skipped before anything was set up
        shell(if (servicesBefore.isEmpty()) "settings delete secure enabled_accessibility_services"
              else "settings put secure enabled_accessibility_services $servicesBefore")
        server.close()
    }

    @Test
    fun readsFillsAndSubmitsOnce() {
        val result = readPage()
        assertEquals(result.toString(), 5, asked.size)
        assertTrue("questions as asked: $asked", asked.all { q -> ALL.keys.any { q.contains(it) } })
        assertTrue(result.toString(), result.optBoolean("submitted"))
        Thread.sleep(2000) // a second 交卷 would arrive here
        assertEquals(1, submitted.size)
        val got = submitted[0]
        assertEquals("A", got.optString("q1"))
        assertEquals("B", got.optString("q2"))
        assertEquals("AC", got.optString("q3"))
        assertEquals("false", got.optString("q4"))
        assertEquals("北京", got.optString("q5a"))
        assertEquals("上海", got.optString("q5b"))
    }

    @Test
    fun tooFewAnswersFillsButDoesNotSubmit() {
        answers = ALL.filterKeys { it == "水的化学式" || it == "地球绕太阳" }
        val result = readPage()
        assertEquals(result.toString(), 5, asked.size)
        assertEquals(result.toString(), false, result.optBoolean("submitted"))
        Thread.sleep(1500)
        assertTrue(submitted.isEmpty())
    }

    /**
     * One question a page, every page loaded anew, no roles, nothing that says what is ticked: found by
     * their words, ticked options seen by their colour, blanks in an editable block, in editors in
     * frames and in a text box.
     */
    @Test
    fun plainBlocksAreFilledPageByPage() {
        file = "blocks.html"
        answers = BLOCKS
        val result = readPage()
        assertEquals("$result", 8, asked.size)
        val want = mapOf("1" to "A", "2" to "AC", "3" to "B", "4" to "B", "5" to "A", "6" to "北京", "7" to "东#渤", "8" to "春、夏、秋、冬")
        assertTrue(result.toString(), result.optBoolean("submitted"))
        assertEquals(1, submitted.size)
        assertEquals("$result", want, want.keys.associateWith { submitted[0].optString(it) })
    }

    private fun readPage(): JSONObject {
        val port = server.localPort
        ActivityScenario.launch<android.app.Activity>(examIntent(port)).use {
            val until = System.currentTimeMillis() + 20_000
            while (!pageServed && System.currentTimeMillis() < until) Thread.sleep(200)
            assertTrue("the page did not load", pageServed)
            Thread.sleep(2500) // the page's script and the WebView's accessibility tree
            val dir = File(app.cacheDir, "screen-test").apply { deleteRecursively(); mkdirs() }
            val config = File(dir, "config.ini").apply {
                writeText("[common]\ntelemetry = false\nhot_update = false\n" +
                    "[tiku]\nprovider = TikuAdapter\nurl = http://127.0.0.1:$port/adapter\ncover_rate = 0.8\ncheck_llm_connection = false\n" +
                    "[screen]\nenabled = true\nauto_fill = true\nauto_submit = true\n")
            }
            // answers cached by an earlier test would skip the questions to the fake TikuAdapter; the
            // cache is in the core's data folder, which NativeCoreTest's run moves to run-test
            for (d in listOf(TaskBridge.dataDir(app), File(app.cacheDir, "run-test")))
                for (f in listOf("cache.json", "cache_origin.json")) File(d, f).delete()
            val reader = ScreenReadService.instance!!.Reader()
            val started = System.currentTimeMillis()
            return JSONObject(NativeBridge.screenRun(config.absolutePath, reader)).put("ms", System.currentTimeMillis() - started)
                .also { android.util.Log.i("ScreenReadTest", "$file $it") }
        }
    }

    /** One HTTP request: the page, a question for the fake TikuAdapter, or the page's 交卷. */
    private fun serve(s: java.net.Socket): Unit = s.use {
        // bytes, not characters: Content-Length counts bytes and the questions are Chinese
        val input = it.getInputStream()
        val head = java.io.ByteArrayOutputStream()
        while (!head.toString(Charsets.ISO_8859_1.name()).endsWith("\r\n\r\n")) {
            val b = input.read()
            if (b < 0) return
            head.write(b)
        }
        val lines = head.toString(Charsets.ISO_8859_1.name()).split("\r\n")
        val first = lines.first()
        val length = lines.firstOrNull { l -> l.lowercase().startsWith("content-length:") }?.substringAfter(':')?.trim()?.toInt() ?: 0
        val bytes = ByteArray(length)
        var read = 0
        while (read < length) { val n = input.read(bytes, read, length - read); if (n < 0) break; read += n }
        val body = String(bytes, 0, read, Charsets.UTF_8)
        val (type, out) = when {
            first.startsWith("GET") -> { pageServed = true; "text/html; charset=utf-8" to page }
            first.contains("/submit") -> { submitted += JSONObject(body); "application/json" to "{}".toByteArray() }
            first.contains("/state") -> "application/json" to "{}".toByteArray()
            else -> {
                val q = runCatching { JSONObject(body).optString("question") }.getOrDefault("")
                asked += q
                // two questions of blocks.html share their words
                val best = if (q.contains("说法正确")) listOf(if (body.contains("个月")) "地球绕着太阳转" else "水往低处流")
                    else answers.entries.firstOrNull { (k, _) -> q.contains(k) }?.value ?: emptyList()
                "application/json" to JSONObject().put("answer", JSONObject().put("bestAnswer", org.json.JSONArray(best))).toString().toByteArray()
            }
        }
        val os = it.getOutputStream()
        os.write("HTTP/1.1 200 OK\r\nContent-Type: $type\r\nContent-Length: ${out.size}\r\nConnection: close\r\n\r\n".toByteArray())
        os.write(out)
        os.flush()
    }

    // A UiAutomation with the default flags turns other accessibility services off while connected.
    private fun examIntent(port: Int) = Intent().setClassName(app, "io.github.kerxs.xxtplus.ExamPageActivity")
        .putExtra("url", "http://127.0.0.1:$port/$file").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)

    private fun shell(cmd: String): String =
        instrumentation.getUiAutomation(android.app.UiAutomation.FLAG_DONT_SUPPRESS_ACCESSIBILITY_SERVICES).executeShellCommand(cmd).let { fd ->
            android.os.ParcelFileDescriptor.AutoCloseInputStream(fd).use { it.readBytes().toString(Charsets.UTF_8) }
        }

    companion object {
        private val ALL = mapOf(
            "水的化学式" to listOf("H2O"),
            "地球绕太阳" to listOf("一年"),
            "哺乳动物" to listOf("鲸", "蝙蝠"),
            "月球是恒星" to listOf("错"),
            "中国的首都" to listOf("北京", "上海"),
        )
        private val BLOCKS = mapOf(
            "京剧形成" to listOf("徽班进京"),
            "哺乳动物" to listOf("鲸", "蝙蝠"),
            "月球是恒星" to listOf("错"),
            "中国的首都" to listOf("北京"),
            "长江流入" to listOf("东", "渤"),
            "四个季节" to listOf("春、夏、秋、冬"),
        )
    }
}
