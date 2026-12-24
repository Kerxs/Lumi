import SwiftUI

/// The SF Symbol of a section: in the menu, and above its cards.
let sectionIcons = [
    "account": "person", "run": "slider.horizontal.3", "auto": "checkmark.circle", "tiku": "book", "answer": "checklist",
    "notify": "bell", "ui": "paintpalette", "data": "lock.shield", "update": "arrow.down.circle", "about": "info.circle",
]

/// 设置: a menu, and its pages.
struct SettingsView: View {
    private var settings: Settings { .shared }
    private var prefs: Prefs { .shared }

    private struct Entry: Identifiable {
        let id: String
        let title: String
        let page: Nav.Page
        let text: String
    }

    private var menu: [(String, [Entry])] {
        let s = settings.form.summaries
        return [
            ("账号与运行", [
                Entry(id: "account", title: "账号", page: .account, text: s.account),
                Entry(id: "run", title: "运行参数", page: .run, text: settings.courseText + " · 1 倍速"),
            ]),
            ("任务", [
                Entry(id: "auto", title: "自动完成", page: .group("auto"), text: s.auto),
                Entry(id: "tiku", title: "答题来源", page: .group("tiku"), text: s.tiku),
                Entry(id: "answer", title: "答题", page: .group("answer"), text: s.answer),
                Entry(id: "notify", title: "通知推送", page: .group("notify"), text: s.notify),
            ]),
            ("应用", [
                Entry(id: "ui", title: "外观与动画", page: .looks, text: prefs.summary),
                Entry(id: "data", title: "数据与隐私", page: .data, text: "导出 / 清除日志、账号数据、反馈"),
                Entry(id: "update", title: "检查更新", page: .update,
                      text: "当前 " + shownVersion + (Updates.shared.found == nil ? "" : " · 有新版本")),
                Entry(id: "about", title: "关于", page: .about, text: "Lumi 课光 " + Updates.shared.label),
            ]),
        ]
    }

    private func line(_ e: Entry) -> some View {
        NavigationLink(value: e.page) {
            MenuLine(title: e.title, text: e.text, icon: sectionIcons[e.id] ?? "", alert: settings.alerts.contains(e.id))
        }
        .buttonStyle(RowPress())
        .accessibilityIdentifier("menu-" + e.id)
    }

    var body: some View {
        @Bindable var nav = Nav.shared
        NavigationStack(path: $nav.pages) {
            PageBody {
                VStack(alignment: .leading, spacing: 2) {
                    Text("设置").font(.title2.bold()).foregroundStyle(Theme.text)
                    Hint("修改后自动保存")
                }
                .padding(.horizontal, 4)
                ForEach(menu, id: \.0) { title, entries in
                    Card(title: title) {
                        Options { ForEach(entries) { line($0) } }
                    }
                }
                if Run.shared.running {
                    Hint("正在运行的任务使用开始时的设置，修改在下次开始时生效。").padding(.horizontal, 8)
                }
            }
            .toolbar(.hidden, for: .navigationBar)
            .navigationDestination(for: Nav.Page.self) { SettingsPage(page: $0).navigationBarTitleDisplayMode(.inline) }
        }
        .tint(Theme.accent)
    }
}

/// "1.2.0 Beta4"
@MainActor var shownVersion: String { Core.version.replacingOccurrences(of: "-", with: " ") }

struct SettingsPage: View {
    let page: Nav.Page

    var body: some View {
        switch page {
        case .account:
            PageBody {
                Card(title: "超星账号", subtitle: "账号、密码和 cookies 加密保存在本应用的私有目录", icon: "person") { AccountFields() }
            }
            .navigationTitle("账号")
        case .run: RunParams()
        case .group(let id):
            PageBody {
                GroupCard(id: id, titled: false)
                if id == "notify" {
                    Card {
                        Cell {
                            Button("允许系统通知") {
                                Task { Nav.shared.say(await Notices.ask() ? "系统通知已允许" : "请在系统设置 → 通知里允许 Lumi 课光 发送通知") }
                            }
                            .buttonStyle(Btn(full: true))
                        }
                    }
                }
            }
            .navigationTitle(["auto": "自动完成", "tiku": "答题来源", "answer": "答题", "notify": "通知推送"][id] ?? "")
        case .looks: LooksPage()
        case .data: DataPage()
        case .update: UpdatePage()
        case .about: AboutPage()
        case .services(let backup): ServicesPage(backup: backup)
        case .region(let id, let backup): RegionPage(id: id, backup: backup)
        case .lan: LanPage()
        case .backup(let i): BackupPage(index: i)
        }
    }
}

struct AccountFields: View {
    @State private var hasCookies = FileManager.default.fileExists(atPath: Core.paths.cookies.path)
    @State private var picking = false

    private func take(_ file: URL) throws {
        let ours = file.startAccessingSecurityScopedResource()
        defer { if ours { file.stopAccessingSecurityScopedResource() } }
        let size = try file.resourceValues(forKeys: [.fileSizeKey]).fileSize ?? 0
        if size > 512 * 1024 { return Nav.shared.say("文件太大，不像 cookies.txt") }
        try Data(contentsOf: file).write(to: Core.paths.cookies, options: .atomic)
        hasCookies = true
        Settings.shared.refresh()
        Nav.shared.say("已导入 cookies.txt")
    }

    var body: some View {
        Fields(fields: Settings.shared.basic("common.use_cookies", "common.username", "common.password"))
        if Settings.shared.isOn("common.use_cookies") {
            Rule()
            Cell(top: Theme.row) {
                Hint(hasCookies ? "已导入 cookies.txt。开启后账号密码不参与登录。" : "还没有 cookies.txt，请先导入。",
                     hasCookies ? Theme.success : Theme.warning)
                Button(hasCookies ? "重新导入 cookies.txt" : "导入 cookies.txt") { picking = true }
                    .buttonStyle(Btn(full: true))
                    .fileImporter(isPresented: $picking, allowedContentTypes: [.plainText, .data]) { r in
                        do {
                            try take(r.get())
                        } catch {
                            Nav.shared.say("导入失败，请重新选择文件")
                        }
                    }
            }
        }
    }
}

private struct RunParams: View {
    private var settings: Settings { .shared }

    var body: some View {
        PageBody {
            Card(title: "课程", subtitle: "留空则开始运行时选择", icon: "books.vertical") {
                Cell(bottom: Theme.row) {
                    Text(settings.courseText).font(.footnote).foregroundStyle(Theme.text)
                    Button(settings.detecting ? "正在识别课程…" : "识别课程") {
                        Task { if await settings.detect() { Nav.shared.dialog = .picker } }
                    }
                    .buttonStyle(Btn(full: true))
                    .disabled(settings.detecting || Run.shared.running)
                    Hint(settings.detectError, Theme.danger)
                }
                Fields(fields: settings.basic("common.course_list"), follows: true)
            }
            Card(title: "运行", subtitle: "并行和重试", icon: sectionIcons["run"] ?? "") {
                Cell(top: Theme.row, bottom: Theme.row) { Hint("视频统一按 1 倍速完整观看，看完并经平台确认后即完成。") }
                Fields(fields: settings.basic("common.jobs", "common.retry_interval", "common.notopen_action"), follows: true)
            }
        }
        .navigationTitle("运行参数")
    }
}

struct TelemetrySwitch: View {
    var body: some View {
        SwitchRow(label: "发送匿名统计", hint: "关闭后立即停止，并删除本机还没发送的数据",
                  on: Binding { Settings.shared["common.telemetry"] != "false" } set: {
                      Settings.shared["common.telemetry"] = $0 ? "true" : "false"
                      Settings.shared.save()
                      if !$0 { Core.call("clearStats") }
                  })
    }
}

private struct DataPage: View {
    private enum Ask: Identifiable {
        case logs, account, reset
        var id: Self { self }
    }

    private struct Zip: Identifiable {
        let url: URL
        var id: URL { url }
    }

    @State private var size = "…"
    @State private var ask: Ask?
    @State private var zip: Zip?

    private func words(_ a: Ask) -> (title: String, text: String, yes: String) {
        switch a {
        case .logs: ("清除运行日志", "将删除保存的运行日志文件，界面里的日志也会清空。", "清除")
        case .account: ("清除账号数据", "将清除保存的账号、密码和 cookies.txt，并关闭 cookies 登录。清除后需要重新填写账号才能运行。", "清除")
        case .reset: ("恢复默认设置", "除账号外的设置都会恢复为默认值。", "恢复")
        }
    }

    private func perform(_ a: Ask) {
        switch a {
        case .logs:
            let n = Core.call("clearLogs")
            Run.shared.clearLogs()
            Nav.shared.say("已清除运行日志（\(n) 个文件）")
        case .account:
            Settings.shared.save() // nothing may be written after the clearing
            Core.call("clearAccountData", [Core.paths.config])
            Settings.shared.load()
            Nav.shared.say("已清除账号、密码和 cookies")
        case .reset:
            Settings.shared.save()
            let why = Core.call("resetConfig", [Core.paths.config, Core.paths.template])
            Settings.shared.load()
            Nav.shared.say(why.isEmpty ? "已恢复默认设置（账号信息保留）" : why)
        }
    }

    private var logs: some View {
        Card(title: "运行日志", subtitle: "当前占用 \(size)。账号已打码、密码和 Key 已隐藏，但可能包含课程和章节名称", icon: "doc.text") {
            Cell {
                Button("导出日志") {
                    Task {
                        let path = await Core.later("exportLogs", [URL.cachesDirectory.appending(path: "shared").path])
                        if path.isEmpty { Nav.shared.say("还没有运行日志") } else { zip = Zip(url: URL(filePath: path)) }
                    }
                }
                .buttonStyle(Btn(kind: .primary, full: true))
                Button("清除日志") { ask = .logs }.buttonStyle(Btn(full: true))
            }
        }
    }

    var body: some View {
        let running = Run.shared.running
        PageBody {
            logs
            Card(title: "账号数据", subtitle: "清除保存的账号、密码和 cookies", icon: "person") {
                Cell {
                    Button("清除账号数据") { ask = .account }.buttonStyle(Btn(kind: .danger, full: true)).disabled(running)
                }
            }
            Card(title: "恢复默认设置", subtitle: "答题、推送等设置恢复默认，账号信息保留", icon: "arrow.counterclockwise") {
                Cell { Button("恢复默认设置") { ask = .reset }.buttonStyle(Btn(full: true)).disabled(running) }
            }
            Card(title: "匿名使用统计", subtitle: "只统计数字（各类任务成功 / 失败次数和耗时、错误类型、内存、版本），不含账号、课程、题目和日志；默认开启",
                 icon: "chart.bar") {
                TelemetrySwitch()
            }
            Card(title: "反馈问题", subtitle: "写下问题，自动附上版本、系统、答题设置和最近一次运行的错误，打开 GitHub 反馈页面由你提交",
                 icon: "exclamationmark.bubble") {
                Cell { Button("反馈问题") { Nav.shared.dialog = .feedback }.buttonStyle(Btn(full: true)) }
            }
            if running { Hint("任务运行中，停止后才能清除账号数据或恢复默认设置。").padding(.horizontal, 8) }
        }
        .navigationTitle("数据与隐私")
        .task { size = Core.read(DataStats.self, await Core.later("dataStats"))?.logSize ?? "" }
        .sheet(item: $zip) { ShareSheet(file: $0.url).presentationDetents([.medium, .large]) }
        .alert(ask.map { words($0).title } ?? "", isPresented: Binding { ask != nil } set: { if !$0 { ask = nil } }, presenting: ask) { a in
            Button(words(a).yes, role: .destructive) { perform(a) }
            Button("取消", role: .cancel) {}
        } message: { Text(words($0).text) }
    }
}

private struct UpdatePage: View {
    var body: some View {
        @Bindable var prefs = Prefs.shared
        @Bindable var updates = Updates.shared
        PageBody {
            Card(title: "Lumi 课光 " + shownVersion, subtitle: "从 GitHub Releases 检查新版本", icon: sectionIcons["update"] ?? "") {
                SwitchRow(label: "启动时自动检查更新", hint: "有新版本时提示", on: $prefs.autoUpdate)
                Rule()
                Cell {
                    Hint(updates.text)
                    if let f = updates.found {
                        Banner(text: "有新版本 \(f.version)，点这里查看", warn: false) { updates.asking = true }
                    }
                    Button("检查更新") { Task { await updates.check(byUser: true) } }
                        .buttonStyle(Btn(kind: .primary, full: true))
                        .disabled(updates.busy)
                    Hint("系统不允许应用自己更新：下载新的 ipa 后，用与安装时相同的方法和 Apple ID 签名并安装，设置会保留。")
                }
            }
        }
        .navigationTitle("检查更新")
    }
}

private struct AboutPage: View {
    @Environment(\.openURL) private var open

    var body: some View {
        PageBody {
            Card(title: "Lumi 课光 " + Updates.shared.label, subtitle: "iPhone 和 iPad 版", icon: sectionIcons["about"] ?? "") {
                Cell {
                    Text("基于开源项目 Samueli924/chaoxing，遵循 GPL-3.0 协议，禁止用于盈利；与课程平台官方无任何关联。")
                        .font(.footnote).foregroundStyle(Theme.text)
                    Button("项目主页") { open(URL(string: "https://github.com/Kerxs/Lumi")!) }.buttonStyle(Btn(full: true))
                    Button("原仓库") { open(URL(string: "https://github.com/Samueli924/chaoxing")!) }.buttonStyle(Btn(full: true))
                    Button("重新打开开始引导") { Nav.shared.guide = true }.buttonStyle(Btn(full: true))
                }
            }
        }
        .navigationTitle("关于")
    }
}
