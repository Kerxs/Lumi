import XCTest

/// Against rust/crates/xxt-core/examples/mock_server.rs on this Mac (build_ios.sh --test).
final class LumiUITests: XCTestCase {
    private func app(guide: Bool) -> XCUIApplication {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchEnvironment["LUMI_TEST_ORIGIN"] = ProcessInfo.processInfo.environment["LUMI_TEST_ORIGIN"] ?? "http://127.0.0.1:9"
        app.launchEnvironment["XXTPLUS_TELEMETRY_URL"] = "off"
        app.launchEnvironment["LUMI_PROMO"] = ProcessInfo.processInfo.environment["LUMI_PROMO"]
        // the launch arguments are read before the saved preferences
        app.launchArguments = ["-guide", guide ? "0" : "1", "-statement", guide ? "0" : "1", "-autoUpdate", "NO"]
        app.launch()
        return app
    }

    private func picture(_ name: String) {
        let a = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        a.name = name
        a.lifetime = .keepAlways
        add(a)
    }

    func testTheGuideWantsTheStatementTypedOut() {
        let app = app(guide: true)
        XCTAssertTrue(app.staticTexts["欢迎与声明"].waitForExistence(timeout: 30))
        XCTAssertFalse(app.buttons["下一步"].isEnabled)
        picture("guide")
    }

    /// A whole course, with a pause and a trip to the home screen on the way.
    func testARunFromStartToEnd() {
        let app = app(guide: false)
        let start = app.buttons["开始运行"]
        XCTAssertTrue(start.waitForExistence(timeout: 30))
        picture("ready")
        start.tap()
        XCTAssertTrue(app.staticTexts["选择要学习的课程"].waitForExistence(timeout: 60))
        picture("courses")
        app.buttons["开始"].tap()
        let pill = app.descendants(matching: .any)["pill"].firstMatch
        XCTAssertTrue(app.buttons["暂停"].waitForExistence(timeout: 10))
        app.buttons["暂停"].tap()
        XCTAssertTrue(app.buttons["继续"].waitForExistence(timeout: 10))
        app.buttons["继续"].tap()

        XCUIDevice.shared.press(.home)
        sleep(5)
        app.activate()
        picture("running")

        let done = NSPredicate(format: "label CONTAINS '已完成'")
        XCTAssertEqual(XCTWaiter.wait(for: [expectation(for: done, evaluatedWith: pill)], timeout: 300), .completed)
        app.buttons["日志"].tap()
        picture("log")
        XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS '共 100%'")).firstMatch.waitForExistence(timeout: 10))
    }

    /// Not a test: what build_ios.sh --promo films (a core built with the feature `promo`).
    func testPromoRun() throws {
        try XCTSkipUnless(ProcessInfo.processInfo.environment["LUMI_PROMO"] == "1", "only for build_ios.sh --promo")
        let app = app(guide: false)
        let start = app.buttons["开始运行"]
        XCTAssertTrue(start.waitForExistence(timeout: 30))
        sleep(2)
        start.tap()
        sleep(6)
        let answers = app.buttons["答题"].firstMatch
        if answers.exists { answers.tap() }
        sleep(12)
        app.buttons["日志"].firstMatch.tap()
        sleep(4)
        app.buttons["任务"].firstMatch.tap()
        sleep(4)
    }

    func testEverySettingsPageOpens() {
        let app = app(guide: false)
        app.tabBars.buttons["设置"].firstMatch.tap()
        let pages = [("account", "账号"), ("run", "运行参数"), ("auto", "自动完成"), ("tiku", "答题来源"), ("answer", "答题"),
                     ("notify", "通知推送"), ("ui", "界面"), ("data", "数据与隐私"), ("update", "检查更新"), ("about", "关于")]
        for (id, page) in pages {
            let line = app.descendants(matching: .any)["menu-" + id].firstMatch
            XCTAssertTrue(line.waitForExistence(timeout: 10), page)
            if !line.isHittable { app.swipeUp() }
            line.tap()
            XCTAssertTrue(app.navigationBars[page].waitForExistence(timeout: 10), page)
            picture(page)
            app.navigationBars.buttons.firstMatch.tap()
        }
    }
}
