package io.github.kerxs.xxtplus

import android.app.Activity
import android.app.AlertDialog
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.RadioButton
import android.widget.RadioGroup
import android.widget.ScrollView
import android.widget.TextView

/**
 * Debug builds only: a made-up exam of an app's own views, no web page, one question a page (ScreenReadTest):
 * the system's radio buttons and check boxes, rows an app draws itself (a letter in a circle that turns
 * blue, nothing that says it is ticked), and fields.
 */
class ExamAppActivity : Activity() {
    private class Q(val type: String, val stem: String, val kind: String, val options: List<String> = listOf())

    private val questions = listOf(
        Q("单选题", "京剧形成的标志性开端事件是（  ）。", "radio", listOf("徽班进京", "汉调入京", "昆曲改良", "梨园行会成立")),
        Q("多选题", "下列属于哺乳动物的是（  ）。", "check", listOf("鲸", "鲨鱼", "蝙蝠")),
        Q("判断题", "月球是恒星。", "rows", listOf("对", "错")),
        Q("多选题", "下列属于我国传统节日的是（  ）。", "rows", listOf("春节", "中秋节", "感恩节")),
        Q("填空题", "中国的首都是____。", "field"),
        Q("简答题", "请写出一年的四个季节。", "field"),
    )
    private var at = 0

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        given.clear()
        handedIn = 0
        show()
    }

    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private fun words(t: String, size: Float = 16f) = TextView(this).apply { text = t; textSize = size; setTextColor(Color.DKGRAY); setPadding(0, dp(6), 0, dp(6)) }
    private fun circle(on: Boolean) = GradientDrawable().apply {
        shape = GradientDrawable.OVAL
        setColor(if (on) Color.rgb(58, 139, 255) else Color.WHITE)
        setStroke(dp(1), if (on) Color.rgb(58, 139, 255) else Color.LTGRAY)
    }

    private fun show() {
        val q = questions[at]
        val page = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(20), dp(48), dp(20), dp(20)); setBackgroundColor(Color.WHITE) }
        page.addView(words("文化常识 单元测验", 18f))
        page.addView(words("${at + 1}/${questions.size}"))
        page.addView(words(q.type, 13f))
        page.addView(words("${at + 1}. ${q.stem}"))
        val picked = sortedSetOf<Char>()
        fun note(c: Char, on: Boolean) { if (on) picked += c else picked -= c; given[at + 1] = picked.joinToString("") }
        when (q.kind) {
            "radio" -> page.addView(RadioGroup(this).apply {
                q.options.forEachIndexed { i, o -> addView(RadioButton(context).apply { id = i + 1; text = "${'A' + i}. $o"; setOnCheckedChangeListener { _, on -> note('A' + i, on) } }) }
            })
            "check" -> q.options.forEachIndexed { i, o -> page.addView(CheckBox(this).apply { text = "${'A' + i}. $o"; setOnCheckedChangeListener { _, on -> note('A' + i, on) } }) }
            "rows" -> {
                val letters = mutableListOf<TextView>()
                q.options.forEachIndexed { i, o ->
                    val letter = TextView(this).apply { text = "${'A' + i}"; gravity = Gravity.CENTER; background = circle(false); setTextColor(Color.GRAY) }
                    letters += letter
                    page.addView(LinearLayout(this).apply {
                        gravity = Gravity.CENTER_VERTICAL
                        setPadding(0, dp(9), 0, dp(9))
                        addView(letter, LinearLayout.LayoutParams(dp(32), dp(32)).apply { marginEnd = dp(14) })
                        addView(words(o))
                        setOnClickListener {
                            val several = q.type == "多选题"
                            val on = !(several && ('A' + i) in picked)
                            if (!several) { picked.clear(); letters.forEach { it.background = circle(false); it.setTextColor(Color.GRAY) } }
                            letter.background = circle(on)
                            letter.setTextColor(if (on) Color.WHITE else Color.GRAY)
                            note('A' + i, on)
                        }
                    }, LinearLayout.LayoutParams(-1, -2))
                }
            }
            else -> page.addView(EditText(this).apply {
                hint = "请输入答案"
                addTextChangedListener(object : android.text.TextWatcher {
                    override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                    override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                    override fun afterTextChanged(s: android.text.Editable?) { given[at + 1] = s.toString() }
                })
            })
        }
        val last = at == questions.size - 1
        val foot = LinearLayout(this).apply { setPadding(0, dp(24), 0, 0) }
        fun go(t: String, view: TextView, to: () -> Unit) = foot.addView(view.apply { text = t; gravity = Gravity.CENTER; textSize = 16f; setOnClickListener { to() } }, LinearLayout.LayoutParams(0, dp(48), 1f))
        if (at > 0) go("上一题", TextView(this)) { at--; show() }
        if (!last) go("下一题", TextView(this)) { at++; show() }
        else go("交卷", Button(this)) {
            AlertDialog.Builder(this).setMessage("确定交卷吗？").setNegativeButton("取消", null)
                .setPositiveButton("确定") { _, _ -> handedIn++; setContentView(words("交卷成功", 24f).apply { setPadding(dp(20), dp(80), 0, 0) }) }.show()
        }
        page.addView(foot)
        setContentView(ScrollView(this).apply { addView(page as View) })
    }

    companion object {
        /** What was answered, by question number, and how often it was handed in. */
        val given = java.util.concurrent.ConcurrentHashMap<Int, String>()
        @Volatile var handedIn = 0
    }
}
