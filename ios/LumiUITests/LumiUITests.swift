import XCTest

/// Against rust/crates/xxt-core/examples/mock_server.rs on this Mac (build_ios.sh --test).
final class LumiUITests: XCTestCase {
    /// `ownGlass`: the glass that systems before iOS 26 get (Glass.swift).
    private func app(guide: Bool, accepted: Bool = false, splash: Bool = false, glass: String = "none", ownGlass: Bool = false, theme: String = "dark") -> XCUIApplication {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchEnvironment["LUMI_TEST_ORIGIN"] = ProcessInfo.processInfo.environment["LUMI_TEST_ORIGIN"] ?? "http://127.0.0.1:9"
        app.launchEnvironment["XXTPLUS_TELEMETRY_URL"] = "off"
        app.launchEnvironment["LUMI_PROMO"] = ProcessInfo.processInfo.environment["LUMI_PROMO"]
        // the launch arguments are read before the saved preferences
        app.launchArguments = ["-guide", guide ? "0" : "1", "-statement", guide && !accepted ? "0" : "1", "-autoUpdate", "NO",
                               "-splash", splash ? "YES" : "NO", "-theme", theme, "-black", "NO", "-shades", "none", "-glass", glass]
        if ownGlass { app.launchEnvironment["LUMI_OWN_GLASS"] = "1" }
        app.launch()
        return app
    }

    private func picture(_ name: String) {
        let a = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        a.name = name
        a.lifetime = .keepAlways
        add(a)
    }

    /// Opens a page of the settings. Once more when it does not come: a busy machine loses a tap at times.
    private func open(_ line: XCUIElement, _ page: String, in app: XCUIApplication) {
        if !line.isHittable { app.swipeUp() }
        line.tap()
        let bar = app.navigationBars[page]
        if !bar.waitForExistence(timeout: 10) && line.isHittable { line.tap() }
        XCTAssertTrue(bar.waitForExistence(timeout: 10), page)
    }

    func testTheGuideWantsTheStatementTypedOut() {
        let app = app(guide: true, splash: true)
        let title = app.staticTexts["欢迎与声明"]
        XCTAssertTrue(title.waitForExistence(timeout: 30))
        picture("splash")
        XCTAssertFalse(app.buttons["下一步"].isEnabled)
        sleep(5) // the splash goes away by itself
        XCTAssertTrue(title.isHittable)
        picture("guide")
        // or filled in by one tap
        app.buttons["一键填写"].tap()
        XCTAssertTrue(app.buttons["下一步"].isEnabled)
        XCTAssertFalse(app.buttons["一键填写"].isEnabled)
        picture("guide-filled")
        app.buttons["下一步"].tap()
        XCTAssertTrue(app.staticTexts["选一个喜欢的外观"].waitForExistence(timeout: 10))
    }

    /// After the statement: the look, which changes at once, then the account.
    func testTheGuideLetsTheLookBeChosen() {
        let app = app(guide: true, accepted: true)
        XCTAssertTrue(app.staticTexts["选一个喜欢的外观"].waitForExistence(timeout: 30))
        picture("guide-look")
        app.buttons["下一步"].tap()
        XCTAssertTrue(app.staticTexts["超星账号"].waitForExistence(timeout: 10))
        picture("guide-account")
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
                     ("notify", "通知推送"), ("ui", "外观与动画"), ("data", "数据与隐私"), ("update", "检查更新"), ("about", "关于")]
        for (id, page) in pages {
            let line = app.descendants(matching: .any)["menu-" + id].firstMatch
            XCTAssertTrue(line.waitForExistence(timeout: 10), page)
            open(line, page, in: app)
            picture(page)
            app.navigationBars.buttons.firstMatch.tap()
        }
    }

    /// The accent and 纯黑 are used at once, and the menu names them.
    func testTheLookIsPicked() {
        let app = app(guide: false)
        app.tabBars.buttons["设置"].firstMatch.tap()
        let line = app.descendants(matching: .any)["menu-ui"].firstMatch
        XCTAssertTrue(line.waitForExistence(timeout: 30))
        XCTAssertTrue(line.label.contains("深色 · 黑白 · 动画开"), line.label)
        open(line, "外观与动画", in: app)
        picture("look before")
        let black = app.buttons.matching(NSPredicate(format: "label BEGINSWITH '纯黑'")).firstMatch
        let blue = app.buttons["蓝"].firstMatch
        for choice in [black, blue] {
            XCTAssertTrue(choice.waitForExistence(timeout: 10))
            if !choice.isHittable { app.swipeUp() }
            choice.tap()
            XCTAssertTrue(choice.isSelected, choice.label)
        }
        app.swipeDown()
        picture("look after")
        app.navigationBars.buttons.firstMatch.tap()
        let now = NSPredicate(format: "label CONTAINS '纯黑 · 蓝 · 动画开'")
        XCTAssertEqual(XCTWaiter.wait(for: [expectation(for: now, evaluatedWith: line)], timeout: 10), .completed)
        picture("menu in the new look")
    }

    /// 液态玻璃 changes how things look, not what can be reached: the tabs, a page's end and a dialog.
    private func glass(own: Bool) {
        let app = app(guide: false, glass: "ultra", ownGlass: own)
        let tabs = own ? app.descendants(matching: .any)["bar"].firstMatch : app.tabBars.firstMatch
        XCTAssertTrue(tabs.buttons["设置"].firstMatch.waitForExistence(timeout: 30))
        picture("glass run " + (own ? "own" : "system"))
        if own {
            // the mark is pulled from one tab to the other, and a tap brings it back
            let middle = CGVector(dx: 0.5, dy: 0.5)
            tabs.buttons["课程任务"].firstMatch.coordinate(withNormalizedOffset: middle)
                .press(forDuration: 0.4, thenDragTo: tabs.buttons["设置"].firstMatch.coordinate(withNormalizedOffset: middle))
            XCTAssertTrue(app.descendants(matching: .any)["menu-ui"].firstMatch.waitForExistence(timeout: 10), "the bar was pulled")
            tabs.buttons["课程任务"].firstMatch.tap()
            XCTAssertTrue(app.buttons["开始运行"].waitForExistence(timeout: 10))
        }
        tabs.buttons["设置"].firstMatch.tap()
        let line = app.descendants(matching: .any)["menu-ui"].firstMatch
        XCTAssertTrue(line.waitForExistence(timeout: 10))
        open(line, "外观与动画", in: app)
        let picked = app.buttons.matching(NSPredicate(format: "label BEGINSWITH '极致'")).firstMatch
        XCTAssertTrue(picked.waitForExistence(timeout: 10))
        XCTAssertTrue(picked.isSelected)
        app.swipeUp()
        sleep(1)
        picture("glass page " + (own ? "own" : "system"))
        let last = app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH '运行结束提醒'")).firstMatch
        // to the very end of the page: a row that shows below the bar can be touched before that
        for _ in 0..<6 where !last.isHittable || last.frame.maxY >= tabs.frame.maxY { app.swipeUp() }
        XCTAssertTrue(last.isHittable)
        XCTAssertLessThan(last.frame.maxY, tabs.frame.maxY)
        app.navigationBars.buttons.firstMatch.tap()

        let data = app.descendants(matching: .any)["menu-data"].firstMatch
        XCTAssertTrue(data.waitForExistence(timeout: 10))
        for _ in 0..<3 where !data.isHittable { app.swipeUp() }
        data.tap()
        let feedback = app.buttons["反馈问题"].firstMatch
        XCTAssertTrue(feedback.waitForExistence(timeout: 10))
        for _ in 0..<4 where !feedback.isHittable { app.swipeUp() }
        feedback.tap()
        XCTAssertTrue(app.buttons["打开反馈页面"].waitForExistence(timeout: 10))
        sleep(1)
        picture("glass dialog " + (own ? "own" : "system"))
        app.buttons["取消"].firstMatch.tap()
        tabs.buttons["课程任务"].firstMatch.tap()
        XCTAssertTrue(app.buttons["开始运行"].waitForExistence(timeout: 10))
        XCTAssertTrue(app.buttons["开始运行"].isHittable)
    }

    /// A light window stays light: glass is not to turn it grey.
    func testLightGlass() {
        for own in [false, true] {
            let app = app(guide: false, glass: "ultra", ownGlass: own, theme: "light")
            let tabs = own ? app.descendants(matching: .any)["bar"].firstMatch : app.tabBars.firstMatch
            XCTAssertTrue(tabs.buttons["设置"].firstMatch.waitForExistence(timeout: 30))
            tabs.buttons["设置"].firstMatch.tap()
            let data = app.descendants(matching: .any)["menu-data"].firstMatch
            XCTAssertTrue(data.waitForExistence(timeout: 10))
            open(data, "数据与隐私", in: app)
            let feedback = app.buttons["反馈问题"].firstMatch
            XCTAssertTrue(feedback.waitForExistence(timeout: 10))
            for _ in 0..<4 where !feedback.isHittable { app.swipeUp() }
            feedback.tap()
            XCTAssertTrue(app.buttons["打开反馈页面"].waitForExistence(timeout: 10))
            sleep(1)
            picture("light dialog " + (own ? "own" : "system"))
            app.terminate()
        }
    }

    func testTheSystemsGlass() { glass(own: false) }

    func testTheAppsOwnGlass() { glass(own: true) }
}
