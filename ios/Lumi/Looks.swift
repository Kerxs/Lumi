import SwiftUI

/// A window in small, in the light or the dark look; `split`: half of each (跟随系统).
struct LookPicture: View {
    var dark = true
    var black = false
    var split = false
    /// 液态玻璃: colours go on under the bar. 1 标准, 2 极致.
    var glass = 0
    /// The picture is 60 by 42 of these.
    var unit: CGFloat = 1

    struct Paint {
        let page: Color
        let card: Color
        let line: Color
        let accent: Color
    }

    private func paint(dark: Bool) -> Paint {
        let picked = Prefs.shared.accent
        return Paint(
            page: Theme.solid(Look.page(dark: dark, black: black)),
            card: Theme.solid(Look.card(dark: dark, black: black)),
            line: dark ? Color.white.opacity(0.19) : Color.black.opacity(0.13),
            accent: Theme.solid(dark ? picked.dark.accent : picked.light.accent)
        )
    }

    nonisolated private static func draw(_ g: GraphicsContext, _ p: Paint, _ u: CGFloat, glass: Int) {
        func box(_ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat, _ round: CGFloat, _ color: Color) {
            let place = CGRect(x: x * u, y: y * u, width: w * u, height: h * u)
            g.fill(Path(roundedRect: place, cornerRadius: round * u), with: .color(color))
        }
        box(0, 0, 60, 42, 0, p.page)
        // two tiles
        for x: CGFloat in [5, 31] {
            box(x, 5, 24, 11, 2.5, p.card)
            box(x + 3, 8, 10, 2, 1, p.line)
            box(x + 3, 11.5, 18, 1.6, 0.8, p.line)
            box(x + 3, 11.5, x < 10 ? 12.6 : 7.2, 1.6, 0.8, p.accent)
        }
        // three buttons
        for x: CGFloat in [5, 22, 39] { box(x, 20, 16, 6, 3, x < 10 ? p.accent : p.line) }
        // the bar below
        if glass > 0 {
            let colours: [Color] = [
                Color(red: 0.23, green: 0.51, blue: 0.96), Color(red: 0.66, green: 0.33, blue: 0.97),
                Color(red: 0.93, green: 0.28, blue: 0.6), Color(red: 0.98, green: 0.45, blue: 0.09),
            ]
            for (i, colour) in colours.enumerated() {
                box(12 + 10 * CGFloat(i), 28.4, 6, glass > 1 ? 5.6 : 4.6, 2.4, colour.opacity(glass > 1 ? 0.85 : 0.5))
            }
        }
        box(5, 30, 50, 8, 4, glass > 0 ? p.card.opacity(0.45) : p.card)
        for x: CGFloat in [11, 22.6, 34.2, 45.8] { box(x, 32.4, 3.2, 3.2, 1.6, x < 20 ? p.accent : p.line) }
    }

    var body: some View {
        let whole = paint(dark: dark && !split)
        let half = paint(dark: true)
        let u = unit
        let both = split
        let level = glass
        Canvas { g, size in
            Self.draw(g, whole, u, glass: level)
            if both {
                var right = g
                right.clip(to: Path(CGRect(x: size.width / 2, y: 0, width: size.width / 2, height: size.height)))
                Self.draw(right, half, u, glass: level)
            }
        }
        .frame(width: 60 * unit, height: 42 * unit)
        .clipShape(.rect(cornerRadius: 7 * unit))
        .overlay(RoundedRectangle(cornerRadius: 7 * unit).strokeBorder(Theme.borderStrong, lineWidth: 1))
        .accessibilityHidden(true)
    }
}

/// 外观与动画.
struct LooksPage: View {
    var body: some View {
        @Bindable var prefs = Prefs.shared
        PageBody {
            LookNow()
            ModeCard()
            BlackCard()
            Card(title: "主题颜色", subtitle: "用在按钮、进度条和选中的地方", icon: "paintpalette") {
                Cell { AccentPicker() }
            }
            GlassCard()
            Card(title: "动画", icon: "play") {
                SwitchRow(label: "界面动画", hint: "页面和卡片的过渡；关掉后立即切换", on: $prefs.motion)
                Rule()
                SwitchRow(label: "启动动画", hint: "打开应用时播放图标动画", on: $prefs.splash)
            }
            Card(title: "提醒", icon: "bell") {
                SwitchRow(label: "运行结束提醒", hint: "任务结束时用系统通知告诉你", on: $prefs.alertOnFinish)
            }
        }
        .navigationTitle("外观与动画")
    }
}

/// The look as it is now: a picture of it, and its name.
private struct LookNow: View {
    @Environment(\.colorScheme) private var scheme
    private var prefs: Prefs { .shared }

    private var name: String {
        let look = scheme == .dark ? (prefs.black ? "纯黑" : "深色") : "浅色"
        return look + (prefs.theme == "system" ? " · 跟随系统" : "")
    }

    private func chip(_ text: String, dot: Color?) -> some View {
        HStack(spacing: 7) {
            if let dot { Circle().fill(dot).frame(width: 12, height: 12) }
            Text(text).font(.caption).foregroundStyle(Theme.text).lineLimit(1)
        }
        .padding(.horizontal, 12)
        .frame(minHeight: 28)
        .background(Theme.surface, in: .capsule)
        .accessibilityElement(children: .combine)
    }

    var body: some View {
        HStack(spacing: 18) {
            LookPicture(dark: scheme == .dark, black: prefs.black, glass: 0, unit: 2.2)
            VStack(alignment: .leading, spacing: 8) {
                Text("外观").font(.system(size: 24, weight: .bold)).foregroundStyle(Theme.text)
                    .accessibilityAddTraits(.isHeader)
                Flow(lines: 8) {
                    chip(name, dot: nil)
                    chip(prefs.accent.name, dot: Theme.accent)
                }
            }
            .leading()
        }
        .padding(.horizontal, 4)
        .appearing()
    }
}

private struct ModeCard: View {
    private var prefs: Prefs { .shared }

    private func row(_ title: String, _ value: String, _ picture: LookPicture) -> some View {
        OptionRow(title: title, picture: picture, on: prefs.theme == value) {
            if prefs.theme == value { return }
            Theme.fade()
            prefs.theme = value
        }
    }

    var body: some View {
        Card(title: "明暗", icon: "eye") {
            Options {
                row("跟随系统", "system", LookPicture(black: prefs.black, split: true))
                row("浅色", "light", LookPicture(dark: false))
                row("深色", "dark", LookPicture(black: prefs.black))
            }
        }
    }
}

private struct BlackCard: View {
    private var prefs: Prefs { .shared }

    private func row(_ title: String, _ hint: String, _ value: Bool) -> some View {
        OptionRow(title: title, hint: hint, picture: LookPicture(black: value), on: prefs.black == value) {
            if prefs.black == value { return }
            Theme.fade()
            prefs.black = value
        }
    }

    var body: some View {
        Card(title: "深色背景", icon: "eye.slash") {
            Options {
                row("深灰", "", false)
                row("纯黑", "OLED 屏幕更省电", true)
            }
        }
    }
}

private struct GlassCard: View {
    static let levels = ["standard": 1, "ultra": 2]
    @Environment(\.colorScheme) private var scheme
    private var prefs: Prefs { .shared }

    private func row(_ title: String, _ hint: String, _ value: String) -> some View {
        let picture = LookPicture(dark: scheme == .dark, black: prefs.black, glass: 0)
        return OptionRow(title: title, hint: hint, picture: picture, on: prefs.glass == value) {
            if prefs.glass == value { return }
            Theme.fade()
            prefs.glass = value
        }
    }

    var body: some View {
        Card(title: "液态玻璃", subtitle: "按钮等可以点的地方变成玻璃", icon: "circle.dotted") {
            Options {
                row("关闭", GlassLook.native ? "底栏由系统显示，仍是玻璃" : "", "none")
                row("标准", "更柔和，字更清楚", "standard")
                row("极致", "更透", "ultra")
            }
            if prefs.glass != "none" {
                SwitchRow(label: "底板也用液态玻璃", hint: "底栏变成透明玻璃，弹窗变成磨砂玻璃；关闭时是实色" + (GlassLook.native ? "（底栏由系统显示，仍是玻璃）" : ""),
                          on: Binding { prefs.glassPanes } set: { prefs.glassPanes = $0 })
                Cell(top: 0) { Hint(GlassLook.native ? "正在使用系统自带的液态玻璃" : "系统没有液态玻璃，正在使用应用内置的") }
            }
        }
    }
}

/// 主题颜色: the presets, and with “+” a rainbow and a field for any other colour.
private struct AccentPicker: View {
    private static let presets = Core.read(Palette.self, Core.call("palette", [""]))?.presets ?? []

    /// Nil until the user opens or closes it: then open when the colour is none of the presets.
    @State private var opened: Bool?
    /// While a code is typed the field keeps what was typed (#38f), not what it became (#3388FF).
    @State private var code = Prefs.shared.accent.color
    @State private var wrong = false
    @FocusState private var typing: Bool

    private var prefs: Prefs { .shared }
    private var custom: Bool { !Self.presets.contains { $0.color == prefs.accent.color } }
    private var open: Bool { opened ?? custom }

    private func pick(_ color: String) {
        typing = false
        prefs.pick(color)
        settle()
        fold(true)
    }

    private func fold(_ away: Bool) {
        withAnimation(Theme.motion(0.24)) { opened = !away }
    }

    /// The field shows the colour in use again.
    private func settle() {
        code = prefs.accent.color
        wrong = false
    }

    private func typed(_ text: String) {
        if text == code { return }
        code = text
        opened = true // also when it becomes one of the presets
        let none = text.trimmingCharacters(in: .whitespaces).isEmpty
        wrong = !none && !prefs.pick(text)
    }

    private var field: some View {
        TextField("#3B82F6", text: Binding { code } set: { typed($0) })
            .font(.subheadline.monospaced())
            .foregroundStyle(Theme.text)
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .keyboardType(.asciiCapable)
            .submitLabel(.done)
            .focused($typing)
            .padding(.horizontal, 12)
            .frame(width: 116)
            .frame(minHeight: 44)
            .panel(border: wrong ? Theme.warning : typing ? Theme.accent : Theme.border, radius: Theme.radius)
            .accessibilityLabel("颜色代码")
    }

    var body: some View {
        Flow(spacing: 4, lines: 4) {
            ForEach(Self.presets, id: \.color) { p in
                Swatch(name: p.name, color: Theme.rgb(p.color), on: prefs.accent.color == p.color) { pick(p.color) }
            }
            OtherSwatch(on: custom) { fold(open) }
        }
        .padding(.horizontal, -7) // the colours, not their touch areas, begin where the text does
        if open {
            VStack(alignment: .leading, spacing: 8) {
                HStack(spacing: 12) {
                    Rainbow { degrees in
                        typing = false
                        opened = true
                        prefs.pick("hue=\(degrees)", fading: false)
                        settle()
                    }
                    field
                }
                if wrong { Hint("颜色写成 #RRGGBB，例如 #3B82F6", Theme.warning) }
            }
            .transition(.opacity)
        }
    }
}

/// The ring around a chosen colour, in the 44 pt that a finger needs.
private struct Ring: View {
    let color: Color
    let on: Bool

    var body: some View {
        Circle().strokeBorder(color, lineWidth: 2)
            .frame(width: on ? 38 : 30, height: on ? 38 : 30)
            .opacity(on ? 1 : 0)
            .animation(Theme.motion(0.24, Theme.back), value: on)
            .frame(width: 44, height: 44)
    }
}

/// A round colour; the chosen one has a ring and a tick. No colour: 黑白, which shows both halves.
private struct Swatch: View {
    let name: String
    let color: UInt32?
    let on: Bool
    let press: () -> Void

    private var tick: some View {
        Image(systemName: "checkmark").font(.system(size: 13, weight: .bold)).foregroundStyle(Color.white)
            .opacity(on ? 1 : 0)
            .animation(Theme.motion(0.24), value: on)
    }

    @ViewBuilder private var face: some View {
        if let color {
            ZStack {
                Theme.solid(color)
                tick
            }
        } else {
            ZStack {
                HStack(spacing: 0) {
                    Theme.solid(Accent.plain.light.accent)
                    Theme.solid(Accent.plain.dark.accent)
                }
                tick.blendMode(.difference) // light on the dark half, dark on the light one
            }
            .compositingGroup()
        }
    }

    var body: some View {
        Button(action: press) {
            ZStack {
                Ring(color: color.map { Theme.solid($0) } ?? Theme.text, on: on)
                face.frame(width: 28, height: 28).clipShape(Circle())
                    .overlay(Circle().strokeBorder(Theme.text.opacity(0.15), lineWidth: 1))
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(name)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// 自定义: “+”, or the colour of one's own.
private struct OtherSwatch: View {
    let on: Bool
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            ZStack {
                Ring(color: Theme.accent, on: on)
                Circle().fill(on ? Theme.accent : Theme.fill).frame(width: 28, height: 28)
                Image(systemName: on ? "checkmark" : "plus").font(.system(size: 13, weight: .bold))
                    .foregroundStyle(on ? Theme.accentText : Theme.text)
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel("自定义")
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// Every hue in a row, and a knob to slide over them.
private struct Rainbow: View {
    /// 0 to 359 degrees: 360 is the red of the other end again.
    let slide: (Int) -> Void
    private static let knob: CGFloat = 24
    /// As strong as the core makes them (`from_hue`).
    private static let colors: [Color] = (0...6).map { Color(hue: Double($0) / 6, saturation: 0.72, brightness: 0.94) }
    private var picked: Accent { Prefs.shared.accent }

    private var bow: some View {
        Capsule()
            .fill(LinearGradient(colors: Self.colors, startPoint: .leading, endPoint: .trailing))
            .frame(height: 18)
    }

    private var handle: some View {
        Circle().fill(picked.color.isEmpty ? Color.clear : Theme.accent)
            .overlay(Circle().strokeBorder(Color.white, lineWidth: 3))
            .frame(width: Self.knob, height: Self.knob)
            .shadow(color: Color.black.opacity(0.4), radius: 2)
    }

    private func moved(_ x: CGFloat, in width: CGFloat) {
        let part = (x - Self.knob / 2) / max(1, width - Self.knob)
        slide(Int((min(1, max(0, part)) * 359).rounded()))
    }

    var body: some View {
        // read here: the closure runs later
        let at = CGFloat(min(1, max(0, picked.hue / 359)))
        let line = bow
        let knob = handle
        GeometryReader { g in
            ZStack(alignment: .leading) {
                line
                knob.offset(x: (g.size.width - Self.knob) * at)
            }
            .frame(maxHeight: .infinity)
            .contentShape(.rect)
            .gesture(DragGesture(minimumDistance: 0).onChanged { moved($0.location.x, in: g.size.width) })
        }
        .frame(height: 44)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("色相")
        .accessibilityValue("\(Int(picked.hue))")
        .accessibilityAdjustableAction { direction in
            let step = direction == .increment ? 10 : -10
            slide(min(359, max(0, Int(picked.hue) + step)))
        }
    }
}
