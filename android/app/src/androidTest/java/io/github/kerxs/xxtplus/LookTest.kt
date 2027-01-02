package io.github.kerxs.xxtplus

import android.content.Context
import android.content.SharedPreferences
import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.By
import androidx.test.uiautomator.BySelector
import androidx.test.uiautomator.UiDevice
import androidx.test.uiautomator.UiObject2
import androidx.test.uiautomator.Until
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/** 外观与动画: what is stored, the colours that come of it, and the rows that set it. */
@RunWith(AndroidJUnit4::class)
class LookTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val app = instrumentation.targetContext
    private val prefs = app.getSharedPreferences("app", Context.MODE_PRIVATE)
    private var before: Map<String, *> = emptyMap<String, Any>()

    @Before
    fun keep() {
        before = prefs.all.toMap()
    }

    @After
    fun restore() {
        prefs.edit().clear().apply { before.forEach { (k, v) -> put(k, v) } }.commit()
        load()
    }

    private fun SharedPreferences.Editor.put(key: String, value: Any?) {
        when (value) {
            is String -> putString(key, value)
            is Boolean -> putBoolean(key, value)
            is Int -> putInt(key, value)
            is Long -> putLong(key, value)
            is Float -> putFloat(key, value)
        }
    }

    /** As if the app started with exactly this stored. */
    private fun start(vararg stored: Pair<String, Any>) {
        prefs.edit().clear().apply { stored.forEach { (k, v) -> put(k, v) } }.commit()
        load()
    }

    private fun load() = instrumentation.runOnMainSync { UiPrefs.load(app) }

    @Test
    fun theLookIsDarkUntilAnotherOneIsStored() {
        start()
        for (system in listOf(true, false)) assertTrue(UiPrefs.isDark(system))
        assertFalse(UiPrefs.black)
        assertNull(UiPrefs.accent)
        assertEquals(DarkColors, UiPrefs.look(UiPrefs.isDark(false)))

        start("theme" to "light")
        for (system in listOf(true, false)) assertFalse(UiPrefs.isDark(system))
        start("theme" to "system")
        for (system in listOf(true, false)) assertEquals(system, UiPrefs.isDark(system))
        // and starting does not write another one over it
        instrumentation.runOnMainSync { UiPrefs.save(app) }
        assertEquals("system", prefs.getString("theme", null))
    }

    @Test
    fun aBadStoredPaletteIsBlackAndWhite() {
        val good = TaskBridge.palette(app, "#3B82F6")
        val bad = listOf(
            "", "{", "null", "[]", "{}", "蓝",
            """{"valid":false}""",
            """{"valid":true,"color":"#3B82F6","name":"蓝","hue":217}""",
            good.replace("\"accent\"", "\"other\""),
            good.replace("#", ""),
            good.dropLast(20),
        )
        for (shades in bad) {
            start("accent" to "#3B82F6", "shades" to shades)
            assertNull(shades, UiPrefs.accent)
            assertEquals(shades, DarkColors, UiPrefs.look(true))
            assertEquals(shades, LightColors, UiPrefs.look(false))
        }
        // the shades of another colour than the one that was picked, and values of another type
        start("accent" to "#22C55E", "shades" to good)
        assertNull(UiPrefs.accent)
        start("theme" to 1, "black" to "yes", "accent" to true, "shades" to 7L)
        assertEquals(DarkColors, UiPrefs.look(UiPrefs.isDark(false)))
    }

    @Test
    fun aPickedColourReachesBothLooks() {
        start()
        instrumentation.runOnMainSync {
            assertTrue(UiPrefs.pickAccent(app, "#3B82F6"))
            assertFalse("no colour", UiPrefs.pickAccent(app, "#3B82"))
            UiPrefs.save(app)
        }
        load()      // from what was stored, without the core
        assertEquals("蓝", UiPrefs.accent?.name)
        val reply = JSONObject(NativeBridge.palette("#3B82F6"))
        for (dark in listOf(true, false)) for (black in listOf(true, false)) {
            val want = reply.getJSONObject(if (dark) "dark" else "light")
            val base = if (!dark) LightColors else if (black) BlackColors else DarkColors
            val look = UiPrefs.look(dark, black)
            assertEquals(Accent.color(want.getString("accent")), look.accent)
            assertEquals(Accent.color(want.getString("pressed")), look.accentPressed)
            assertEquals(Accent.color(want.getString("text")), look.accentText)
            assertEquals(Accent.color(want.getString("soft")), look.accentSoft)
            // nothing else is coloured
            assertEquals(base, look.copy(accent = base.accent, accentPressed = base.accentPressed, accentText = base.accentText, accentSoft = base.accentSoft))
        }
        instrumentation.runOnMainSync { assertTrue(UiPrefs.pickAccent(app, "")) }
        assertEquals(DarkColors, UiPrefs.look(true, false))
    }

    @Test
    fun glassIsOffUntilItIsPicked() {
        for (stored in listOf("", "none", "much", "2")) {
            start("glass" to stored)
            assertEquals(stored, "none", UiPrefs.glass)
        }
        start("glass" to 2)     // a value of another type
        assertEquals("none", UiPrefs.glass)
        start("glass" to "ultra")
        assertEquals("ultra", UiPrefs.glass)
        assertEquals("", glassLimits(33))
        assertTrue("Android 13" in glassLimits(31) && "Android 12" in glassLimits(30))
    }

    private val device = UiDevice.getInstance(instrumentation)

    private fun find(what: BySelector): UiObject2 = device.wait(Until.findObject(what), 15_000) ?: error("not on screen: $what")

    /** 设置 → 外观与动画, past the guide, without the opening animation and without looking for updates. */
    private fun onThePage(test: () -> Unit) {
        start("onboarding" to Guide.VERSION, "disclaimer" to Guide.DISCLAIMER_VERSION, "splash" to false, "autoUpdate" to false)
        ActivityScenario.launch(MainActivity::class.java).use {
            find(By.text("设置")).click()
            find(By.text("外观与动画")).click()
            find(By.text("明暗"))
            test()
        }
    }

    /** The statement may be typed out, or filled in by one tap. */
    @Test
    fun theStatementIsFilledInByOneTap() {
        start("splash" to false, "autoUpdate" to false)
        ActivityScenario.launch(MainActivity::class.java).use {
            find(By.textContains("第 1 / "))
            assertFalse(find(By.text("下一步")).parent.isEnabled)
            scrollTo(By.text("一键填写")).click()
            assertTrue(device.wait(Until.hasObject(By.textContains("仅供学习交流使用").clazz("android.widget.EditText")), 5_000))
            find(By.text("下一步")).click()
            find(By.textContains("第 2 / "))
        }
    }

    /** Its list of pages is empty at once when it ends, while it still slides away: that crashed. */
    @Test
    fun theGuideEndsInTheApp() {
        for (last in listOf("跳过", "完成")) {
            start("onboarding" to Guide.VERSION - 1, "disclaimer" to Guide.DISCLAIMER_VERSION, "splash" to false, "autoUpdate" to false)
            val pages = Guide.plan(app).first.size
            ActivityScenario.launch(MainActivity::class.java).use {
                find(By.textContains("第 1 / $pages 步"))
                if (last == "完成") for (i in 2..pages) {
                    find(By.text("下一步")).click()
                    find(By.textContains("第 $i / $pages 步"))
                }
                find(By.text(last)).click()
                find(By.text("开始运行"))
                assertTrue(Guide.plan(app).first.isEmpty())
            }
        }
    }

    private fun scrollTo(what: BySelector): UiObject2 {
        for (i in 0 until 8) {
            if (device.findObject(what) != null) break
            val x = device.displayWidth / 2
            device.swipe(x, device.displayHeight * 7 / 10, x, device.displayHeight * 3 / 10, 40)
            device.waitForIdle()
        }
        return still(what)
    }

    /** Once the page has come to rest: a tap on a page that still moves only stops it. */
    private fun still(what: BySelector): UiObject2 {
        var before = find(what).visibleBounds
        for (i in 0 until 20) {
            SystemClock.sleep(150)
            val now = find(what).visibleBounds
            if (now == before) break
            before = now
        }
        return find(what)
    }

    @Test
    fun theRainbowGivesTheColourUnderTheFinger() = onThePage {
        scrollTo(By.desc("自定义")).click()
        val bow = scrollTo(By.desc("自定义颜色")).visibleBounds
        assertTrue("44 dp to touch: $bow", bow.height() >= 44 * app.resources.displayMetrics.density - 1)
        device.click(bow.left + bow.width() / 3, bow.centerY())      // a third of the way round: green
        val end = SystemClock.uptimeMillis() + 5_000
        while (UiPrefs.accent == null && SystemClock.uptimeMillis() < end) SystemClock.sleep(50)
        assertEquals(120f, UiPrefs.accent!!.hue, 8f)
        assertEquals(UiPrefs.accent!!.color, prefs.getString("accent", ""))
    }

    /** With 液态玻璃 the bar floats over the page: the page's end can still be reached above it, and dialogs open. */
    @Test
    fun thePageGoesOnUnderTheGlassBar() = onThePage {
        scrollTo(By.text("极致")).click()
        val end = SystemClock.uptimeMillis() + 5_000
        while (UiPrefs.glass != "ultra" && SystemClock.uptimeMillis() < end) SystemClock.sleep(50)
        assertEquals("ultra", prefs.getString("glass", ""))
        val last = scrollTo(By.text("运行结束提醒"))
        device.waitForIdle()
        for (i in 0 until 3) device.swipe(device.displayWidth / 2, device.displayHeight * 6 / 10, device.displayWidth / 2, device.displayHeight * 2 / 10, 30)
        device.waitForIdle()
        val tabs = find(By.text("课程任务")).visibleBounds
        assertTrue("above the bar: ${last.visibleBounds} $tabs", find(By.text("运行结束提醒")).visibleBounds.bottom < tabs.top)
        instrumentation.runOnMainSync { Updater.fake() }
        find(By.text("稍后")).click()
        find(By.text("课程任务")).click()
        find(By.text("开始运行"))
    }

    @Test
    fun aTapOnTheTextOfASwitchRowFlipsIt() = onThePage {
        val label = "运行结束提醒"
        scrollTo(By.text(label))
        assertTrue(UiPrefs.alertOnFinish)
        for (on in listOf(false, true)) {
            find(By.text(label)).click()
            // one switch to a screen reader: the row, which says what it is for and whether it is on
            val row = By.checkable(true).checked(on).hasDescendant(By.text(label))
            assertNotNull("row shown as $on", device.wait(Until.findObject(row), 5_000))
            assertEquals(on, UiPrefs.alertOnFinish)
            assertEquals(on, prefs.getBoolean("alertOnFinish", !on))
        }
    }
}
