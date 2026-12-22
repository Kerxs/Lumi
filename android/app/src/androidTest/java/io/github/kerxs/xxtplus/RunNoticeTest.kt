package io.github.kerxs.xxtplus

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The run's notification shows all of its text (RunNotice.kt). */
class RunNoticeTest {
    @Test
    fun aLongNameDoesNotPushThePercentOut() {
        val n = RunNotice()
        assertEquals("正在登录和读取课程…", n.full)
        n.course = "大学物理（上）"
        n.chapter("3.2 静电场中的导体")
        assertEquals("3.2 静电场中的导体", n.line)
        n.progress("3.2 导体的静电平衡.mp4", 42)
        assertEquals("正在学习：大学物理（上）", n.title(false))
        assertEquals("已暂停", n.title(true))
        assertEquals("3.2 导体的静电平衡.mp4", n.line)
        assertEquals("3.2 静电场中的导体\n3.2 导体的静电平衡.mp4", n.full)
        assertEquals("42%", n.percentText)
    }

    @Test
    fun theNextChapterStartsWithoutTheLastPercent() {
        val n = RunNotice()
        n.chapter("2.4 高斯定理的应用")
        n.progress("2.4 高斯定理的应用.mp4", 100)
        n.chapter("2.4 高斯定理的应用")
        assertEquals("100%", n.percentText)
        n.chapter("3.2 静电场中的导体")
        assertNull(n.percentText)
        assertEquals("3.2 静电场中的导体", n.full)
    }
}
