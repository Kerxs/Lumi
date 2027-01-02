package io.github.kerxs.xxtplus

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Test builds ("1.1.0-Beta1"): older than the release of the same number (desktop updater::is_newer). */
@RunWith(AndroidJUnit4::class)
class VersionTest {
    @Test
    fun testBuildsUpdateToTheRelease() {
        assertTrue(Updater.newer("v1.1.0", "1.1.0-Beta1"))
        assertTrue(Updater.newer("1.1.0-Beta2", "1.1.0-Beta1"))
        assertFalse(Updater.newer("1.1.0-Beta1", "1.1.0"))
        assertFalse(Updater.newer("1.0.2", "1.1.0-Beta1"))
        assertTrue(Updater.newer("1.1.0-Beta1", "1.0.2"))
        assertTrue(Updater.newer("1.10.0", "1.9.2"))
        assertFalse(Updater.newer("1.0.1", "1.0.1"))
    }

    /** The dialog showed the whole release page: its table of badges came out as a screen full of addresses. */
    @Test
    fun theUpdateDialogGetsNoDownloads() {
        val page = "**Lumi 课光 1.2.1**\r\n\r\n### 改进\r\n\r\n- **引导**：可以一键填写，见 `设置`。\r\n\r\n" +
            "### 按系统下载\r\n\r\n| Android | [![APK](https://img.shields.io/x)](https://github.com/y) |\r\n"
        assertEquals("改进\n\n• 引导：可以一键填写，见 设置。", Updater.news(page))
        assertEquals("• x", Updater.news("- x"))
        assertEquals("", Updater.news(""))
    }
}
