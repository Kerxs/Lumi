import SwiftUI

@main
struct LumiApp: App {
    @Environment(\.scenePhase) private var phase

    var body: some Scene {
        WindowGroup { RootView() }
            .onChange(of: phase) {
                // .inactive (a call, the control centre) is no reason to pause
                if phase == .background { Run.shared.toBackground() }
                if phase == .active { Run.shared.toForeground() }
            }
    }
}

struct RootView: View {
    @State private var ready = false
    @State private var broken = false

    private var scheme: ColorScheme? {
        ["dark": .dark, "light": .light][Prefs.shared.theme]
    }

    private func begin() {
        broken = false
        do {
            try Core.setup()
        } catch {
            // nothing is saved without its key: not even a new one in place of the old
            print("setup: \(error)")
            broken = true
            return
        }
#if DEBUG
        TestSetup.prepare()
#endif
        Settings.shared.load()
        Splash.shared.done = !(Prefs.shared.splash && Prefs.shared.motion)
        Nav.shared.guide = Prefs.shared.guide < GuideVersion.guide || Prefs.shared.statement < GuideVersion.statement
        ready = true
        Task {
            await Splash.shared.wait()
            await Updates.shared.hotfix()
            if Prefs.shared.autoUpdate { await Updates.shared.check(byUser: false) }
        }
    }

    var body: some View {
        ZStack(alignment: .bottom) {
            Theme.bg.ignoresSafeArea()
            if broken {
                VStack(spacing: 14) {
                    Text("系统钥匙串暂时不可用，无法读取保存的账号。请解锁设备后重试。")
                        .font(.subheadline).foregroundStyle(Theme.text).multilineTextAlignment(.center)
                    Button("重试") { begin() }.buttonStyle(Btn(kind: .primary))
                }
                .padding(24)
                .frame(maxHeight: .infinity)
            } else if ready {
                Group {
                    if Nav.shared.guide { GuideView() } else { MainView() }
                }
                .paging(Nav.shared.guide ? 0 : 1)
                if !Splash.shared.done { SplashView() }
            }
            if !Nav.shared.toast.isEmpty {
                Text(Nav.shared.toast).font(.footnote).foregroundStyle(Theme.accentText)
                    .padding(.horizontal, 16).padding(.vertical, 11)
                    .background(Theme.accent, in: .rect(cornerRadius: Theme.radius))
                    .padding(.horizontal, 20).padding(.bottom, 76)
                    .allowsHitTesting(false)
                    .transition(.opacity)
            }
        }
        .animation(Theme.motion(0.24), value: Nav.shared.toast)
        .tint(Theme.accent)
        .preferredColorScheme(scheme)
        // after SwiftUI has set its own
        .onChange(of: Prefs.shared.theme, initial: true) { Task { Theme.follow() } }
        .task { if !ready { begin() } }
    }
}

private struct MainView: View {
    @Environment(\.openURL) private var open

    var body: some View {
        @Bindable var nav = Nav.shared
        @Bindable var updates = Updates.shared
        let prefs = Prefs.shared
        ZStack(alignment: .bottom) {
            VStack(spacing: 0) {
                BrandRow().padding(.horizontal, Theme.pad).padding(.top, 10).padding(.bottom, 2)
                TabView(selection: $nav.tab) {
                    RunView()
                        .paging(nav.tab == .run ? 0 : 1)
                        .tabItem { Label("课程任务", systemImage: "play.circle") }
                        .tag(Nav.Tab.run)
                    SettingsView()
                        .paging(nav.tab == .run ? 0 : 1, entering: true)
                        .tabItem { Label("设置", systemImage: "gearshape") }
                        .badge(Settings.shared.alerts.count)
                        .tag(Nav.Tab.settings)
                }
                .tint(Theme.accent)
            }
            if GlassLook.shared.drawn {
                FloatingBar(tab: $nav.tab, alert: !Settings.shared.alerts.isEmpty).ignoresSafeArea(.keyboard)
            }
            Dialogs()
        }
        // what is under the glass changes without a finger: another page, another look
        .onChange(of: nav.tab) { GlassLook.shared.moving() }
        .onChange(of: nav.pages) { GlassLook.shared.moving() }
        .onChange(of: [prefs.theme, prefs.black ? "black" : "", prefs.accent.color, prefs.glass, prefs.glassPanes ? "panes" : ""]) { GlassLook.shared.moving() }
        .alert("有新版本 " + (updates.found?.version ?? ""), isPresented: $updates.asking) {
            Button("打开下载页面") { if let u = updates.found.flatMap({ URL(string: $0.url) }) { open(u) } }
            Button("取消", role: .cancel) {}
        } message: {
            Text(updates.found.map { $0.notes.isEmpty ? "在 GitHub 上可以下载新的安装包。" : String($0.notes.prefix(600)) } ?? "")
        }
        .alert("热更新", isPresented: Binding { !updates.fixNotes.isEmpty } set: { if !$0 { updates.fixNotes = "" } }) {
            Button("知道了") {}
        } message: {
            Text(updates.label + "\n更新内容\n" + updates.fixNotes)
        }
    }
}
