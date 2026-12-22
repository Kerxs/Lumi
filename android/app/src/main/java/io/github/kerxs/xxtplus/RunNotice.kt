package io.github.kerxs.xxtplus

/** What the run's notification says. The percent is of its own (it goes into the header line, which
 * is never cut), the chapter and the file name are lines of their own: in one line a long name pushed
 * the percent out of the collapsed notification. */
class RunNotice {
    var course = ""
    private var chapter = ""
    private var file = ""
    private var percent = -1

    fun chapter(name: String) {
        // the last video's 100% does not belong to the next chapter
        if (name != chapter) {
            file = ""
            percent = -1
        }
        chapter = name
    }

    fun progress(name: String, value: Int) {
        file = name
        percent = value
    }

    fun clear() {
        course = ""
        chapter("")
    }

    fun title(paused: Boolean) = when {
        paused -> "已暂停"
        course.isNotEmpty() -> "正在学习：$course"
        else -> "正在运行"
    }

    /** Collapsed: what is playing, else the chapter. */
    val line get() = file.ifEmpty { chapter }.ifEmpty { STARTING }

    /** Expanded: everything, wrapped by the system. */
    val full get() = listOf(chapter, file).filter { it.isNotEmpty() }.joinToString("\n").ifEmpty { STARTING }

    val percentText get() = if (percent < 0) null else "$percent%"

    private companion object {
        const val STARTING = "正在登录和读取课程…"
    }
}
