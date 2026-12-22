import SwiftUI

/// A dialog of the run answers by itself after this many seconds, so that the run goes on.
private let answerAfter = 60

/// A dimmed layer with a card.
private struct Modal<Content: View>: View {
    let title: String
    @ViewBuilder var content: Content

    var body: some View {
        ZStack {
            Color.black.opacity(0.45).ignoresSafeArea()
            VStack(alignment: .leading, spacing: Theme.gap) {
                Text(title).font(.headline).foregroundStyle(Theme.text)
                content
            }
            .padding(20)
            .panel()
            .frame(maxWidth: 460)
            .padding(20)
        }
        .accessibilityAddTraits(.isModal)
    }
}

private struct Buttons: View {
    let yes: String
    var no = "取消"
    let confirm: () -> Void
    let cancel: () -> Void

    var body: some View {
        HStack(spacing: 8) {
            Spacer()
            if !no.isEmpty { Button(no, action: cancel).buttonStyle(Btn(kind: .ghost)) }
            Button(yes, action: confirm).buttonStyle(Btn(kind: .primary))
        }
    }
}

/// Counts down and then does it.
private struct Countdown: ViewModifier {
    @Binding var left: Int
    let end: () -> Void

    func body(content: Content) -> some View {
        content.task {
            while left > 0 {
                try? await Task.sleep(for: .seconds(1))
                if Task.isCancelled { return }
                left -= 1
            }
            end()
        }
    }
}

/// Courses to tick; nothing ticked: all of them.
private struct CourseList: View {
    let courses: [CourseItem]
    @Binding var picked: Set<String>

    var body: some View {
        Hint("不勾选则学习全部课程。同一课程有多个班级时会分别完成。")
        ScrollView {
            LazyVStack(spacing: 6) {
                ForEach(courses) { c in
                    let on = picked.contains(c.courseId)
                    Button { if on { picked.remove(c.courseId) } else { picked.insert(c.courseId) } } label: {
                        HStack(spacing: 8) {
                            Tick(on: on)
                            VStack(alignment: .leading, spacing: 1) {
                                Text(c.title).font(.subheadline).foregroundStyle(Theme.text)
                                Text("ID " + c.courseId).font(.caption2).foregroundStyle(Theme.faint)
                            }
                            .leading()
                        }
                        .padding(8)
                        .panel(on ? Theme.accentSoft : Theme.surfaceAlt, border: on ? Theme.accent : Theme.border, radius: Theme.radius)
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(on ? .isSelected : [])
                }
            }
        }
        .frame(maxHeight: 380)
        .fixedSize(horizontal: false, vertical: true)
    }
}

/// After 识别课程.
private struct PickerDialog: View {
    @State private var picked = Set(Settings.shared.courseIds)

    var body: some View {
        Modal(title: "选择要学习的课程") {
            CourseList(courses: Prefs.shared.courses, picked: $picked)
            Buttons(yes: "确定") {
                Settings.shared["common.course_list"] = picked.sorted().joined(separator: ",")
                Nav.shared.dialog = nil
            } cancel: { Nav.shared.dialog = nil }
        }
    }
}

/// The run asks which courses.
private struct RunCourses: View {
    let courses: [CourseItem]
    @State private var picked = Set<String>()

    var body: some View {
        Modal(title: "选择要学习的课程") {
            CourseList(courses: courses, picked: $picked)
            Buttons(yes: "开始", no: "停止运行") {
                Run.shared.answer(picked.sorted().joined(separator: ","))
            } cancel: { Run.shared.stop() }
        }
    }
}

/// The run asks yes or no.
private struct RunPrompt: View {
    let text: String
    @State private var left = answerAfter

    var body: some View {
        Modal(title: "需要确认") {
            Text(text).font(.subheadline).foregroundStyle(Theme.text)
            Buttons(yes: "继续（\(left)）", no: "不继续") { Run.shared.answer("y") } cancel: { Run.shared.answer("n") }
        }
        .modifier(Countdown(left: $left) { Run.shared.answer("y") })
    }
}

private struct ManualDialog: View {
    @State private var left = answerAfter

    var body: some View {
        Modal(title: "有内容需要手动完成") {
            Hint("下面的内容程序无法自动完成，需要你到超星手动完成：")
            ScrollView {
                VStack(spacing: 6) {
                    ForEach(Run.shared.manual) { t in
                        VStack(alignment: .leading, spacing: 2) {
                            Text((t.kind ?? "") + (t.name.map { $0.isEmpty ? "" : "「\($0)」" } ?? "")).font(.subheadline).foregroundStyle(Theme.text)
                            Hint((t.course ?? "") + " / " + (t.chapter ?? ""), Theme.faint)
                        }
                        .leading()
                        .padding(10)
                        .background(Theme.surfaceAlt, in: .rect(cornerRadius: Theme.radius))
                    }
                }
            }
            .frame(maxHeight: 360)
            .fixedSize(horizontal: false, vertical: true)
            Buttons(yes: "知道了（\(left)）", no: Run.shared.pushConfigured ? "" : "设置通知") {
                Run.shared.manualOpen = false
            } cancel: {
                Run.shared.manualOpen = false
                Nav.shared.settings("notify")
            }
        }
        .modifier(Countdown(left: $left) { Run.shared.manualOpen = false })
    }
}

private struct FeedbackDialog: View {
    @Environment(\.openURL) private var open
    @State private var text = ""
    @State private var log = true

    var body: some View {
        Modal(title: "反馈问题") {
            Hint("写下遇到的问题，会打开 GitHub 的反馈页面并填好，你在网页上看过、改好后再提交。")
            TextField("遇到了什么问题，在哪一步，原本希望怎样", text: $text, axis: .vertical)
                .lineLimit(4...8)
                .font(.subheadline)
                .padding(10)
                .panel(Theme.surfaceAlt, radius: Theme.radius)
            Button { log.toggle() } label: {
                HStack(spacing: 8) {
                    Tick(on: log)
                    Text("附上最近一次运行的警告和错误（账号已打码，密码和 Key 已隐藏，可能含课程和章节名称）")
                        .font(.footnote).foregroundStyle(Theme.text).multilineTextAlignment(.leading)
                }
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(log ? .isSelected : [])
            Hint("还会附上版本、系统和答题相关设置（服务商、模型、答题模式等），不含账号、密码和 API Key。")
            Buttons(yes: "打开反馈页面") {
                Nav.shared.dialog = nil
                let r = Core.read(Link.self, Core.call("feedback", [Settings.shared.json, text, log ? "1" : ""]))
                if let url = r.flatMap({ URL(string: $0.url) }) { open(url) }
            } cancel: { Nav.shared.dialog = nil }
        }
    }
}

/// The one dialog that is open. The run's questions come before the user's own.
struct Dialogs: View {
    var body: some View {
        let run = Run.shared
        Group {
            if let courses = run.courses {
                RunCourses(courses: courses)
            } else if !run.prompt.isEmpty {
                RunPrompt(text: run.prompt).id(run.prompt)
            } else if run.manualOpen {
                ManualDialog()
            } else if let d = Nav.shared.dialog {
                switch d {
                case .picker: PickerDialog()
                case .feedback: FeedbackDialog()
                }
            }
        }
        .transition(.opacity)
    }
}
