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
        Nav.shared.guide = Prefs.shared.guide < GuideVersion.guide || Prefs.shared.statement < GuideVersion.statement
        ready = true
        Task {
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
                if Nav.shared.guide { GuideView() } else { MainView() }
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
        .preferredColorScheme(scheme)
        .task { if !ready { begin() } }
    }
}

private struct MainView: View {
    @Environment(\.openURL) private var open

    var body: some View {
        @Bindable var nav = Nav.shared
        @Bindable var updates = Updates.shared
        ZStack {
            TabView(selection: $nav.tab) {
                RunView()
                    .tabItem { Label("课程任务", systemImage: "play.circle") }
                    .tag(Nav.Tab.run)
                SettingsView()
                    .tabItem { Label("设置", systemImage: "gearshape") }
                    .badge(Settings.shared.alerts.count)
                    .tag(Nav.Tab.settings)
            }
            .tint(Theme.accent)
            Dialogs()
        }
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
