import SwiftUI

/// Raise when the guide gets a new page; and when the statement changes, `statement`.
enum GuideVersion {
    static let guide = 1
    static let statement = 1
}

/// Interface preferences: what is not a setting of the run.
@MainActor @Observable
final class Prefs {
    static let shared = Prefs()
    private let store = UserDefaults.standard

    /// system | light | dark
    var theme: String { didSet { store.set(theme, forKey: "theme") } }
    /// 纯黑: whenever the look is dark.
    var black: Bool {
        didSet {
            store.set(black, forKey: "black")
            look = Look(black: black, accent: accent)
        }
    }
    /// 主题颜色, and the colours that come of it and of 纯黑.
    private(set) var accent: Accent
    private(set) var look: Look
    /// 液态玻璃: none | standard | ultra
    var glass: String { didSet { store.set(glass, forKey: "glass") } }
    var motion: Bool { didSet { store.set(motion, forKey: "motion") } }
    var splash: Bool { didSet { store.set(splash, forKey: "splash") } }
    var alertOnFinish: Bool { didSet { store.set(alertOnFinish, forKey: "alertOnFinish") } }
    var autoUpdate: Bool { didSet { store.set(autoUpdate, forKey: "autoUpdate") } }
    var preview: String { didSet { store.set(preview, forKey: "preview") } }
    var guide: Int { didSet { store.set(guide, forKey: "guide") } }
    var statement: Int { didSet { store.set(statement, forKey: "statement") } }
    var courses: [CourseItem] {
        didSet { store.set(try? JSONEncoder().encode(courses), forKey: "courses") }
    }

    private init() {
        store.register(defaults: ["theme": "dark", "motion": true, "splash": true, "alertOnFinish": true, "autoUpdate": true, "preview": "single"])
        let mode = store.string(forKey: "theme") ?? ""
        theme = ["system", "light"].contains(mode) ? mode : "dark"
        let onBlack = store.bool(forKey: "black")
        // the core's answer is kept, so that starting needs no call; missing, damaged or another colour's: 黑白
        var picked = Accent.plain
        if let kept = Accent(json: store.string(forKey: "shades") ?? ""), kept.color == store.string(forKey: "accent") { picked = kept }
        black = onBlack
        accent = picked
        look = Look(black: onBlack, accent: picked)
        let level = store.string(forKey: "glass") ?? ""
        glass = ["standard", "ultra"].contains(level) ? level : "none"
        motion = store.bool(forKey: "motion")
        splash = store.bool(forKey: "splash")
        alertOnFinish = store.bool(forKey: "alertOnFinish")
        autoUpdate = store.bool(forKey: "autoUpdate")
        preview = store.string(forKey: "preview") ?? "single"
        guide = store.integer(forKey: "guide")
        statement = store.integer(forKey: "statement")
        courses = store.data(forKey: "courses").flatMap { try? JSONDecoder().decode([CourseItem].self, from: $0) } ?? []
    }

    /// Use this colour: "#3B82F6", "38f", "hue=210", or "" for 黑白. False when it is none; then nothing
    /// changes. `fading`: not while a finger is on the rainbow.
    @discardableResult
    func pick(_ text: String, fading: Bool = true) -> Bool {
        let json = Core.call("palette", [text])
        guard let new = Accent(json: json) else { return false }
        if new.color == accent.color { return true }
        if fading { Theme.fade() }
        accent = new
        look = Look(black: black, accent: new)
        store.set(new.color, forKey: "accent")
        store.set(json, forKey: "shades")
        return true
    }

    /// For the settings menu: "深色 · 蓝 · 动画开".
    var summary: String {
        let mode = theme == "system" ? "跟随系统" : theme == "light" ? "浅色" : black ? "纯黑" : "深色"
        return [mode, accent.name, motion ? "动画开" : "动画关"].joined(separator: " · ")
    }
}

/// The settings: text values by id, and the form the core makes of them. Saved by itself.
@MainActor @Observable
final class Settings {
    static let shared = Settings()

    private(set) var values: [String: String] = [:]
    private(set) var form = FormData()
    /// Sections that need attention (red dots).
    private(set) var alerts: [String] = []
    /// Why 开始运行 cannot start ("" = ready).
    private(set) var problem = ""
    var moreOpen = false
    private(set) var detecting = false
    private(set) var detectError = ""
    @ObservationIgnored private var saving: Task<Void, Never>?

    func load() {
        values = Core.read([String: String].self, Core.call("loadSettings", [Core.paths.config, Core.paths.template])) ?? [:]
        refresh()
    }

    subscript(id: String) -> String {
        get { values[id] ?? "" }
        set { set([id: newValue]) }
    }

    func isOn(_ id: String) -> Bool { self[id] == "true" }

    var json: String {
        (try? JSONEncoder().encode(values)).flatMap { String(data: $0, encoding: .utf8) } ?? "{}"
    }

    /// The model list, where several can be chosen: what the core says of it now.
    func modelList(_ action: String = "", _ arg: String = "") -> ModelList {
        Core.read(ModelList.self, Core.call("modelList", [json, action, arg])) ?? ModelList()
    }

    func set(_ changes: [String: String]) {
        var changes = changes
        // the models added from the list are asked with the same key
        if let key = changes["tiku.key"], changes["tiku.backup_providers"] == nil, changes["tiku.endpoint"] == nil {
            changes.merge(modelList("key", key).set) { old, _ in old }
        }
        values.merge(changes) { $1 }
        refresh()
        saving?.cancel()
        saving = Task {
            try? await Task.sleep(for: .milliseconds(600))
            if !Task.isCancelled { save() }
        }
    }

    func refresh() {
        let now = json
        if let f = Core.read(FormData.self, Core.call("form", [now])) { form = f }
        alerts = Core.call("sectionAlerts", [now]).split(separator: ",").map(String.init)
        problem = Core.call("setupProblem", [now])
    }

    /// "" or why the settings could not be written.
    @discardableResult
    func save() -> String {
        saving?.cancel()
        return Core.call("saveSettings", [Core.paths.config, Core.paths.template, json])
    }

    func group(_ id: String) -> FieldGroup? { form.groups.first { $0.id == id } }

    func basic(_ ids: String...) -> [Field] { form.basic.filter { ids.contains($0.id) } }

    // MARK: backup services

    var backupList: String {
        get { self["tiku.backup_providers"] }
        set { self["tiku.backup_providers"] = newValue }
    }

    func moveBackup(_ i: Int, _ by: Int) { backupList = Core.call("moveBackup", [backupList, "\(i)", "\(by)"]) }

    func removeBackup(_ i: Int) { backupList = Core.call("removeBackup", [backupList, "\(i)"]) }

    func promoteBackup(_ i: Int) {
        let json = Core.call("promoteBackup", [backupList, "\(i)", self["tiku.endpoint"], self["tiku.key"], self["tiku.model"]])
        guard let r = Core.read(Saved.self, json), let list = r.value else { return }
        set(["tiku.endpoint": r.endpoint ?? "", "tiku.key": r.key ?? "", "tiku.model": r.model ?? "", "tiku.backup_providers": list])
    }

    // MARK: courses

    var courseIds: [String] {
        self["common.course_list"].split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
    }

    /// What the run will study, in words.
    var courseText: String {
        let ids = courseIds
        let names = Prefs.shared.courses.filter { ids.contains($0.courseId) }.map(\.title)
        if !names.isEmpty { return names.joined(separator: "、") }
        return ids.isEmpty ? "开始运行时选择" : "课程 ID " + ids.joined(separator: ",")
    }

    /// 识别课程: log in and read the course list. True when there is one to pick from.
    func detect() async -> Bool {
        if detecting { return false }
        detecting = true
        defer { detecting = false }
        detectError = save()
        if !detectError.isEmpty { return false }
        let r = Core.read(CoursesAnswer.self, await Core.later("listCourses", [Core.paths.config]))
        guard let r, r.ok else {
            detectError = r?.error ?? "识别失败"
            return false
        }
        Prefs.shared.courses = r.courses ?? []
        return true
    }
}

/// Where the user is: the tab, the settings pages, the open dialog, the message at the bottom.
@MainActor @Observable
final class Nav {
    static let shared = Nav()

    enum Tab: Hashable { case run, settings }

    enum Page: Hashable {
        case account, run, group(String), looks, data, update, about
        case services(backup: Bool), region(String, backup: Bool), lan, backup(Int)
    }

    struct Draft {
        var endpoint = ""
        var key = ""
        var model = ""
    }

    enum Dialog: String, Identifiable {
        case picker, feedback
        var id: String { rawValue }
    }

    var tab = Tab.run
    var pages: [Page] = []
    var dialog: Dialog?
    var guide = false
    private(set) var toast = ""
    /// The backup editor's fields: the service picker writes the address.
    var draft = Draft()
    @ObservationIgnored private var hiding: Task<Void, Never>?

    /// Straight to a settings page (from a reminder); `id` is a section of the core.
    func settings(_ id: String) {
        tab = .settings
        pages = [id == "account" ? .account : .group(id)]
    }

    func say(_ text: String) {
        if text.isEmpty { return }
        toast = text
        hiding?.cancel()
        hiding = Task {
            try? await Task.sleep(for: .seconds(3.5))
            if !Task.isCancelled { toast = "" }
        }
    }
}

/// The newest release, and the hot fix in use.
@MainActor @Observable
final class Updates {
    static let shared = Updates()
    private(set) var busy = false
    private(set) var text = ""
    private(set) var found: UpdateAnswer?
    /// "Version 1.2.0", with the hot fix in use.
    private(set) var label = ""
    var fixNotes = ""
    var asking = false

    func check(byUser: Bool) async {
        if busy { return }
        busy = true
        text = byUser ? "正在检查…" : ""
        let r = Core.read(UpdateAnswer.self, await Core.later("checkUpdate", [Core.version, "Lumi-iOS-"]))
        busy = false
        found = r.flatMap { $0.version.isEmpty ? nil : $0 }
        if byUser { text = found != nil ? "" : r.map { $0.error.isEmpty ? "已是最新版本" : $0.error } ?? "检查失败，请重试" }
        if !byUser && found != nil && fixNotes.isEmpty { asking = true }
    }

    /// Take the values of a hot fix for this version.
    func hotfix() async {
        guard let r = Core.read(HotfixAnswer.self, await Core.later("hotfix", [Core.paths.config])) else { return }
        label = r.label
        fixNotes = r.notes
    }
}
