import SwiftUI

/// Use this address, for the first choice or for the backup being edited, and go back to the page
/// that opened the picker.
@MainActor
private func pick(_ endpoint: String, backup: Bool) {
    if backup {
        Nav.shared.draft.endpoint = endpoint
    } else {
        Settings.shared["tiku.endpoint"] = endpoint
    }
    Nav.shared.pages.removeAll {
        switch $0 {
        case .services, .region, .lan: true
        default: false
        }
    }
}

/// 选择服务商: the regions.
struct ServicesPage: View {
    let backup: Bool

    private func text(_ r: ServiceRegion) -> String {
        let now = backup ? Nav.shared.draft.endpoint : Settings.shared.form.service.endpoint
        if let s = r.services.first(where: { $0.endpoint == now }) { return "正在使用：" + s.name }
        return r.id == "custom" && r.services.isEmpty ? "中转站、公司网关等，自己添加" : "\(r.services.count) 个服务"
    }

    var body: some View {
        PageBody {
            Card {
                Options {
                    ForEach(Settings.shared.form.regions) { r in
                        NavigationLink(value: Nav.Page.region(r.id, backup: backup)) { MenuLine(title: r.label, text: text(r)) }
                    }
                    if !backup {
                        NavigationLink(value: Nav.Page.lan) {
                            MenuLine(title: "局域网模型", text: "同一 Wi-Fi 电脑上的 llama.cpp、Ollama、LM Studio")
                        }
                    }
                }
                .buttonStyle(RowPress())
            }
            Hint("都需要兼容 OpenAI 接口。海外服务在国内通常需要网络代理。").padding(.horizontal, 8)
        }
        .navigationTitle("选择服务商")
    }
}

/// The services of one region.
struct RegionPage: View {
    let id: String
    let backup: Bool
    private var settings: Settings { .shared }

    private func remove(_ s: Service) {
        var changes = ["tiku.custom_providers": Core.call("removeCustomProvider", [settings["tiku.custom_providers"], s.endpoint])]
        if settings.form.service.endpoint == s.endpoint { changes["tiku.endpoint"] = "" }
        settings.set(changes)
    }

    private func row(_ s: Service, _ now: String) -> some View {
        HStack(spacing: 4) {
            OptionRow(title: s.name, hint: s.endpoint, on: s.endpoint == now, short: true) { pick(s.endpoint, backup: backup) }
            if s.custom == true {
                Button("删除") { remove(s) }.buttonStyle(Btn(kind: .ghost))
            }
        }
    }

    var body: some View {
        let region = settings.form.regions.first { $0.id == id }
        let now = backup ? Nav.shared.draft.endpoint : settings.form.service.endpoint
        PageBody {
            if let list = region?.services, !list.isEmpty {
                Card {
                    Options { ForEach(list) { row($0, now) } }
                }
            }
            if id == "custom" {
                AddService(backup: backup)
            } else {
                Hint("选好后到“API Key”里填写这个服务的密钥。").padding(.horizontal, 8)
            }
        }
        .navigationTitle(region?.label ?? "")
    }
}

private struct AddService: View {
    let backup: Bool
    @State private var name = ""
    @State private var url = ""
    @State private var error = ""

    var body: some View {
        Card(title: "添加自定义服务", subtitle: "中转站、公司内部网关等兼容 OpenAI 接口的服务", icon: "plus.circle") {
            Cell(top: Theme.row, bottom: Theme.row) { Input(label: "名称", value: $name) }
            Rule()
            Cell(top: Theme.row) {
                Input(label: "接口地址", value: $url, hint: error.isEmpty ? "地址填到 /v1，不要带 /chat/completions" : error,
                      bad: !error.isEmpty, keyboard: .URL, example: "https://api.example.com/v1")
                    .onChange(of: url) { error = "" }
                Button("保存并使用") { save() }.buttonStyle(Btn(kind: .primary, full: true))
            }
        }
    }

    private func save() {
        let saved = Settings.shared["tiku.custom_providers"]
        guard let r = Core.read(Saved.self, Core.call("addCustomProvider", [saved, name, url])) else { return }
        if r.ok == true, let list = r.value {
            Settings.shared["tiku.custom_providers"] = list
            pick(r.endpoint ?? "", backup: backup)
        } else {
            error = r.error ?? ""
        }
    }
}

/// 局域网模型: ask a computer in the same network for its models.
struct LanPage: View {
    @State private var host = ""
    @State private var busy = false
    @State private var error = ""
    @State private var found: [LanServer] = []

    private func use(_ server: LanServer, _ model: String) {
        let saved = Settings.shared["tiku.custom_providers"]
        let name = "局域网 " + (URL(string: server.endpoint)?.host() ?? server.endpoint)
        let r = Core.read(Saved.self, Core.call("addCustomProvider", [saved, name, server.endpoint]))
        Settings.shared.set([
            "tiku.custom_providers": r?.ok == true ? r?.value ?? saved : saved,
            "tiku.endpoint": server.endpoint,
            "tiku.model": model,
        ])
        pick(server.endpoint, backup: false)
    }

    private func detect() {
        busy = true
        error = ""
        found = []
        Task {
            let r = Core.read(LanAnswer.self, await Core.later("detectLanModels", [host]))
            busy = false
            found = r?.found ?? []
            error = r?.ok == true ? "" : (r?.error ?? "检测失败") + "。第一次检测时系统会询问是否允许访问本地网络，允许后再试一次。"
        }
    }

    var body: some View {
        PageBody {
            Card(title: "检测", subtitle: "在电脑上先启动模型服务（llama.cpp、Ollama、LM Studio 等），填电脑的局域网地址", icon: "desktopcomputer") {
                Cell {
                    Input(label: "电脑的局域网地址", value: $host, hint: error.isEmpty ? "检测后点一个模型即可使用" : error,
                          bad: !error.isEmpty, keyboard: .URL, example: "192.168.1.10")
                    Button(busy ? "正在检测…" : "检测") { detect() }
                        .buttonStyle(Btn(full: true))
                        .disabled(busy || host.trimmingCharacters(in: .whitespaces).isEmpty)
                }
                if !found.isEmpty {
                    Rule()
                    Options {
                        ForEach(found) { s in
                            ForEach(s.models, id: \.self) { m in
                                Button { use(s, m) } label: { MenuLine(title: m, text: s.endpoint) }.buttonStyle(RowPress())
                            }
                        }
                    }
                }
            }
        }
        .navigationTitle("局域网模型")
    }
}

/// Add or change one backup service.
struct BackupPage: View {
    let index: Int
    @State private var error = ""

    private func save() {
        let d = Nav.shared.draft
        let args = [Settings.shared.backupList, "\(index)", d.endpoint, d.key, d.model]
        guard let r = Core.read(Saved.self, Core.call("saveBackup", args)) else { return }
        error = r.error ?? ""
        if error.isEmpty, let list = r.value {
            Settings.shared.backupList = list
            Nav.shared.pages.removeLast()
        }
    }

    var body: some View {
        @Bindable var nav = Nav.shared
        let all = Settings.shared.form.regions.flatMap(\.services)
        let name = all.first { $0.endpoint == nav.draft.endpoint }?.name ?? (nav.draft.endpoint.isEmpty ? "选择服务商" : nav.draft.endpoint)
        PageBody {
            Card {
                Cell(top: Theme.row, bottom: Theme.row) {
                    NavigationLink(value: Nav.Page.services(backup: true)) { MenuLine(title: name, text: nav.draft.endpoint) }
                        .buttonStyle(RowPress(filled: true))
                }
                Rule()
                Cell(top: Theme.row, bottom: Theme.row) { Input(label: "API Key", value: $nav.draft.key, secret: true) }
                Rule()
                Cell(top: Theme.row) {
                    ModelPicker(label: "模型名称", value: $nav.draft.model, endpoint: nav.draft.endpoint, key: nav.draft.key)
                    Hint(error, Theme.warning)
                    Button("保存") { save() }.buttonStyle(Btn(kind: .primary, full: true))
                }
            }
        }
        .navigationTitle(index < 0 ? "添加备用服务商" : "编辑备用服务商")
    }
}
