package io.github.kerxs.xxtplus

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Who sees which guide pages after updating to 1.2.0 (the same table as the desktop test
 * `guide_after_updating_to_1_2_0`). Pages: 0 欢迎, 1 免责声明, 2 账号, 3 自动完成, 4 答题来源,
 * 5 匿名统计, 6 Lumi 1.1.0 新功能 (what is new), 7 现在就设置 (its settings), 8 Lumi 1.2.0 新功能,
 * 9 外观, 10 屏幕读题, 11 权限设置.
 */
@RunWith(AndroidJUnit4::class)
class GuideTest {
    @Test
    fun updatingTo120() {
        assertEquals(8, Guide.VERSION)
        val accepted = Guide.DISCLAIMER_VERSION
        assertEquals(listOf(3, 5, 6, 7, 8, 9, 10) to true, Guide.plan(1, accepted))
        assertEquals(listOf(5, 6, 7, 8, 9, 10) to true, Guide.plan(2, accepted))
        assertEquals("1.0.x users: 1.1.0 and 1.2.0", listOf(6, 7, 8, 9, 10) to true, Guide.plan(3, accepted))
        assertEquals("1.1.0 users: only 1.2.0", listOf(8, 9, 10) to true, Guide.plan(6, accepted))
        assertEquals("1.2.0 Beta1 to Beta7", listOf(8, 9) to true, Guide.plan(7, accepted))
        assertEquals(emptyList<Int>() to true, Guide.plan(8, accepted))
    }

    @Test
    fun aNewInstallHasNoUpdatePage() {
        val (pages, newOnly) = Guide.plan(0, 0)
        assertFalse(newOnly)
        assertEquals(listOf(1, 2, 4, 11), pages)
        val full = Guide.plan(0, Guide.DISCLAIMER_VERSION).first
        assertTrue(full.none { it in Guide.UPGRADE_PAGE..Guide.UPGRADE_SCREEN_PAGE })
    }
}
