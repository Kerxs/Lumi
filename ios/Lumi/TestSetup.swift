#if DEBUG
import Foundation

/// For the UI tests (LumiUITests): a clean app whose requests go to the mock server on the Mac.
/// Debug builds only; the core's release build does not know `testOrigin`.
@MainActor
enum TestSetup {
    static func prepare() {
        let env = ProcessInfo.processInfo.environment
        guard let origin = env["LUMI_TEST_ORIGIN"] else { return }
        Core.call("testOrigin", [origin])
        try? FileManager.default.removeItem(atPath: Core.paths.config)
        Settings.shared.load()
        Settings.shared.set([
            "common.use_cookies": "true", "common.telemetry": "false", "common.hot_update": "false",
            "common.auto_homework": "false", "common.watch_activities": "false",
        ])
        if env["LUMI_PROMO"] == "1" { Settings.shared.set(["common.username": "13800000000"]) }
        Settings.shared.save()
        try? Data("_uid=42;fid=1024;UID=42".utf8).write(to: Core.paths.cookies)
    }
}
#endif
