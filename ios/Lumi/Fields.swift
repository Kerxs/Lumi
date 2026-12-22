import SwiftUI

/// A list of settings; the "more" ones only while they are unfolded.
struct Fields: View {
    let fields: [Field]

    var body: some View {
        ForEach(fields.filter { $0.more != true || Settings.shared.moreOpen }, id: \.key) { FieldView(f: $0) }
    }
}

struct GroupCard: View {
    let id: String

    var body: some View {
        if let g = Settings.shared.group(id) {
            Card(title: g.title, subtitle: g.subtitle ?? "") { Fields(fields: g.fields) }
        }
    }
}

private struct FieldView: View {
    let f: Field
    private var settings: Settings { .shared }

    private var value: Binding<String> {
        Binding { settings[f.id] } set: { if $0 != settings[f.id] { settings[f.id] = $0 } }
    }

    private var wrong: Bool {
        guard let n = Double(f.value.trimmingCharacters(in: .whitespaces)) else { return true }
        return n < f.min ?? -.infinity || n > f.max ?? .infinity
    }

    private func plain(_ n: Double?) -> String { n.map { $0.formatted(.number.grouping(.never)) } ?? "" }

    var body: some View {
        switch f.type {
        case "heading":
            Text(f.label).font(.subheadline.weight(.medium)).foregroundStyle(Theme.text).padding(.top, 4)
        case "switch":
            SwitchRow(label: f.label, hint: f.hint ?? "", on: Binding { f.value.lowercased() == "true" } set: { settings[f.id] = $0 ? "true" : "false" })
        case "percent":
            let percent = ((Double(f.value) ?? 0) * 100).rounded()
            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    Text(f.label).font(.subheadline).foregroundStyle(Theme.text).leading()
                    Text("\(Int(percent))%").font(.subheadline.weight(.medium)).foregroundStyle(Theme.accent)
                }
                Slider(value: Binding { percent } set: { settings[f.id] = String(format: "%.2f", $0 / 100) }, in: 0...100, step: 5) { Text(f.label) }
                    .tint(Theme.accent)
                Hint(f.hint ?? "")
            }
        case "number":
            Input(label: f.label + (f.suffix.map { "（\($0)）" } ?? ""), value: value,
                  hint: wrong ? "范围 \(plain(f.min)) – \(plain(f.max))" : f.hint ?? "", bad: wrong,
                  keyboard: (f.decimals ?? 0) > 0 ? .decimalPad : .numberPad)
        case "text", "secret":
            Input(label: f.label, value: value, hint: f.hint ?? "", secret: f.type == "secret")
        case "choice" where f.id == "tiku.ai_mode":
            ModeCards(value: value)
        case "choice":
            VStack(alignment: .leading, spacing: 6) {
                Text(f.label).font(.subheadline).foregroundStyle(Theme.text)
                let options = f.options ?? []
                if options.count <= 3 {
                    Segmented(options: options.map { ($0.value, $0.label) }, value: value)
                } else {
                    Flow { ForEach(options) { o in Chip(text: o.label, on: o.value == f.value) { settings[f.id] = o.value } } }
                }
                Hint(f.hint ?? "")
            }
        case "providers":
            Providers(f: f)
        case "aiprovider":
            ServiceRow(label: f.label)
        case "model":
            ModelPicker(label: f.label, value: value, endpoint: settings["tiku.endpoint"], key: settings["tiku.key"])
        case "backupproviders":
            Backups()
        case "more":
            Button { withAnimation(Theme.motion(0.24)) { settings.moreOpen.toggle() } } label: {
                MenuLine(title: f.label, text: settings.moreOpen ? "" : (f.hint ?? "") + "，一般不用改",
                         mark: settings.moreOpen ? "chevron.up" : "chevron.down")
            }
            .buttonStyle(.plain)
        case "aitest":
            TestRow()
        default:
            EmptyView()
        }
    }
}

private struct ModeCards: View {
    @Binding var value: String
    private let modes = [
        ("economy", "经济", "一次问 10 题，只要答案，最省", "费用 ×1"),
        ("balanced", "均衡（推荐）", "一次问 5 题，每题先写一句依据", "约 ×1.5"),
        ("quality", "质量", "一次问 3 题，写清依据并复核，最准", "约 ×2.2"),
    ]

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("答题模式").font(.subheadline).foregroundStyle(Theme.text)
            ForEach(modes, id: \.0) { m in
                Button { value = m.0 } label: {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(m.1).font(.subheadline.weight(.medium)).foregroundStyle(Theme.text)
                        Text(m.2).font(.footnote).foregroundStyle(Theme.muted)
                        Hint(m.3)
                    }
                    .leading()
                    .padding(.horizontal, 14).padding(.vertical, 12)
                    .panel(border: value == m.0 ? Theme.accent : Theme.border, radius: Theme.radius, width: value == m.0 ? 2 : 1)
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(value == m.0 ? .isSelected : [])
            }
        }
    }
}

struct Tick: View {
    let on: Bool

    var body: some View {
        Image(systemName: on ? "checkmark.square.fill" : "square").font(.title3).foregroundStyle(on ? Theme.accent : Theme.faint)
    }
}

/// 答题方式: the mode, then the sources with their place in the order.
private struct Providers: View {
    let f: Field

    var body: some View {
        let choices = f.choices ?? []
        let several = choices.filter { ($0.order ?? 0) > 0 }.count > 1
        VStack(alignment: .leading, spacing: 8) {
            Text(f.label).font(.subheadline).foregroundStyle(Theme.text)
            Segmented(options: (f.modes ?? []).map { ($0.value, $0.label) },
                      value: Binding { f.mode ?? "none" } set: { Settings.shared[f.id] = Core.call("answerMode", [f.value, $0]) })
            Hint((f.modes ?? []).first { $0.value == f.mode }?.hint ?? "")
            ForEach(choices) { o in
                let order = o.order ?? 0
                Button { Settings.shared[f.id] = Core.call("toggleProvider", [f.value, o.value]) } label: {
                    HStack(spacing: 8) {
                        Tick(on: order > 0)
                        VStack(alignment: .leading, spacing: 1) {
                            Text(o.label + (order > 0 && several ? "（第 \(order) 个查询）" : "")).font(.subheadline).foregroundStyle(Theme.text)
                            Hint(o.hint ?? "")
                        }
                        .leading()
                    }
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(order > 0 ? .isSelected : [])
            }
            if !choices.isEmpty { Hint(f.hint ?? "") }
        }
    }
}

/// 模型服务商: the one in use; opens 选择服务商.
private struct ServiceRow: View {
    let label: String

    var body: some View {
        let s = Settings.shared.form.service
        VStack(alignment: .leading, spacing: 6) {
            Text(label).font(.subheadline).foregroundStyle(Theme.text)
            NavigationLink(value: Nav.Page.services(backup: false)) {
                MenuLine(title: !s.name.isEmpty ? s.name : s.endpoint.isEmpty ? "未选择" : "请重新选择",
                         text: s.endpoint.isEmpty ? "国内、海外常用服务，或你自己的服务" : s.endpoint)
                    .panel(radius: Theme.radius)
            }
            .buttonStyle(.plain)
            if let c = s.console, !c.isEmpty, let url = URL(string: c) {
                SwiftUI.Link("获取 API Key", destination: url).font(.footnote).tint(Theme.accent).underline()
            }
        }
    }
}

/// Type a model's name, or pick one the service lists (fetched by itself once address and key are there).
struct ModelPicker: View {
    let label: String
    @Binding var value: String
    let endpoint: String
    let key: String
    @State private var busy = false
    @State private var error = ""
    @State private var hidden = 0
    @State private var models: [String] = []
    @State private var again = 0

    private var text: String {
        if busy { return "正在获取模型列表…" }
        if !error.isEmpty { return "获取模型列表失败：" + error }
        if models.isEmpty { return "填写模型名称；填好服务商和 API Key 后会列出可用的模型" }
        return "\(models.count) 个能答题的模型，点一个即可使用" + (hidden > 0 ? "（已隐藏 \(hidden) 个向量、语音、绘图等模型）" : "")
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Input(label: label, value: $value, hint: text)
            if !models.isEmpty {
                Flow { ForEach(models.prefix(80), id: \.self) { m in Chip(text: m, on: m == value) { value = m } } }
            }
            if !busy && !endpoint.isEmpty {
                Button("重新获取模型列表") { again += 1 }.buttonStyle(Btn())
            }
        }
        // starts again when one of them changes; an answer for the old address is then not wanted
        .task(id: [endpoint, key, "\(again)"]) {
            models = []
            error = ""
            busy = false
            if endpoint.isEmpty || (again == 0 && key.trimmingCharacters(in: .whitespaces).isEmpty) { return }
            try? await Task.sleep(for: .milliseconds(900))
            if Task.isCancelled { return }
            busy = true
            let r = Core.read(ModelsAnswer.self, await Core.later("listModels", [endpoint, key, Settings.shared["tiku.http_proxy"]]))
            if Task.isCancelled { return }
            busy = false
            hidden = r?.hidden ?? 0
            models = r?.models ?? []
            if r?.ok != true { error = r?.error ?? "没有回答" }
        }
    }
}

/// 备用服务商: tried in this order when the first choice fails.
private struct Backups: View {
    private var settings: Settings { .shared }

    private func edit(_ i: Int) {
        let b = i < 0 ? nil : settings.form.backups[i]
        Nav.shared.draft = .init(endpoint: b?.endpoint ?? "", key: b?.key ?? "", model: b?.model ?? "")
        Nav.shared.pages.append(.backup(i))
    }

    var body: some View {
        let list = settings.form.backups
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("备用服务商").font(.subheadline).foregroundStyle(Theme.text)
                    Hint("上面的服务商出错（连不上、超时、Key 无效、额度不足）时按顺序换下一个")
                }
                .leading()
                Button("添加") { edit(-1) }.buttonStyle(Btn()).disabled(!settings.form.canAddBackup)
            }
            ForEach(Array(list.enumerated()), id: \.offset) { i, b in
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 10) {
                        Tag(text: "\(i + 2)", front: Theme.accent, back: Theme.accentSoft)
                        VStack(alignment: .leading, spacing: 1) {
                            Text(b.name.isEmpty ? b.endpoint : b.name).font(.subheadline).foregroundStyle(Theme.text).lineLimit(1)
                            Hint(b.problem.isEmpty ? b.model : b.problem, b.problem.isEmpty ? Theme.muted : Theme.warning)
                        }
                    }
                    Flow {
                        if i > 0 { Chip(text: "上移") { settings.moveBackup(i, -1) } }
                        if i < list.count - 1 { Chip(text: "下移") { settings.moveBackup(i, 1) } }
                        Chip(text: "设为首选") { settings.promoteBackup(i) }
                        Chip(text: "编辑") { edit(i) }
                        Chip(text: "删除") { settings.removeBackup(i) }
                    }
                }
                .leading()
                .padding(12)
                .panel(border: b.problem.isEmpty ? Theme.border : Theme.warning, radius: Theme.radius)
            }
            if list.isEmpty {
                Hint("还没有备用服务商：上面的服务商出错时，AI 答不了的题会随机作答或留空。", Theme.faint)
            }
        }
    }
}

/// One tiny question to the chosen model, so that a wrong key shows now and not during the run.
private struct TestRow: View {
    @State private var busy = false
    @State private var good: Bool?
    @State private var text = ""

    private var what: [String] { ["tiku.endpoint", "tiku.key", "tiku.model", "tiku.http_proxy"].map { Settings.shared[$0] } }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Button(busy ? "正在测试…" : "测试一下") {
                let asked = what
                busy = true
                Task {
                    let began = Date.now
                    let why = await Core.later("testAi", asked)
                    busy = false
                    if asked != what { return }
                    good = why.isEmpty
                    text = why.isEmpty ? String(format: "✓ 可以使用，%.1f 秒回答", Date.now.timeIntervalSince(began)) : why
                }
            }
            .buttonStyle(Btn(kind: good == true ? .secondary : .primary, full: true))
            .disabled(busy || what[0].isEmpty || what[2].isEmpty)
            Hint(good == nil ? "选好模型后点一下，确认 API Key 和模型都能用" : text,
                 good == nil ? Theme.muted : good == true ? Theme.success : Theme.danger)
        }
        .onChange(of: what) { good = nil }
    }
}
