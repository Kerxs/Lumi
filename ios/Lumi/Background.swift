import BackgroundTasks
import UserNotifications

/// iOS 26 and later can let work the user started go on in the background, with its progress on the
/// screen (BGContinuedProcessingTask). The system decides whether and how long. Without it the run
/// pauses when the app leaves the screen.
@MainActor
final class Background {
    static let shared = Background()
    private(set) var active = false
    /// The system or the user ended the permission.
    var onLost: () -> Void = {}
    private var finish: ((Bool) -> Void)?
    private var show: ((_ title: String, _ text: String, _ done: Int64, _ of: Int64) -> Void)?
    private var registered = false
    /// A run began and has not ended: a task that starts late (it may queue) is still wanted.
    private var wanted = false

    /// Only from something the user did, while the app is on the screen.
    func start() {
        wanted = true
        if active { return }
#if compiler(>=6.2)
        if #available(iOS 26.0, *) { submit() }
#endif
    }

#if compiler(>=6.2)
    @available(iOS 26.0, *)
    private func submit() {
        // whoever signs the app may change its identifier: take the one that is in the package
        let list = Bundle.main.object(forInfoDictionaryKey: "BGTaskSchedulerPermittedIdentifiers") as? [String]
        guard let id = list?.first else { return }
        if !registered {
            registered = BGTaskScheduler.shared.register(forTaskWithIdentifier: id, using: .main) { task in
                MainActor.assumeIsolated {
                    guard let task = task as? BGContinuedProcessingTask else { return task.setTaskCompleted(success: false) }
                    Background.shared.began(task)
                }
            }
        }
        guard registered else { return }
        let request = BGContinuedProcessingTaskRequest(identifier: id, title: "Lumi 课光", subtitle: "正在准备…")
        request.strategy = .fail
        do {
            try BGTaskScheduler.shared.submit(request)
        } catch {
            print("no background task: \(error)")
        }
    }

    @available(iOS 26.0, *)
    private func began(_ task: BGContinuedProcessingTask) {
        guard wanted, !active else { return task.setTaskCompleted(success: true) }
        active = true
        show = { title, text, done, total in
            task.progress.totalUnitCount = total
            task.progress.completedUnitCount = done
            task.updateTitle(title, subtitle: text)
        }
        finish = { task.setTaskCompleted(success: $0) }
        task.expirationHandler = {
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    let me = Background.shared
                    guard me.active else { return }
                    me.end(false)
                    me.onLost()
                }
            }
        }
    }
#endif

    func progress(_ title: String, _ text: String, done: Int64, of total: Int64) {
        show?(title, text, done, total)
    }

    func stop(_ ok: Bool) {
        wanted = false
        end(ok)
    }

    private func end(_ ok: Bool) {
        active = false
        finish?(ok)
        finish = nil
        show = nil
    }
}

@MainActor
enum Notices {
    /// The system asks once; after a no it is changed in the system's settings.
    static func ask() async -> Bool {
        (try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .sound])) ?? false
    }

    /// Something waits for the user, or the run ended.
    static func alert(_ title: String, _ text: String) { show("alert", title, text) }

    /// 推送服务 = 系统通知: the run's own messages.
    static func push(_ text: String) {
        show(UUID().uuidString, "Lumi 课光", text.replacingOccurrences(of: "chaoxing :", with: "").trimmingCharacters(in: .whitespacesAndNewlines))
    }

    static func clearAlert() {
        UNUserNotificationCenter.current().removeDeliveredNotifications(withIdentifiers: ["alert"])
    }

    private static func show(_ id: String, _ title: String, _ text: String) {
        let c = UNMutableNotificationContent()
        c.title = title
        c.body = text
        c.sound = .default
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: id, content: c, trigger: nil))
    }
}
