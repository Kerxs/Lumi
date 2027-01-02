import SwiftUI

/// 开始引导: the statement, the look, the account, where answers come from, and what to expect.
struct GuideView: View {
    private enum Page: String { case statement = "欢迎与声明", look = "选一个喜欢的外观", account = "账号", tiku = "答题来源", ready = "开始使用" }

    @State private var at = 0
    @State private var typed = Core.read(Typed.self, Core.call("disclaimerTyped", [""])) ?? Typed()
    @State private var text = ""
    @State private var pages: [Page] = Prefs.shared.statement < GuideVersion.statement
        ? [.statement, .look, .account, .tiku, .ready] : [.look, .account, .tiku, .ready]
    @Environment(\.colorScheme) private var scheme
    private let statement = Core.call("disclaimer")
    /// 新年快乐 on its days, by the device's own date.
    private let greeting = Core.call("greeting", [GuideView.today])

    private static var today: String {
        let d = Calendar(identifier: .gregorian).dateComponents([.year, .month, .day], from: Date())
        return String(format: "%04d-%02d-%02d", d.year ?? 0, d.month ?? 0, d.day ?? 0)
    }

    @ViewBuilder private var greetingPill: some View {
        if !greeting.isEmpty {
            HStack(spacing: 5) {
                Image(systemName: "sparkles")
                Text(greeting)
            }
            .font(.footnote.weight(.semibold))
            .foregroundStyle(Theme.accentText)
            .padding(.horizontal, 12)
            .padding(.vertical, 6)
            .background(Theme.accent, in: .capsule)
        }
    }

    private var page: Page { pages[at] }
    private var problem: String { page == .tiku ? Core.call("guideProblem", [Settings.shared.json]) : "" }

    private func next() {
        if page == .statement { Prefs.shared.statement = GuideVersion.statement }
        Nav.shared.say(Settings.shared.save())
        if at < pages.count - 1 {
            at += 1
            return
        }
        Prefs.shared.guide = GuideVersion.guide
        Nav.shared.guide = false
        Task { _ = await Notices.ask() }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.gap) {
            BrandRow().leading().overlay(alignment: .trailing) { greetingPill }
            Steps(count: pages.count, at: at)
            VStack(alignment: .leading, spacing: 2) {
                Text(page.rawValue).font(.title2.bold()).foregroundStyle(Theme.text)
                Hint("开始引导 · 第 \(at + 1) / \(pages.count) 步")
            }
            .paging(at)
            // the settings of the third page open pages of their own (选择服务商)
            GuidePages {
                switch page {
                case .statement: statementPage
                case .look: lookPage
                case .account:
                    Card(title: "超星账号", subtitle: "课程可以在“课程任务”页“识别课程”后选择，或开始运行时再选", icon: "person") {
                        AccountFields()
                    }
                case .tiku:
                    GroupCard(id: "tiku", titled: false)
                    GroupCard(id: "answer")
                    if !problem.isEmpty { Hint(problem, Theme.warning).padding(.horizontal, 8) }
                    GroupCard(id: "auto")
                    Card(title: "匿名统计", subtitle: "默认开启，只有数字，不含账号、课程、题目和日志", icon: "chart.bar") { TelemetrySwitch() }
                case .ready: readyPage
                }
            }
            .id(at)
            .paging(at)
            HStack(spacing: 8) {
                if at > 0 { Button("上一步") { at -= 1 }.buttonStyle(Btn()) }
                Spacer()
                if page == .account || page == .tiku { Button("稍后配置") { next() }.buttonStyle(Btn(kind: .ghost)) }
                Button(at < pages.count - 1 ? "下一步" : "开始使用") { next() }
                    .buttonStyle(Btn(kind: .primary))
                    .disabled(page == .statement ? !typed.ok : !problem.isEmpty)
            }
        }
        .padding(Theme.pad)
        .frame(maxWidth: 760)
        .frame(maxWidth: .infinity)
        .background(Theme.bg)
        .overlay { if !greeting.isEmpty { Fireworks().ignoresSafeArea() } }
    }

    @ViewBuilder private var statementPage: some View {
        Hint("Lumi 课光 帮你自动完成超星里的视频、章节检测和作业。先读一遍下面的声明并完整填写一遍，再选外观、填账号、选答题来源，就可以开始了。").padding(.horizontal, 8)
        Card { Cell { Text(statement).font(.footnote).foregroundStyle(Theme.text) } }
        VStack(alignment: .leading, spacing: 9) {
            HStack(spacing: 12) {
                Hint("请在下面完整输入一遍上面的声明（空格和换行不计），也可以一键填写：").padding(.leading, 8)
                Spacer(minLength: 0)
                Button("一键填写") { text = statement }.buttonStyle(Btn()).disabled(typed.ok).fixedSize()
            }
            TextField("在这里输入免责声明全文", text: $text, axis: .vertical)
                .lineLimit(6...12)
                .font(.subheadline)
                .foregroundStyle(Theme.text)
                .autocorrectionDisabled()
                .padding(12)
                .panel(border: Theme.border, radius: Theme.radius)
                .onChange(of: text) { typed = Core.read(Typed.self, Core.call("disclaimerTyped", [text])) ?? Typed() }
            Bar(percent: Double(typed.done) * 100 / Double(max(1, typed.total)), color: typed.ok ? Theme.success : Theme.accent)
            Hint("\(typed.done) / \(typed.total)").padding(.horizontal, 8)
        }
    }

    @ViewBuilder private var lookPage: some View {
        Hint("点一下马上生效，之后也能在“设置 → 外观与动画”里修改。").padding(.horizontal, 8)
        // what is picked below, at once
        LookPicture(dark: scheme == .dark, black: Prefs.shared.black, glass: GlassCard.levels[Prefs.shared.glass] ?? 0, unit: 3.2)
            .frame(maxWidth: .infinity)
        LookCards()
    }

    private var readyPage: some View {
        Card(title: "开始之前", icon: "info.circle") {
            Cell {
                Group {
                    Text("自动化不能保证 100% 成功：视频可能因验证码、网络或平台规则中断，章节检测和作业可能答错；随堂练习、阅读、问卷、讨论等内容需要你手动完成。")
                    Text("iPhone 和 iPad 上切到后台可能暂停：请让 Lumi 课光 留在屏幕上并接上电源，运行时屏幕会保持常亮。iOS 26 起会向系统申请在后台继续，但系统随时可能结束它，锁屏后也可能停下。暂停的时间不算观看时长，回到应用后自动继续。")
                    Text("进入“课程任务”页，点“识别课程”选好要学的课程，再点“开始运行”。")
                }
                .font(.subheadline)
                .foregroundStyle(Theme.text)
                Hint("点“开始使用”后会询问是否允许通知：任务结束、出错或需要你处理时提醒。")
            }
        }
    }
}

/// Where the guide is: a dot for each page, and the line to the next one fills when a page is done.
private struct Steps: View {
    let count: Int
    let at: Int

    private func dot(_ i: Int) -> some View {
        ZStack {
            Circle().fill(i <= at ? Theme.accent : Theme.fill)
            if i < at {
                Image(systemName: "checkmark").foregroundStyle(Theme.accentText)
            } else {
                Text("\(i + 1)").foregroundStyle(i == at ? Theme.accentText : Theme.muted)
            }
        }
        .font(.system(size: 11, weight: .semibold))
        .frame(width: 26, height: 26)
        .animation(Theme.motion(0.24), value: at)
        .scaleEffect(i == at ? 1.08 : 1)
        .animation(Theme.motion(0.24, Theme.back), value: at)
    }

    var body: some View {
        HStack(spacing: 0) {
            ForEach(0..<count, id: \.self) { i in
                dot(i)
                if i < count - 1 {
                    ZStack {
                        Theme.border
                        Theme.accent.scaleEffect(x: i < at ? 1 : 0, anchor: .leading)
                    }
                    .frame(height: 2)
                    .clipShape(.capsule)
                    .padding(.horizontal, 4)
                    .animation(Theme.motion(0.38), value: at)
                }
            }
        }
        .accessibilityHidden(true)
    }
}

/// The guide's page, in a stack so that settings can open their own pages.
private struct GuidePages<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        @Bindable var nav = Nav.shared
        NavigationStack(path: $nav.pages) {
            ScrollView { VStack(alignment: .leading, spacing: Theme.between) { content }.leading() }
                .scrollDismissesKeyboard(.interactively)
                .background(Theme.bg)
                .bars()
                .toolbar(.hidden, for: .navigationBar)
                .navigationDestination(for: Nav.Page.self) { SettingsPage(page: $0).navigationBarTitleDisplayMode(.inline) }
        }
        .tint(Theme.accent)
    }
}
