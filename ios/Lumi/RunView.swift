import SwiftUI

/// 课程任务: on a wide window the pictures are beside the controls, on a phone behind tabs.
struct RunView: View {
    @State private var pane = "tasks"

    var body: some View {
        GeometryReader { g in
            if g.size.width >= 840 {
                HStack(alignment: .top, spacing: Theme.gap) {
                    VStack(spacing: Theme.gap) {
                        Controls()
                        Segmented(options: [("tasks", "任务"), ("log", "日志")], value: Binding { pane == "log" ? "log" : "tasks" } set: { pane = $0 })
                        if pane == "log" { LogPane() } else { ScrollView { TaskPane() } }
                    }
                    ScrollView {
                        VStack(spacing: Theme.gap) {
                            VideoPane()
                            WorkPane()
                        }
                    }
                }
                .padding(Theme.pad)
                .frame(maxHeight: .infinity, alignment: .top)
            } else {
                ScrollView {
                    VStack(spacing: Theme.gap) {
                        Controls()
                        Segmented(options: [("tasks", "任务"), ("video", "视频"), ("work", "答题"), ("log", "日志")], value: $pane)
                        switch pane {
                        case "video": VideoPane()
                        case "work": WorkPane()
                        case "log": LogPane().frame(height: 460)
                        default: TaskPane()
                        }
                    }
                    .padding(Theme.pad)
                }
            }
        }
        .background(Theme.bg)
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
                Pill(kind: run.kind, text: run.status)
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
            .padding(.leading, 12).padding(.trailing, 10).padding(.vertical, 10)
            .panel()
            if !run.manual.isEmpty {
                Banner(text: "有 \(run.manual.count) 项内容需要手动完成（文档、阅读、问卷等），点这里查看", warn: false) { run.manualOpen = true }
            }
            HStack(spacing: 8) {
                Tile(label: "当前课程", value: run.course)
                Tile(label: "当前章节", value: run.chapter)
            }
            HStack(spacing: 8) {
                Tile(label: "已完成任务", value: "\(run.finished)")
                Tile(label: "运行时长", value: clock)
            }
        }
    }
}

private struct TaskPane: View {
    private func look(_ r: TaskRow) -> (text: String, color: Color) {
        switch r.state {
        case "done": ("已完成", Theme.success)
        case "pending": ("待确认", Theme.warning)
        case "failed": ("未完成，稍后重试", Theme.muted)
        default: (r.total.isEmpty ? "进行中" : r.done + " / " + r.total, Theme.accent)
        }
    }

    var body: some View {
        let rows = Run.shared.progress
        if rows.isEmpty {
            Empty("还没有音视频任务")
        } else {
            VStack(alignment: .leading, spacing: 12) {
                Hint("音视频任务　\(rows.filter { $0.state == "done" }.count) / \(rows.count) 已完成")
                LazyVStack(spacing: 12) {
                    ForEach(rows) { r in
                        VStack(spacing: 6) {
                            HStack {
                                Text(r.name).font(.footnote).foregroundStyle(Theme.text).lineLimit(1).leading()
                                Text(look(r).text).font(.caption).foregroundStyle(Theme.muted)
                            }
                            Bar(percent: Double(r.percent), color: look(r).color)
                        }
                        .accessibilityElement(children: .combine)
                    }
                }
            }
            .padding(14)
            .panel()
        }
    }
}

private struct Pager: View {
    let at: Int
    let count: Int
    let step: (Int) -> Void

    var body: some View {
        if count > 1 {
            HStack(spacing: 4) {
                Button("上一个", systemImage: "chevron.left") { step(-1) }
                Text("\(at + 1)/\(count)").font(.caption).foregroundStyle(Theme.muted)
                Button("下一个", systemImage: "chevron.right") { step(1) }
            }
            .labelStyle(.iconOnly)
            .buttonStyle(.borderless)
            .tint(Theme.muted)
        }
    }
}

private struct VideoPane: View {
    private var run: Run { .shared }

    var body: some View {
        @Bindable var prefs = Prefs.shared
        VStack(spacing: 8) {
            Segmented(options: [("single", "普通"), ("grid", "网格"), ("off", "关闭")], value: $prefs.preview)
            if prefs.preview == "off" {
                Empty("预览已关闭：不加载视频和题目，更省电省内存；任务照常运行")
            } else if run.videos.isEmpty || !run.foreground {
                Empty(run.running ? "等待视频任务…" : "运行后在这里显示当前视频（静音）")
            } else if prefs.preview == "grid" && run.videos.count > 1 {
                Card(title: "\(run.videos.count) 个视频同时预览", subtitle: "静音预览，不可操作") {
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 150), spacing: 6)], spacing: 6) {
                        ForEach(run.videos) { v in
                            VStack(alignment: .leading, spacing: 2) {
                                VideoTile(item: v)
                                Text(v.title).font(.caption2).foregroundStyle(Theme.faint).lineLimit(1)
                            }
                        }
                    }
                }
            } else if let v = run.videos.first(where: { $0.title == run.video }) {
                Card(title: v.title.isEmpty ? "超星视频" : v.title, subtitle: "静音预览，不可操作") {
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
                    ForEach(w.questions) { QuestionCard(q: $0, searching: w.phase == "questions") }
                }
            }
        } else {
            Empty("章节检测出现时在这里显示题目和答案")
        }
    }
}

private struct QuestionCard: View {
    let q: Question
    let searching: Bool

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

    private func line(_ text: String, on: Bool, color: Color = Theme.text) -> some View {
        Text(text).font(.footnote).foregroundStyle(color).leading()
            .padding(.horizontal, 10).padding(.vertical, 8)
            .panel(on ? Theme.accentSoft : Theme.surface, border: on ? Theme.accent : Theme.border, radius: 6)
            .accessibilityAddTraits(on ? .isSelected : [])
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 8) {
                Text("\(q.index).").font(.subheadline.weight(.medium)).foregroundStyle(Theme.text)
                Tag(text: type, front: Theme.accent, back: Theme.accentSoft)
                Spacer()
                source
            }
            Text(q.title).font(.subheadline).foregroundStyle(Theme.text)
            if options.isEmpty {
                line(q.answer.isEmpty ? (searching ? "查找中…" : "（未填写）") : q.answer, on: !q.answer.isEmpty,
                     color: q.answer.isEmpty ? Theme.faint : Theme.text)
            } else {
                ForEach(Array(options.enumerated()), id: \.offset) { line($1.label, on: $1.on) }
            }
        }
        .padding(12)
        .panel(Theme.surfaceAlt, radius: Theme.radius)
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
