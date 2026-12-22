import Network
import SwiftUI

/// The run, as xxt-ffi's view.rs tells it.
@MainActor @Observable
final class Run {
    static let shared = Run()

    struct Line: Identifiable {
        let id: Int
        let level: String
        let message: String
        let time: String
    }

    private(set) var running = false
    private(set) var starting = false
    private(set) var stopping = false
    private(set) var paused = false
    private(set) var result = ""
    private(set) var seconds = 0
    private(set) var course = ""
    private(set) var chapter = ""
    private(set) var finished = 0
    private(set) var progress: [TaskRow] = []
    private(set) var videos: [VideoItem] = []
    private(set) var video = ""
    private(set) var works: [WorkItem] = []
    private(set) var work = 0
    private(set) var prompt = ""
    private(set) var courses: [CourseItem]?
    private(set) var manual: [ManualTask] = []
    var manualOpen = false
    private(set) var logs: [Line] = []
    private(set) var foreground = true

    @ObservationIgnored private var rev = 0
    @ObservationIgnored private var worksRev = 0
    @ObservationIgnored private var logNext = 0
    @ObservationIgnored private var timer: Timer?
    /// After the user picked a quiz to look at, a new one does not take its place for a while.
    @ObservationIgnored private var pickedAt = Date.distantPast
    @ObservationIgnored private var pushedAt = Date.distantPast
    @ObservationIgnored private var suspended = false
    @ObservationIgnored private var network: NWPathMonitor?
    @ObservationIgnored private var path: String?

    var status: String {
        if stopping { return "正在停止" }
        if running { return paused ? "已暂停" : "正在运行" }
        if starting { return "正在启动" }
        return ["done": "已完成", "stopped": "已停止", "error": "已退出"][result] ?? "未运行"
    }

    var kind: Pill.Kind {
        if stopping || starting || (running && paused) { return .paused }
        return running ? .running : result == "error" ? .error : .idle
    }

    /// "" when the run started, else why not.
    func start() -> String {
        if running || starting { return "" }
        let failed = Settings.shared.save()
        let problem = failed.isEmpty ? Settings.shared.problem : failed
        if !problem.isEmpty { return problem }
        starting = true
        result = ""
        logNext = 0
        Background.shared.onLost = { [weak self] in self?.backgroundLost() }
        Background.shared.start()
        watchNetwork()
        Core.run { [weak self] in self?.ended($0) }
        let t = Timer(timeInterval: 1, repeats: true) { _ in
            MainActor.assumeIsolated { Run.shared.tick() }
        }
        RunLoop.main.add(t, forMode: .common) // also while a list scrolls
        timer = t
        // the screen stays on: a locked phone suspends the app
        UIApplication.shared.isIdleTimerDisabled = true
        return ""
    }

    func pause(_ on: Bool) {
        if !on { Background.shared.start() } // asked by the user: another chance to go on in the background
        Core.call("pause", [on ? "1" : ""])
        poll()
    }

    /// The run ends at its next safe point (a request that is under way finishes first).
    func stop() {
        stopping = true
        Core.call("stop")
        Notices.clearAlert()
    }

    func answer(_ text: String) {
        Core.call("answer", [text])
        Notices.clearAlert()
        poll()
    }

    func clearLogs() {
        Core.call("clearRunLog")
        logs = []
        poll()
    }

    private func ended(_ code: Int32) {
        timer?.invalidate()
        timer = nil
        poll()
        starting = false
        stopping = false
        UIApplication.shared.isIdleTimerDisabled = false
        Background.shared.stop(code != 1)
        network?.cancel()
        network = nil
        // not again when a push has just said the same
        if code != 2 && Prefs.shared.alertOnFinish && Date.now.timeIntervalSince(pushedAt) > 10 {
            Notices.alert(code == 0 ? "任务已结束" : "任务异常结束", code == 0 ? "所有课程任务已处理完" : "打开应用查看日志")
        }
    }

    func event(_ json: String) {
        guard let e = Core.read(RunEvent.self, json) else { return }
        switch e.type {
        case "notify":
            pushedAt = .now
            Notices.push(e.text ?? "")
        case "prompt":
            poll()
            if !foreground { Notices.alert("需要你确认", e.text ?? "") }
        case "courselist":
            poll()
            if !foreground { Notices.alert("请选择要学习的课程", "打开 Lumi 课光 选择课程后继续") }
        default:
            break
        }
    }

    private func tick() {
        poll()
        let row = progress.last { $0.state == "running" }
        let title = paused ? "已暂停" : course.isEmpty ? "正在运行" : "正在学习：" + course
        let text = row?.name ?? (chapter.isEmpty ? "正在登录和读取课程…" : chapter)
        Background.shared.progress(title, text, done: Int64(finished * 1000) + Int64(1000 * (row.map(Self.part) ?? 0)),
                                   of: Int64((finished + 1) * 1000))
    }

    /// How much of a video is watched, by its clock ("12:34"): finer than whole percents.
    private static func part(_ r: TaskRow) -> Double {
        func seconds(_ s: String) -> Double? {
            let p = s.split(separator: ":").map { Double($0) }
            return p.isEmpty || p.contains(nil) ? nil : p.reduce(0) { $0 * 60 + ($1 ?? 0) }
        }
        if let d = seconds(r.done), let t = seconds(r.total), t > 0 { return min(1, d / t) }
        return Double(r.percent) / 100
    }

    private func poll() {
        guard let s = Core.read(Snapshot.self, Core.call("snapshot", ["\(rev)", "\(worksRev)", "\(logNext)"])) else { return }
        if seconds != s.activeMs / 1000 { seconds = s.activeMs / 1000 }
        guard let on = s.running else { return }
        rev = s.rev
        worksRev = s.worksRev
        running = on
        if on { starting = false }
        paused = s.paused ?? false
        result = s.result ?? ""
        course = s.course ?? ""
        chapter = s.chapter ?? ""
        finished = s.finished ?? 0
        progress = s.progress ?? []
        videos = s.videos ?? []
        if !videos.contains(where: { $0.title == video }) { video = videos.first?.title ?? "" }
        prompt = s.prompt ?? ""
        courses = s.courses
        let tasks = s.manual ?? []
        if tasks.count > manual.count && !pushConfigured { manualOpen = true }
        manual = tasks
        if tasks.isEmpty { manualOpen = false }
        if let all = s.works {
            let newest = all.last?.id ?? 0
            if !all.contains(where: { $0.id == work }) || Date.now.timeIntervalSince(pickedAt) > 30 { work = newest }
            works = all
        }
        takeLogs(s)
    }

    private func takeLogs(_ s: Snapshot) {
        let from = s.logFrom ?? 0
        let lines = (s.logs ?? []).enumerated().map { Line(id: from + $0, level: $1.level, message: $1.message, time: $1.time) }
        let continued = logNext > 0 && from == logNext
        logNext = s.logNext ?? 0
        if !continued {
            logs = lines
        } else if !lines.isEmpty {
            logs = Array((logs + lines).suffix(2000))
        }
    }

    var pushConfigured: Bool {
        let p = Settings.shared["notification.provider"]
        return p == "Local" || (!p.isEmpty && !Settings.shared["notification.url"].trimmingCharacters(in: .whitespaces).isEmpty)
    }

    // MARK: the pictures

    var shownWork: WorkItem? { works.first { $0.id == work } }

    func stepVideo(_ by: Int) {
        guard videos.count > 1, let at = videos.firstIndex(where: { $0.title == video }) else { return }
        video = videos[(at + by + videos.count) % videos.count].title
    }

    func stepWork(_ by: Int) {
        guard works.count > 1, let at = works.firstIndex(where: { $0.id == work }) else { return }
        work = works[(at + by + works.count) % works.count].id
        pickedAt = .now
    }

    // MARK: foreground, network

    /// Before the system suspends the app the run is paused, so that the time away never counts as
    /// watched.
    func toBackground() {
        foreground = false
        if running && !Background.shared.active { suspend() }
    }

    func toForeground() {
        foreground = true
        if suspended {
            suspended = false
            Core.call("networkChanged") // the connections from before are dead
            Core.call("suspend", [""])
            Core.call("note", ["INFO", "回到应用，任务继续"])
        }
        if running { poll() }
    }

    private func suspend() {
        if suspended { return }
        suspended = true
        Core.call("suspend", ["1"])
    }

    private func backgroundLost() {
        guard running, !foreground else { return }
        suspend()
        Notices.alert("任务已暂停", "系统结束了后台运行，打开 Lumi 课光 后自动继续")
    }

    private func watchNetwork() {
        path = nil
        let m = NWPathMonitor()
        network = m
        m.pathUpdateHandler = { p in
            let now = p.status == .satisfied ? p.availableInterfaces.first?.name ?? "?" : ""
            MainActor.assumeIsolated { Run.shared.networkIs(now) }
        }
        m.start(queue: .main)
    }

    /// `now`: the interface in use, "" without a network.
    private func networkIs(_ now: String) {
        defer { path = now }
        guard let before = path, before != now else { return }
        if now.isEmpty {
            Core.call("note", ["WARNING", "网络已断开，任务会在网络恢复后继续"])
        } else {
            Core.call("note", ["INFO", before.isEmpty ? "网络已恢复" : "切换了网络，已重新连接"])
            Core.call("networkChanged")
        }
    }
}
