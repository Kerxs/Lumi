// The JSON of rust/crates/xxt-ffi (view.rs, form.rs).

struct TaskRow: Decodable, Identifiable {
    var name: String
    var percent: Int
    var done: String
    var total: String
    var state: String
    var id: String { name }
}

struct VideoItem: Decodable, Identifiable, Equatable {
    var title: String
    var sources: [String]
    var position: Int
    var id: String { title }
}

/// Some of these come as numbers from some quizzes: all are shown as text.
struct Question: Decodable, Identifiable {
    var index: Int
    var type: String
    var title: String
    var options: String
    var answer: String
    var source: String
    var origin: String
    var id: Int { index }

    enum Key: String, CodingKey { case index, type, title, options, answer, source, origin }

    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: Key.self)
        func text(_ k: Key) -> String { (try? c.decode(String.self, forKey: k)) ?? "" }
        index = (try? c.decode(Int.self, forKey: .index)) ?? 0
        type = text(.type)
        title = text(.title)
        options = text(.options)
        answer = text(.answer)
        source = text(.source)
        origin = text(.origin)
    }
}

struct WorkItem: Decodable, Identifiable {
    var id: Int
    var title: String
    var phase: String
    var coverRate: Int
    var questions: [Question]
}

struct CourseItem: Codable, Identifiable {
    var courseId: String
    var clazzId: String?
    var title: String
    var id: String { courseId + "/" + (clazzId ?? "") }
}

struct ManualTask: Decodable, Identifiable {
    var course: String?
    var chapter: String?
    var kind: String?
    var name: String?
    var id: String { [course, chapter, kind, name].map { $0 ?? "" }.joined(separator: "/") }
}

struct LogLine: Decodable {
    var level: String
    var message: String
    var time: String
}

struct Snapshot: Decodable {
    var rev: Int
    var worksRev: Int
    var activeMs: Int
    var running: Bool?
    var paused: Bool?
    var suspended: Bool?
    var result: String?
    var course: String?
    var chapter: String?
    var finished: Int?
    var progress: [TaskRow]?
    var videos: [VideoItem]?
    var works: [WorkItem]?
    var prompt: String?
    var courses: [CourseItem]?
    var manual: [ManualTask]?
    var logFrom: Int?
    var logNext: Int?
    var logs: [LogLine]?
}

struct RunEvent: Decodable {
    var type: String
    var text: String?
}

struct Choice: Decodable, Identifiable {
    var value: String
    var label: String
    var hint: String?
    var order: Int?
    var id: String { value }
}

struct Field: Decodable, Identifiable {
    var id: String
    var type: String
    var label: String
    var hint: String?
    var value: String
    var more: Bool?
    var min: Double?
    var max: Double?
    var decimals: Int?
    var suffix: String?
    var options: [Choice]?
    var modes: [Choice]?
    var mode: String?
    var choices: [Choice]?
    /// Headings have no setting of their own.
    var key: String { id + "/" + type + "/" + label }
}

struct FieldGroup: Decodable {
    var id: String
    var title: String
    var subtitle: String?
    var fields: [Field]
}

struct Service: Decodable, Identifiable {
    var name: String
    var endpoint: String
    var custom: Bool?
    var console: String?
    var id: String { endpoint }
}

struct ServiceRegion: Decodable, Identifiable {
    var id: String
    var label: String
    var services: [Service]
}

struct Backup: Decodable {
    var endpoint: String
    var key: String
    var model: String
    var name: String
    var problem: String
}

struct FormData: Decodable {
    struct Summaries: Decodable {
        var account = "", auto = "", tiku = "", answer = "", notify = ""
    }

    var basic: [Field] = []
    var groups: [FieldGroup] = []
    var summaries = Summaries()
    var service = Service(name: "", endpoint: "")
    var regions: [ServiceRegion] = []
    var backups: [Backup] = []
    var canAddBackup = true
}

/// The models chosen from the list in their order, and what to say about them (aiproviders::model_list).
struct ModelList: Codable {
    var set: [String: String] = [:]
    var models: [String] = []
    var note = ""
    var canEnable = false
    var full = false
}

struct ModelsAnswer: Decodable {
    var ok: Bool
    var error: String?
    var models: [String]?
    var hidden: Int?
}

struct LanServer: Decodable, Identifiable {
    var endpoint: String
    var models: [String]
    var id: String { endpoint }
}

struct LanAnswer: Decodable {
    var ok: Bool
    var error: String?
    var found: [LanServer]?
}

struct Saved: Decodable {
    var ok: Bool?
    var error: String?
    var value: String?
    var endpoint: String?
    var key: String?
    var model: String?
}

struct CoursesAnswer: Decodable {
    var ok: Bool
    var error: String?
    var courses: [CourseItem]?
}

struct HotfixAnswer: Decodable {
    var label: String
    var notes: String
}

struct UpdateAnswer: Decodable {
    var error: String
    var version: String
    var notes: String
    var url: String
}

struct Typed: Decodable {
    var done = 0
    var total = 1
    var ok = false
}

/// One colour, and its shades for both looks (palette.rs). Colours as "#RRGGBB".
struct Palette: Decodable {
    struct Side: Decodable {
        var accent: String
        var pressed: String
        var text: String
        var soft: String
    }

    struct Preset: Decodable {
        var name: String
        var color: String
    }

    var valid: Bool
    var color: String
    var name: String
    var hue: Double
    var light: Side
    var dark: Side
    var presets: [Preset]
}

struct DataStats: Decodable { var logSize: String }
struct Link: Decodable { var url: String }
