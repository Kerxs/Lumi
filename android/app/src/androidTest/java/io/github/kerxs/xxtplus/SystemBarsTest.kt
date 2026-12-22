package io.github.kerxs.xxtplus

import android.content.Context
import android.os.SystemClock
import androidx.core.view.WindowCompat
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith

/** The status and navigation bar must stay readable when the app's theme is fixed and the system's is the other one. */
@RunWith(AndroidJUnit4::class)
class SystemBarsTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val prefs = instrumentation.targetContext.getSharedPreferences("app", Context.MODE_PRIVATE)
    private var before: String? = null

    @Before
    fun keep() {
        before = prefs.getString("theme", null)
    }

    @After
    fun restore() {
        prefs.edit().apply { if (before == null) remove("theme") else putString("theme", before) }.commit()
        instrumentation.runOnMainSync { UiPrefs.theme = before ?: "system" }
    }

    /** Dark icons on the status and the navigation bar; the theme is applied with the next frame, so wait for [want]. */
    private fun darkIcons(scenario: ActivityScenario<MainActivity>, want: Boolean): Pair<Boolean, Boolean> {
        var bars = !want to !want
        val end = SystemClock.uptimeMillis() + 5_000
        while (bars != want to want && SystemClock.uptimeMillis() < end) {
            SystemClock.sleep(50)
            scenario.onActivity {
                val c = WindowCompat.getInsetsController(it.window, it.window.decorView)
                bars = c.isAppearanceLightStatusBars to c.isAppearanceLightNavigationBars
            }
        }
        return bars
    }

    @Test
    fun theBarsFollowTheThemeOfTheApp() {
        for (theme in listOf("dark", "light")) {
            prefs.edit().putString("theme", theme).commit()
            ActivityScenario.launch(MainActivity::class.java).use {
                val light = theme == "light"
                assertEquals("opened in $theme", light to light, darkIcons(it, light))
                instrumentation.runOnMainSync { UiPrefs.theme = if (light) "dark" else "light" }
                assertEquals("switched from $theme", !light to !light, darkIcons(it, !light))
            }
        }
    }
}
