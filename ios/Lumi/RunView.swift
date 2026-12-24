import SwiftUI

/// 课程任务: on a wide window the pictures are beside the controls, on a phone behind tabs.
struct RunView: View {
    @State private var pane = "tasks"
    private var at: Int { ["tasks", "video", "work", "log"].firstIndex(of: pane) ?? 0 }

    var body: some View {
        GeometryReader { g in
            if g.size.width >= 840 {
                HStack(alignment: .top, spacing: Theme.gap) {
                    VStack(spacing: Theme.gap) {
                        Controls()
                        Segmented(options: [("tasks", "任务"), ("log", "日志")], value: Binding { pane == "log" ? "log" : "tasks" } set: { pane = $0 })
                        Group {
                            if pane == "log" { LogPane() } else { ScrollView { TaskPane() } }
                        }
                        .paging(at)
                    }
                    ScrollView {
                        VStack(spacing: Theme.gap) {
                            VideoPane()
                            WorkPane()
                        }
                    }
                }
                .padding(Theme.pad)
                .padding(.bottom, GlassLook.shared.drawn ? GlassLook.room : 0)
                .frame(maxHeight: .infinity, alignment: .top)
            } else {
                ScrollView {
                    VStack(spacing: Theme.gap) {
                        Controls()
                        Segmented(options: [("tasks", "任务"), ("video", "视频"), ("work", "答题"), ("log", "日志")], value: $pane)
                        Group {
                            switch pane {
                            case "video": VideoPane()
                            case "work": WorkPane()
                            case "log": LogPane().frame(height: 460)
                            default: TaskPane()
                            }
                        }
                        .paging(at)
                    }
                    .padding(Theme.pad)
                    .underGlass()
                }
            }
        }
        .background(Theme.bg)
        .bars()
    }
}

private struct Controls: View {
    private var run: Run { .shared }
    private var settings: Settings { .shared }

    private var clock: String {
        let s = run.seconds
        return run.running ? String(format: "%02d:%02d:%02d", s / 3600, s / 60 % 60, s % 60) : ""
    }

    var body: some View {
        VStack(spacing: Theme.gap) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("课程任务").font(.title2.bold()).foregroundStyle(Theme.text)
                    Hint("开始、暂停和查看任务进度")
                }
                .leading()
                Pill(kind: run.kind, text: run.status, breathes: run.kind == .running)
            }
            if !settings.problem.isEmpty {
                Banner(text: settings.problem + "。点这里去设置。") { Nav.shared.settings(settings.alerts.first ?? "account") }
            }
            HStack(spacing: 8) {
                Button(run.starting ? "正在启动…" : "开始运行") { Nav.shared.say(run.start()) }
                    .buttonStyle(Btn(kind: .primary, full: true))
                    .disabled(run.running || run.starting)
                Button(run.paused ? "继续" : "暂停") { run.pause(!run.paused) }
                    .buttonStyle(Btn(kind: run.paused ? .primary : .warning, full: true))
                    .disabled(!run.running || run.stopping)
                Button(run.stopping ? "正在停止…" : "停止") { run.stop() }
                    .buttonStyle(Btn(kind: .danger, full: true))
                    .disabled(!run.running || run.stopping)
            }
            if run.running && !Background.shared.active {
                Hint("请让 Lumi 课光 留在屏幕上：切到后台或锁屏可能暂停任务，回来后自动继续。").leading()
            }
            HStack(spacing: 10) {
                VStack(alignment: .leading, spacing: 2) {
                    Hint("课程")
                    Text(settings.courseText).font(.footnote).foregroundStyle(Theme.text).lineLimit(1)
                }
                .leading()
                Button(settings.detecting ? "识别中…" : "识别课程") {
                    Task {
                        if await settings.detect() {
                            Nav.shared.dialog = .picker
                        } else {
                            Nav.shared.say("识别课程失败：" + settings.detectError)
                        }
                    }
                }
                .buttonStyle(Btn())
                .disabled(settings.detecting || run.running)
            }
            .padding(.leading, Theme.pad).padding(.trailing, 10).padding(.vertical, 10)
            .panel()
            if !run.manual.isEmpty {
                Banner(text: "有 \(run.manual.count) 项内容需要手动完成（文档、阅读、问卷等），点这里查看", warn: false) { run.manualOpen = true }
            }
            HStack(spacing: 8) {
                Tile(label: "当前课程", icon: "book", value: run.course)
                Tile(label: "当前章节", icon: "list.bullet.rectangle", value: run.chapter, after: 0.06)
            }
            HStack(spacing: 8) {
                Tile(label: "已完成任务", icon: "checkmark.circle", value: "", count: run.finished, after: 0.12)
                Tile(label: "运行时长", icon: "clock", value: clock, flashes: false, after: 0.18)
            }
        }
        .animation(Theme.motion(0.24), value: settings.problem.isEmpty)
        .animation(Theme.motion(0.24), value: run.manual.isEmpty)
        .animation(Theme.motion(0.24), value: run.running)
    }
}

private struct TaskPane: View {
    var body: some View {
        let rows = Run.shared.progress
        if rows.isEmpty {
            Empty("还没有音视频任务")
        } else {
            let done = rows.filter { $0.state == "done" }.count
            Card(title: "音视频任务", subtitle: "\(done) / \(rows.count) 已完成", icon: "video") {
                Cell {
                    LazyVStack(spacing: 14) {
                        ForEach(rows) { TaskLine(row: $0) }
                    }
                }
            }
        }
    }
}

private struct TaskLine: View {
    let row: TaskRow

    private var look: (text: String, color: Color) {
        switch row.state {
        case "done": ("已完成", Theme.success)
        case "pending": ("待确认", Theme.warning)
        case "failed": ("未完成，稍后重试", Theme.muted)
        default: (row.total.isEmpty ? "进行中" : row.done + " / " + row.total, Theme.accent)
        }
    }

    var body: some View {
        VStack(spacing: 6) {
            HStack {
                Text(row.name).font(.footnote).foregroundStyle(Theme.text).lineLimit(1).leading()
                Text(look.text).font(.caption).foregroundStyle(Theme.muted)
            }
            Bar(percent: Double(row.percent), color: look.color)
        }
        .accessibilityElement(children: .combine)
    }
}

private struct Pager: View {
    let at: Int
    let count: Int
    let step: (Int) -> Void

    private func arrow(_ name: String, _ icon: String, _ by: Int) -> some View {
        Button { step(by) } label: {
            Image(systemName: icon).font(.subheadline).foregroundStyle(Theme.muted)
                .frame(width: 44, height: 44)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(name)
    }

    var body: some View {
        if count > 1 {
            HStack(spacing: 0) {
                arrow("上一个", "chevron.left", -1)
                Text("\(at + 1)/\(count)").font(.caption).foregroundStyle(Theme.muted)
                arrow("下一个", "chevron.right", 1)
            }
        }
    }
}

private struct VideoPane: View {
    private var run: Run { .shared }

    var body: some View {
        @Bindable var prefs = Prefs.shared
        VStack(spacing: Theme.gap) {
            Segmented(options: [("single", "普通"), ("grid", "网格"), ("off", "关闭")], value: $prefs.preview)
            if prefs.preview == "off" {
                Empty("预览已关闭：不加载视频和题目，更省电省内存；任务照常运行")
            } else if run.videos.isEmpty || !run.foreground {
                Empty(run.running ? "等待视频任务…" : "运行后在这里显示当前视频（静音）")
            } else if prefs.preview == "grid" && run.videos.count > 1 {
                Card(title: "\(run.videos.count) 个视频同时预览", subtitle: "静音预览，不可操作", icon: "video") {
                    Cell(top: Theme.row, bottom: Theme.row) {
                        LazyVGrid(columns: [GridItem(.adaptive(minimum: 140), spacing: 8)], spacing: 8) {
                            ForEach(run.videos) { v in
                                VStack(alignment: .leading, spacing: 2) {
                                    VideoTile(item: v)
                                    Text(v.title).font(.caption2).foregroundStyle(Theme.faint).lineLimit(1)
                                }
                            }
                        }
                    }
                }
            } else if let v = run.videos.first(where: { $0.title == run.video }) {
                Card(title: v.title.isEmpty ? "超星视频" : v.title, subtitle: "静音预览，不可操作", icon: "video") {
                    Cell(top: Theme.row, bottom: Theme.row, spacing: 8) {
                        VideoTile(item: v).id(v.id) // another video gets a player of its own
                        HStack {
                            Hint("与任务进度同步，1 倍速播放。", Theme.faint).leading()
                            Pager(at: run.videos.firstIndex(of: v) ?? 0, count: run.videos.count, step: run.stepVideo)
                        }
                    }
                }
            }
        }
    }
}

private struct WorkPane: View {
    private var run: Run { .shared }

    private func phase(_ p: String) -> (Pill.Kind, String) {
        switch p {
        case "questions": (.paused, "查找答案中")
        case "filled": (.idle, "已填写，准备提交")
        case "submitted": (.running, "已提交")
        case "saved": (.idle, "已保存（未提交）")
        case "failed": (.error, "提交失败")
        default: (.idle, p)
        }
    }

    var body: some View {
        if Prefs.shared.preview == "off" {
            Empty("预览已关闭（在“视频”里可以重新打开）")
        } else if let w = run.shownWork {
            VStack(spacing: 8) {
                HStack(spacing: 6) {
                    VStack(alignment: .leading) {
                        Text(w.title).font(.subheadline.weight(.medium)).foregroundStyle(Theme.text).lineLimit(1)
                        Hint("覆盖率 \(w.coverRate)%")
                    }
                    .leading()
                    Pager(at: run.works.firstIndex { $0.id == w.id } ?? 0, count: run.works.count, step: run.stepWork)
                    Pill(kind: phase(w.phase).0, text: phase(w.phase).1)
                }
                LazyVStack(spacing: 8) {
                    ForEach(Array(w.questions.enumerated()), id: \.element.id) { i, q in
                        QuestionCard(q: q, searching: w.phase == "questions", key: "\(w.id)/\(q.index)/\(q.answer)", place: i)
                    }
                }
            }
        } else {
            Empty("章节检测出现时在这里显示题目和答案")
        }
    }
}

/// The options of an answer light up, a written answer is typed out: once, not again when the card
/// is scrolled back into view.
private struct QuestionCard: View {
    let q: Question
    let searching: Bool
    let key: String
    let place: Int
    /// The key whose answer is out, and how much of it is written.
    @State private var out: String
    @State private var typed: Int
    private static var seen = Set<String>()
    private var revealed: Bool { out == key }

    init(q: Question, searching: Bool, key: String, place: Int) {
        self.q = q
        self.searching = searching
        self.key = key
        self.place = place
        let still = !Prefs.shared.motion || Self.seen.contains(key)
        _out = State(initialValue: still ? key : "")
        _typed = State(initialValue: still ? q.answer.count : 0)
    }

    private func reveal() async {
        let count = q.answer.count
        if !Self.seen.insert(key).inserted || !Prefs.shared.motion {
            typed = count
            out = key
            return
        }
        typed = 0
        try? await Task.sleep(for: .milliseconds(min(place * 120, 600) + 260))
        if Task.isCancelled { return }
        out = key
        while typed < count {
            try? await Task.sleep(for: .milliseconds(min(45, max(16, 1200 / count))))
            if Task.isCancelled { return }
            typed += 1
        }
    }

    private var options: [(label: String, on: Bool)] {
        switch q.type {
        case "judgement":
            return [("正确", q.answer == "true"), ("错误", q.answer == "false")]
        case "single", "multiple":
            let answer = q.answer.uppercased()
            return q.options.split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
                .map { ($0, answer.contains($0.prefix(1).uppercased())) }
        default:
            return []
        }
    }

    private var type: String {
        ["single": "单选题", "multiple": "多选题", "judgement": "判断题", "completion": "填空题", "": "题目"][q.type] ?? "简答题"
    }

    private var source: Tag {
        if searching && q.answer.isEmpty { return Tag(text: "查找中", front: Theme.muted, back: Theme.sunken) }
        if q.source == "cover" {
            return q.origin == "ai" ? Tag(text: "AI匹配", front: Theme.accent, back: Theme.accentSoft)
                : Tag(text: "题库匹配", front: Theme.success, back: Theme.successSoft)
        }
        return Tag(text: "随机作答", front: Theme.warning, back: Theme.warningSoft)
    }

    private var written: some View {
        let none = q.answer.isEmpty, n = revealed ? typed : 0
        let text = none ? (searching ? "查找中…" : "（未填写）") : String(q.answer.prefix(n)) + (n < q.answer.count ? "▍" : "")
        return Text(text)
            .font(.footnote).foregroundStyle(none ? Theme.faint : Theme.text).leading()
            .padding(.horizontal, 12).padding(.vertical, 10)
            .panel(!none && n > 0 ? Theme.accentSoft : Theme.surfaceAlt, radius: Theme.radius)
            .animation(Theme.motion(0.38), value: n > 0)
            .accessibilityLabel(none ? "未填写" : q.answer)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                Text("\(q.index).").font(.subheadline.weight(.medium)).foregroundStyle(Theme.text)
                Tag(text: type, front: Theme.accent, back: Theme.accentSoft)
                Spacer()
                source.opacity(revealed ? 1 : 0).animation(Theme.motion(0.24), value: revealed)
            }
            Text(q.title).font(.subheadline).foregroundStyle(Theme.text)
            if options.isEmpty {
                written
            } else {
                ForEach(Array(options.enumerated()), id: \.offset) { _, o in
                    AnswerLine(text: o.label, picked: o.on, revealed: revealed)
                }
            }
        }
        .padding(14)
        .panel()
        .task(id: key) { await reveal() }
    }
}

/// One option of a question: it lights up when it is the answer.
private struct AnswerLine: View {
    let text: String
    let picked: Bool
    let revealed: Bool

    var body: some View {
        let on = picked && revealed
        HStack(spacing: 8) {
            Image(systemName: on ? "checkmark.circle.fill" : "circle").font(.system(size: 15))
                .foregroundStyle(on ? Theme.accent : Theme.faint)
                .scaleEffect(on ? 1 : 0.92)
                .animation(Theme.motion(0.24, Theme.back), value: on)
            Text(text).font(.footnote).foregroundStyle(Theme.text).leading()
        }
        .padding(.horizontal, 12).padding(.vertical, 10)
        .panel(on ? Theme.accentSoft : Theme.surfaceAlt, radius: Theme.radius)
        .animation(Theme.motion(0.38), value: on)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(picked ? .isSelected : [])
    }
}

private struct LogPane: View {
    private var run: Run { .shared }
    @State private var level = "ALL"

    private var shown: [Run.Line] {
        run.logs.filter {
            switch level {
            case "INFO": ["INFO", "SUCCESS", "DEBUG"].contains($0.level)
            case "WARNING": $0.level == "WARNING"
            case "ERROR": ["ERROR", "CRITICAL"].contains($0.level)
            default: true
            }
        }
    }

    var body: some View {
        let lines = shown
        VStack(spacing: 10) {
            Segmented(options: [("ALL", "全部"), ("INFO", "信息"), ("WARNING", "警告"), ("ERROR", "错误")], value: $level)
            HStack(spacing: 8) {
                Button("复制") {
                    UIPasteboard.general.string = lines.map { ($0.time.isEmpty ? "" : $0.time + " ") + "[\($0.level)] \($0.message)" }.joined(separator: "\n")
                    Nav.shared.say("已复制")
                }
                .buttonStyle(Btn(full: true))
                Button("清空") { run.clearLogs() }.buttonStyle(Btn(full: true))
            }
            .disabled(run.logs.isEmpty)
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 6) {
                    ForEach(lines) { l in
                        HStack(alignment: .top, spacing: 8) {
                            if !l.time.isEmpty {
                                Text(l.time.suffix(12).prefix(8)).foregroundStyle(Theme.faint)
                            }
                            Text(l.message).foregroundStyle(Theme.level(l.level)).textSelection(.enabled).leading()
                        }
                        .font(.caption.monospaced())
                    }
                }
            }
            .defaultScrollAnchor(.bottom) // new lines are followed while the end is in view
        }
        .padding(12)
        .panel()
    }
}
