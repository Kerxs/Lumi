import SwiftUI

/// The rows of a card, with a line between them.
struct Fields: View {
    let fields: [Field]
    /// Something stands above them in the card.
    var follows = false

    var body: some View {
        let first = fields.first?.key
        ForEach(fields, id: \.key) { f in
            VStack(alignment: .leading, spacing: 0) {
                if follows || f.key != first { Rule() }
                FieldView(f: f)
            }
        }
    }
}

/// The cards of one section: each heading starts a new one and is its title. The "more" settings
/// only while they are unfolded.
struct GroupCard: View {
    let id: String
    /// Not right below a page's header with the same words.
    var titled = true

    private struct Part: Identifiable {
        let title: String
        var fields: [Field] = []
        var id: String { title }
    }

    private func parts(_ fields: [Field]) -> [Part] {
        var all = [Part(title: "")]
        for f in fields where f.more != true || Settings.shared.moreOpen {
            if f.type == "heading" {
                all.append(Part(title: f.label))
            } else {
                all[all.count - 1].fields.append(f)
            }
        }
        return all.filter { !$0.fields.isEmpty }
    }

    private func card(_ p: Part, of g: FieldGroup) -> some View {
        let own = p.title.isEmpty // begins without a heading: the section's own title
        let named = own && titled
        let subtitle = own ? g.subtitle : nil
        let icon = named ? sectionIcons[id] : nil
        return Card(title: named ? g.title : p.title, subtitle: subtitle ?? "", icon: icon ?? "") {
            Fields(fields: p.fields)
        }
    }

    var body: some View {
        if let g = Settings.shared.group(id) {
            let all = parts(g.fields)
            VStack(alignment: .leading, spacing: Theme.between) {
                ForEach(all) { card($0, of: g) }
            }
            .animation(Theme.motion(0.24), value: all.flatMap { $0.fields.map(\.key) }) // rows come and go with other settings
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
        case "switch":
            SwitchRow(label: f.label, hint: f.hint ?? "", on: Binding { f.value.lowercased() == "true" } set: { settings[f.id] = $0 ? "true" : "false" })
        case "percent":
            let percent = ((Double(f.value) ?? 0) * 100).rounded()
            Cell(top: Theme.row, bottom: Theme.row, spacing: 4) {
                HStack {
                    Text(f.label).font(.subheadline).foregroundStyle(Theme.text).leading()
                    Text("\(Int(percent))%").font(.subheadline.weight(.medium)).foregroundStyle(Theme.accent)
                }
                Slider(value: Binding { percent } set: { settings[f.id] = String(format: "%.2f", $0 / 100) }, in: 0...100, step: 5) { Text(f.label) }
                    .tint(Theme.accent)
                    .frame(minHeight: 44)
                Hint(f.hint ?? "")
            }
        case "number":
            Cell(top: Theme.row, bottom: Theme.row) {
                Input(label: f.label + (f.suffix.map { "（\($0)）" } ?? ""), value: value,
                      hint: wrong ? "范围 \(plain(f.min)) – \(plain(f.max))" : f.hint ?? "", bad: wrong,
                      keyboard: (f.decimals ?? 0) > 0 ? .decimalPad : .numberPad)
            }
        case "text", "secret":
            Cell(top: Theme.row, bottom: Theme.row) {
                Input(label: f.label, value: value, hint: f.hint ?? "", secret: f.type == "secret")
            }
        case "choice" where f.id == "tiku.ai_mode":
            Modes(label: f.label, value: value)
        case "choice":
            Choices(f: f, value: value)
        case "providers":
            Providers(f: f)
        case "aiprovider":
            ServiceRow(label: f.label)
        case "model":
            Cell(top: Theme.row, bottom: Theme.row) {
                ModelPicker(label: f.label, value: value, endpoint: settings["tiku.endpoint"], key: settings["tiku.key"], several: true)
            }
        case "backupproviders":
            Backups()
        case "more":
            Options {
                Button { withAnimation(Theme.motion(0.24)) { settings.moreOpen.toggle() } } label: {
                    MenuLine(title: f.label, text: settings.moreOpen ? "" : (f.hint ?? "") + "，一般不用改",
                             mark: settings.moreOpen ? "chevron.up" : "chevron.down")
                }
                .buttonStyle(RowPress())
            }
        case "aitest":
            TestRow()
        default:
            EmptyView()
        }
    }
}

/// What a list of options is about, above it.
private struct Heading: View {
    let text: String
    var hint = ""

    var body: some View {
        Cell(top: Theme.row, bottom: 0, spacing: 2) {
            Text(text).font(.subheadline).foregroundStyle(Theme.text)
            Hint(hint)
        }
    }
}

/// A few short choices share one line, more get a row each.
private struct Choices: View {
    let f: Field
    @Binding var value: String

    var body: some View {
        let options = f.options ?? []
        if options.count <= 3 {
            Cell(top: Theme.row, bottom: Theme.row, spacing: 8) {
                Text(f.label).font(.subheadline).foregroundStyle(Theme.text)
                Segmented(options: options.map { ($0.value, $0.label) }, value: $value)
                Hint(f.hint ?? "")
            }
        } else {
            VStack(alignment: .leading, spacing: 0) {
                Heading(text: f.label, hint: f.hint ?? "")
                Options {
                    ForEach(options) { o in
                        OptionRow(title: o.label, hint: o.hint ?? "", on: o.value == value) { value = o.value }
                    }
                }
            }
        }
    }
}

/// 答题模式: how the AI is asked, a card each with its cost in dots.
private struct Modes: View {
    let label: String
    @Binding var value: String

    private struct Mode: Identifiable {
        let id: String
        let name: String
        var tag = ""
        let hint: String
        let cost: Int
        let price: String
    }

    private static let all = [
        Mode(id: "economy", name: "经济", hint: "一次问 10 题，只要答案，最省", cost: 1, price: "费用 ×1"),
        Mode(id: "balanced", name: "均衡", tag: "推荐", hint: "一次问 5 题，每题先写一句依据", cost: 2, price: "约 ×1.5"),
        Mode(id: "quality", name: "质量", hint: "一次问 3 题，写清依据并复核，最准", cost: 3, price: "约 ×2.2"),
    ]

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Heading(text: label)
            VStack(spacing: 8) {
                ForEach(Self.all) { m in card(m) }
            }
            .padding(.horizontal, Theme.pad).padding(.vertical, Theme.row)
        }
    }

    private func card(_ m: Mode) -> some View {
        let on = (value.isEmpty ? "balanced" : value) == m.id
        let shape = RoundedRectangle(cornerRadius: Theme.radius, style: .continuous)
        return Button { value = m.id } label: {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 4) {
                    HStack(spacing: 8) {
                        Text(m.name).font(.subheadline.weight(.semibold)).foregroundStyle(Theme.text)
                        if !m.tag.isEmpty { Tag(text: m.tag, front: Theme.accent, back: Theme.accentSoft) }
                    }
                    Text(m.hint).font(.footnote).foregroundStyle(Theme.muted).multilineTextAlignment(.leading)
                    HStack(spacing: 4) {
                        ForEach(0..<3, id: \.self) { i in
                            Circle().fill(i < m.cost ? Theme.accent : Theme.borderStrong).frame(width: 8, height: 8)
                        }
                        Text(m.price).font(.caption).foregroundStyle(Theme.muted)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                Circle().strokeBorder(on ? Theme.accent : Theme.borderStrong, lineWidth: on ? 5 : 1.5)
                    .frame(width: 18, height: 18)
                    .accessibilityHidden(true)
            }
            .padding(.horizontal, 14).padding(.vertical, 12)
            .background(Theme.surfaceAlt, in: shape)
            .overlay(shape.strokeBorder(on ? Theme.accent : Theme.borderStrong, lineWidth: on ? 2 : 1))
            .contentShape(shape)
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// 答题方式: the mode, then the sources with their place in the order.
private struct Providers: View {
    let f: Field

    var body: some View {
        let choices = f.choices ?? []
        let modes = f.modes ?? []
        VStack(alignment: .leading, spacing: 0) {
            Cell(top: Theme.row, bottom: choices.isEmpty ? Theme.row : 0, spacing: 8) {
                Text(f.label).font(.subheadline).foregroundStyle(Theme.text)
                Segmented(options: modes.map { ($0.value, $0.label) },
                          value: Binding { f.mode ?? "none" } set: { Settings.shared[f.id] = Core.call("answerMode", [f.value, $0]) })
                Hint(modes.first { $0.value == f.mode }?.hint ?? "")
            }
            if !choices.isEmpty {
                Options { ForEach(choices) { row($0) } }
                Cell(top: 0, bottom: Theme.row) { Hint(f.hint ?? "") }
            }
        }
    }

    private func row(_ o: Choice) -> some View {
        let order = o.order ?? 0
        return OptionRow(title: o.label, hint: o.hint ?? "", on: order > 0, several: true, order: order) {
            Settings.shared[f.id] = Core.call("toggleProvider", [f.value, o.value])
        }
    }
}

/// 模型服务商: the one in use; opens 选择服务商.
private struct ServiceRow: View {
    let label: String

    var body: some View {
        let s = Settings.shared.form.service
        Cell(top: Theme.row, bottom: Theme.row, spacing: 8) {
            Text(label).font(.subheadline).foregroundStyle(Theme.text)
            NavigationLink(value: Nav.Page.services(backup: false)) {
                MenuLine(title: !s.name.isEmpty ? s.name : s.endpoint.isEmpty ? "未选择" : "请重新选择",
                         text: s.endpoint.isEmpty ? "国内、海外常用服务，或你自己的服务" : s.endpoint)
            }
            .buttonStyle(RowPress(filled: true))
            if let c = s.console, !c.isEmpty, let url = URL(string: c) {
                SwiftUI.Link(destination: url) { ChipFace(text: "获取 API Key") }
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
    /// More than one can be chosen: the service of the run, not a backup.
    var several = false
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

    @ViewBuilder private func choices(_ now: ModelList) -> some View {
        Flow {
            ForEach(models.prefix(80), id: \.self) { m in
                let place = (now.models.firstIndex(of: m) ?? -1) + 1
                ModelChip(name: m, place: place, can: place > 0 ? now.models.count > 1 : !now.full) {
                    Settings.shared.set(Settings.shared.modelList("pick", m).set)
                } toggle: {
                    Settings.shared.set(Settings.shared.modelList("toggle", m).set)
                }
            }
        }
        Hint(now.note)
        if now.canEnable {
            Button("启用多 AI 审题") { Settings.shared["tiku.ai_review"] = "true" }.buttonStyle(Btn(kind: .primary))
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Input(label: label, value: $value, hint: text)
            if !models.isEmpty && several {
                choices(Settings.shared.modelList())
            } else if !models.isEmpty {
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

/// A model: its name makes it the first choice, the mark behind it adds it to those chosen or takes it away.
private struct ModelChip: View {
    let name: String
    let place: Int
    let can: Bool
    let pick: () -> Void
    let toggle: () -> Void

    var body: some View {
        let front = place == 1 ? Theme.accentText : place > 1 ? Theme.accent : Theme.text
        HStack(spacing: 0) {
            Button(action: pick) {
                Text(place > 1 ? "\(place) · \(name)" : name).font(.footnote.weight(place > 0 ? .semibold : .regular)).lineLimit(1)
                    .padding(.leading, 14).frame(minHeight: 36).contentShape(.rect)
            }
            .accessibilityAddTraits(place == 1 ? .isSelected : [])
            Button(action: toggle) {
                Image(systemName: place > 0 ? "xmark" : "plus").font(.system(size: 12, weight: .semibold))
                    .opacity(can ? 1 : 0.35).frame(width: 40, height: 36).contentShape(.rect)
            }
            .disabled(!can)
            .accessibilityLabel((place > 0 ? "移除 " : "添加 ") + name)
        }
        .buttonStyle(.plain)
        .foregroundStyle(front)
        .background(place == 1 ? Theme.accent : place > 1 ? Theme.accentSoft : Theme.fill, in: .capsule)
        .padding(.vertical, 4)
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
        Cell(top: Theme.row, bottom: Theme.row, spacing: 10) {
            HStack(spacing: Theme.gap) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("备用服务商").font(.subheadline).foregroundStyle(Theme.text)
                    Hint("上面的服务商出错（连不上、超时、Key 无效、额度不足）时按顺序换下一个")
                }
                .leading()
                Button("添加") { edit(-1) }.buttonStyle(Btn()).disabled(!settings.form.canAddBackup)
            }
            ForEach(Array(list.enumerated()), id: \.offset) { i, b in
                VStack(alignment: .leading, spacing: 6) {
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
                .panel(Theme.surfaceAlt, radius: Theme.radius)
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
        Cell(top: Theme.row, bottom: Theme.row, spacing: 8) {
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
