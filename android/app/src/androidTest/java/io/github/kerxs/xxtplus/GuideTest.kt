package io.github.kerxs.xxtplus

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/**
 * Who sees which guide pages after updating to 1.2.0 (the same table as the desktop test
 * `guide_after_updating_to_1_2_0`): one set of pages, from whatever version one comes.
 */
@RunWith(AndroidJUnit4::class)
class GuideTest {
    @Test
    fun updatingTo120() {
        assertEquals(9, Guide.VERSION)
        val accepted = Guide.DISCLAIMER_VERSION
        val (news, look, answers, screen) = listOf(Guide.NEWS_PAGE, Guide.LOOK_PAGE, Guide.ANSWERS_PAGE, Guide.SCREEN_PAGE)
        assertEquals(listOf(news, look, Guide.AUTO_PAGE, answers, screen, Guide.TELEMETRY_PAGE) to true, Guide.plan(1, accepted))
        assertEquals(listOf(news, look, answers, screen, Guide.TELEMETRY_PAGE) to true, Guide.plan(2, accepted))
        for (seen in listOf(3, 6, 7)) assertEquals("seen $seen", listOf(news, look, answers, screen) to true, Guide.plan(seen, accepted))
        assertEquals("1.2.0 Beta8 to Beta10 have chosen a look", listOf(news, answers, screen) to true, Guide.plan(8, accepted))
        assertEquals(emptyList<Int>() to true, Guide.plan(9, accepted))
        assertEquals("a changed statement", listOf(Guide.DISCLAIMER_PAGE) to true, Guide.plan(9, 0))
    }

    @Test
    fun aNewInstallHasNoUpdatePage() {
        val pages = listOf(Guide.LOOK_PAGE, Guide.ACCOUNT_PAGE, Guide.SOURCE_PAGE, Guide.PERMISSIONS_PAGE)
        assertEquals(listOf(Guide.DISCLAIMER_PAGE) + pages to false, Guide.plan(0, 0))
        assertEquals("opened again from 设置", pages to false, Guide.plan(0, accepted()))
    }

    private fun accepted() = Guide.DISCLAIMER_VERSION
}
