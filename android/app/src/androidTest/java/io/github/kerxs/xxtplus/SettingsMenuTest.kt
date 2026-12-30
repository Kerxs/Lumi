package io.github.kerxs.xxtplus

import android.content.Context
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
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/** 设置: every group of the shared form can be reached from the menu (屏幕读题 once could not). */
@RunWith(AndroidJUnit4::class)
class SettingsMenuTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val app = instrumentation.targetContext
    private val prefs = app.getSharedPreferences("app", Context.MODE_PRIVATE)
    private val device = UiDevice.getInstance(instrumentation)
    private var prefsBefore: Map<String, *> = emptyMap<String, Any>()
    private var settingsBefore = "{}"

    @Before
    fun keep() {
        TaskBridge.ready(app)
        prefsBefore = prefs.all.toMap()
        settingsBefore = TaskBridge.loadSettings(app)
        prefs.edit().putInt("onboarding", Guide.VERSION).putInt("disclaimer", Guide.DISCLAIMER_VERSION)
            .putBoolean("splash", false).putBoolean("autoUpdate", false).commit()
        TaskBridge.saveSettings(app, JSONObject(settingsBefore).put("screen.enabled", "false").toString())
    }

    @After
    fun restore() {
        TaskBridge.saveSettings(app, settingsBefore)
        prefs.edit().clear().apply {
            prefsBefore.forEach { (k, v) ->
                when (v) {
                    is String -> putString(k, v)
                    is Boolean -> putBoolean(k, v)
                    is Int -> putInt(k, v)
                    is Long -> putLong(k, v)
                    is Float -> putFloat(k, v)
                }
            }
        }.commit()
    }

    private fun find(what: BySelector): UiObject2 = device.wait(Until.findObject(what), 15_000) ?: error("not on screen: $what")

    private fun scrollTo(what: BySelector): UiObject2 {
        for (i in 0 until 6) {
            if (device.wait(Until.hasObject(what), 700)) break
            val x = device.displayWidth / 2
            device.swipe(x, device.displayHeight * 7 / 10, x, device.displayHeight * 4 / 10, 40)
            device.waitForIdle()
        }
        Thread.sleep(600) // a tap on a page that still moves only stops it
        return find(what)
    }

    @Test
    fun everyGroupOfTheFormIsInTheMenu() {
        ActivityScenario.launch(MainActivity::class.java).use {
            find(By.text("设置")).click()
            find(By.text("修改后自动保存"))
            val listed = SETTINGS_MENU.flatMap { it.second }.toSet()
            assertEquals(emptyList<String>(), SettingsModel.groups().map { it.optString("id") }.filter { it !in listed })
        }
    }

    @Test
    fun screenReadingIsTurnedOnFromTheMenu() {
        ActivityScenario.launch(MainActivity::class.java).use {
            find(By.text("设置")).click()
            find(By.text("修改后自动保存"))
            scrollTo(By.text("屏幕读题")).click()
            find(By.textStartsWith("随堂练习、考试等页面"))
            assertNull(device.findObject(By.text("打开无障碍设置")))
            val label = device.findObjects(By.text("屏幕读题")).maxByOrNull { it.visibleBounds.top }!!
            label.click()
            find(By.text("我知道了，打开")).click()
            find(By.text("自动交卷"))
            scrollTo(By.text("打开无障碍设置"))
            Thread.sleep(1500) // saved a moment after the change
            assertEquals("true", JSONObject(TaskBridge.loadSettings(app)).opt("screen.enabled")?.toString())
        }
    }
}
