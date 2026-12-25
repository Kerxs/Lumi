import SwiftUI

extension View {
    /// The rounded surface that cards and tiles share. A thin border only around what is typed in,
    /// and around dialogs.
    @MainActor
    func panel(_ color: Color? = nil, border: Color = .clear, radius: CGFloat = Theme.radiusLarge) -> some View {
        background(color ?? Theme.surface, in: .rect(cornerRadius: radius))
            .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(border, lineWidth: 1))
    }

    func leading() -> some View { frame(maxWidth: .infinity, alignment: .leading) }

    /// What comes into view fades in and lifts 14 pt, `after` seconds later than the first.
    func appearing(after: Double = 0) -> some View { modifier(Appear(after: after)) }

    /// A page switch: the page with a new `index` slides in 36 pt from the side it is on and fades in.
    /// `entering`: also when it is made (a tab opened for the first time).
    func paging(_ index: Int, entering: Bool = false) -> some View { modifier(Paging(index: index, entering: entering)) }
}

private struct Appear: ViewModifier {
    let after: Double
    @State private var shown = false

    func body(content: Content) -> some View {
        content.opacity(shown ? 1 : 0).offset(y: shown ? 0 : 14)
            .onAppear { withAnimation(Theme.motion(0.38)?.delay(after)) { shown = true } }
    }
}

private struct Paging: ViewModifier {
    struct Pose {
        var x = 0.0
        var opacity = 1.0
    }

    let index: Int
    let entering: Bool
    @State private var side = 1.0
    @State private var turns = 0

    func body(content: Content) -> some View {
        let from = side
        content
            .keyframeAnimator(initialValue: Pose(), trigger: turns) { page, pose in
                page.offset(x: pose.x * from).opacity(pose.opacity)
            } keyframes: { _ in
                KeyframeTrack(\.x) {
                    MoveKeyframe(36)
                    LinearKeyframe(0, duration: 0.38, timingCurve: Theme.ease)
                }
                KeyframeTrack(\.opacity) {
                    MoveKeyframe(0)
                    LinearKeyframe(1, duration: 0.24, timingCurve: Theme.ease)
                }
            }
            .onAppear { if entering && turns == 0 && Prefs.shared.motion { turns = 1 } }
            .onChange(of: index) { old, new in
                if !Prefs.shared.motion { return }
                side = new >= old ? 1 : -1
                turns += 1
            }
    }
}

/// The heading of a card: above it, not in it.
struct GroupTitle: View {
    let title: String
    var subtitle = ""
    /// An SF Symbol.
    var icon = ""
    @ScaledMetric(relativeTo: .subheadline) private var size: CGFloat = 14

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            if !icon.isEmpty {
                Image(systemName: icon).font(.system(size: size + 1)).foregroundStyle(Theme.muted)
                    .accessibilityHidden(true)
            }
            VStack(alignment: .leading, spacing: 2) {
                if !title.isEmpty {
                    Text(title).font(.system(size: size, weight: .semibold)).foregroundStyle(Theme.muted)
                        .accessibilityAddTraits(.isHeader)
                }
                Hint(subtitle, Theme.faint)
            }
        }
        .leading()
        .padding(.horizontal, 8)
    }
}

/// A group of rows: its title (if any) above a rounded card. Rows reach the card's edges; what is no
/// row stands in a Cell.
struct Card<Content: View>: View {
    var title = ""
    var subtitle = ""
    var icon = ""
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            if !title.isEmpty || !subtitle.isEmpty {
                GroupTitle(title: title, subtitle: subtitle, icon: icon)
            }
            VStack(alignment: .leading, spacing: 0) { content }
                .leading()
                .panel()
        }
        .appearing()
    }
}

/// Text, fields and buttons in a card.
struct Cell<Content: View>: View {
    var top: CGFloat = Theme.pad
    var bottom: CGFloat = Theme.pad
    var spacing: CGFloat = Theme.gap
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: spacing) { content }
            .leading()
            .padding(.horizontal, Theme.pad)
            .padding(.top, top)
            .padding(.bottom, bottom)
    }
}

/// The line between two rows: it does not touch the card's edges.
struct Rule: View {
    var body: some View {
        Theme.border.frame(height: 1).padding(.horizontal, Theme.pad).accessibilityHidden(true)
    }
}

/// The rows of a card that light up when they are pressed: they keep off its edges.
struct Options<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 2) { content }.padding(6)
    }
}

/// A row lights up while it is pressed. `filled`: it stands by itself on a card, as a control does.
struct RowPress: ButtonStyle {
    var filled = false

    func makeBody(configuration: Configuration) -> some View {
        Face(filled: filled, pressed: configuration.isPressed) { configuration.label }
    }

    private struct Face<Words: View>: View {
        let filled: Bool
        let pressed: Bool
        @ViewBuilder var words: Words

        private var back: Color {
            if filled { return pressed ? Theme.borderStrong : Theme.fill }
            return pressed ? Theme.surfaceAlt : Color.clear
        }

        var body: some View {
            words
                .background(back, in: .rect(cornerRadius: Theme.radius))
                .animation(Theme.motion(0.14), value: pressed)
        }
    }
}

/// One of several things to choose, in a row of its own: a picture, the name, a tick on the chosen one.
struct OptionRow: View {
    let title: String
    var hint = ""
    var tag = ""
    var picture: LookPicture?
    var on = false
    /// More than one can be chosen: a circle, with a tick or with its number where the order counts.
    var several = false
    var order = 0
    /// The hint is an address: it stays on one line.
    var short = false
    let press: () -> Void

    /// The number, for VoiceOver.
    private var place: String { order > 0 ? "第 \(order) 个查询" : "" }

    private var words: some View {
        VStack(alignment: .leading, spacing: 2) {
            HStack(spacing: 8) {
                Text(title).font(.subheadline.weight(on ? .semibold : .regular)).foregroundStyle(Theme.text)
                if !tag.isEmpty { Tag(text: tag, front: Theme.accent, back: Theme.accentSoft) }
            }
            if !hint.isEmpty {
                Text(hint).font(.caption).foregroundStyle(Theme.muted).lineLimit(short ? 1 : nil)
            }
        }
        .multilineTextAlignment(.leading)
    }

    private var circle: some View {
        ZStack {
            Circle().fill(on ? Theme.accent : Color.clear)
            Circle().strokeBorder(on ? Theme.accent : Theme.borderStrong, lineWidth: 1.5)
            if order > 0 {
                Text("\(order)").font(.system(size: 12, weight: .semibold)).foregroundStyle(Theme.accentText)
            } else {
                Image(systemName: "checkmark").font(.system(size: 11, weight: .bold)).foregroundStyle(Theme.accentText)
                    .opacity(on ? 1 : 0)
            }
        }
    }

    private var tick: some View {
        Image(systemName: "checkmark").font(.system(size: 15, weight: .semibold)).foregroundStyle(Theme.accent)
            .opacity(on ? 1 : 0)
    }

    var body: some View {
        Button(action: press) {
            HStack(spacing: 14) {
                if let picture { picture }
                words.leading()
                Group {
                    if several { circle } else { tick }
                }
                .frame(width: 22, height: 22)
                .animation(Theme.motion(0.24), value: on)
                .accessibilityHidden(true)
            }
            .padding(.horizontal, 10).padding(.vertical, 8)
            .frame(minHeight: hint.isEmpty ? 48 : 56)
            .contentShape(.rect)
        }
        .buttonStyle(RowPress())
        .accessibilityValue(place)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

struct Btn: ButtonStyle {
    enum Kind { case primary, secondary, danger, warning, ghost }

    var kind = Kind.secondary
    var full = false
    @Environment(\.isEnabled) private var on

    func makeBody(configuration: Configuration) -> some View {
        Face(kind: kind, full: full, pressed: configuration.isPressed, on: on) { configuration.label }
    }

    /// A view of its own, so that it is drawn again with other colours.
    private struct Face<Words: View>: View {
        let kind: Kind
        let full: Bool
        let pressed: Bool
        let on: Bool
        @ViewBuilder var words: Words

        private var front: Color {
            switch kind {
            case .primary: Theme.accentText
            case .danger: Theme.danger
            case .warning: Theme.warning
            case .secondary, .ghost: Theme.text
            }
        }

        /// Glass swells under the finger (the system's does so by itself), a solid button goes down.
        private var swell: CGFloat {
            if kind == .ghost || !GlassLook.shared.on { return 0.97 }
            return GlassLook.native ? 1 : 1.03
        }

        private var back: Color {
            switch kind {
            case .primary: pressed ? Theme.accentPressed : Theme.accent
            case .secondary:
                GlassLook.shared.on ? Theme.clear(pressed: pressed) : pressed ? Theme.borderStrong : Theme.fill
            case .danger: Theme.dangerSoft
            case .warning: Theme.warningSoft
            case .ghost: pressed ? Theme.fill : Color.clear
            }
        }

        var body: some View {
            words
                .font(.subheadline.weight(kind == .primary ? .semibold : .regular))
                .lineLimit(1)
                .minimumScaleFactor(0.8)
                .foregroundStyle(front)
                .padding(.horizontal, 16)
                .frame(maxWidth: full ? .infinity : nil, minHeight: 44)
                .pressable(back, plain: kind == .ghost || !on)
                .contentShape(.capsule)
                .opacity(on ? 1 : 0.45)
                .scaleEffect(pressed ? swell : 1)
                .animation(Theme.motion(0.14), value: pressed)
                .animation(Theme.motion(0.14), value: on)
        }
    }
}

struct Pill: View {
    enum Kind { case running, paused, error, idle }

    let kind: Kind
    let text: String
    /// The dot of a running task breathes.
    var breathes = false

    private var colors: (front: Color, back: Color) {
        switch kind {
        case .running: (Theme.success, Theme.successSoft)
        case .paused: (Theme.accent, Theme.accentSoft)
        case .error: (Theme.danger, Theme.dangerSoft)
        case .idle: (Theme.muted, Theme.surfaceAlt)
        }
    }

    var body: some View {
        let paint = colors // read here: the clock's closure runs later
        HStack(spacing: 7) {
            // 1 to 0.25 and back in 1.4 s, by a clock: no endless animation
            TimelineView(.animation(minimumInterval: 0.05, paused: !breathes || !Prefs.shared.motion)) { clock in
                let turn = clock.date.timeIntervalSinceReferenceDate / 1.4 * 2 * .pi
                Circle().fill(paint.front).opacity(breathes && Prefs.shared.motion ? 0.625 + 0.375 * cos(turn) : 1)
            }
            .frame(width: 8, height: 8)
            Text(text).font(.footnote.weight(.medium)).foregroundStyle(paint.front).contentTransition(.opacity)
        }
        .padding(.horizontal, 12)
        .frame(minHeight: 30)
        .background(paint.back, in: .capsule)
        .fixedSize()
        .animation(Theme.motion(0.24), value: text)
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("pill")
    }
}

struct Tag: View {
    let text: String
    let front: Color
    let back: Color

    var body: some View {
        Text(text).font(.caption2).foregroundStyle(front)
            .padding(.horizontal, 6).padding(.vertical, 2)
            .background(back, in: .capsule)
            .animation(Theme.motion(0.38), value: text)
    }
}

/// A number or a name with its label. It lights up for a moment when its value changes (not the
/// clock, which does so every second), and a `count` rolls to its new number.
struct Tile: View {
    let label: String
    let icon: String
    let value: String
    var count: Int?
    var flashes = true
    var after = 0.0
    @State private var rolled: Int?
    @State private var lit = false

    private var shown: String {
        if count == nil { return value }
        return (rolled ?? count).map(String.init) ?? ""
    }

    private func roll() async {
        guard let to = count, let from = rolled, from != to, Prefs.shared.motion else {
            rolled = count
            return
        }
        let began = Date.now
        while rolled != to {
            let t = min(1, Date.now.timeIntervalSince(began) / 0.6)
            rolled = from + Int((Double(to - from) * Theme.ease.value(at: t)).rounded())
            if t >= 1 { rolled = to }
            try? await Task.sleep(for: .milliseconds(16))
            if Task.isCancelled { return }
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                Image(systemName: icon).font(.caption2).foregroundStyle(Theme.accent).accessibilityHidden(true)
                Hint(label)
            }
            Text(shown.isEmpty ? "—" : shown).font(.callout.weight(.medium)).lineLimit(1)
                .foregroundStyle(shown.isEmpty ? Theme.faint : Theme.text)
        }
        .leading()
        .padding(14)
        .background { RoundedRectangle(cornerRadius: Theme.radius).fill(Theme.accentSoft).padding(6).opacity(lit ? 0.9 : 0) }
        .panel()
        .appearing(after: after)
        .accessibilityElement(children: .combine)
        .task(id: count) { await roll() }
        .onChange(of: count.map(String.init) ?? value) { _, now in
            if !flashes || now.isEmpty || !Prefs.shared.motion { return }
            withAnimation(Theme.motion(0.12)) { lit = true } completion: {
                withAnimation(Theme.motion(0.52)) { lit = false }
            }
        }
    }
}

/// A pill with one highlight, which slides to the picked segment.
struct Segmented: View {
    let options: [(value: String, label: String)]
    @Binding var value: String
    @Namespace private var places

    private func segment(_ text: String, _ mine: String) -> some View {
        let on = mine == value
        return Button { value = mine } label: {
            Text(text).font(.footnote.weight(on ? .semibold : .regular)).lineLimit(1).minimumScaleFactor(0.8)
                .foregroundStyle(on ? Theme.accentText : Theme.text)
                .padding(.horizontal, 6)
                .frame(maxWidth: .infinity, minHeight: 44)
                .contentShape(.rect)
                .matchedGeometryEffect(id: mine, in: places)
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    var body: some View {
        HStack(spacing: 0) {
            ForEach(options, id: \.value) { o in segment(o.label, o.value) }
        }
        .background {
            if options.contains(where: { $0.value == value }) {
                Capsule().fill(Theme.accent).padding(3)
                    .matchedGeometryEffect(id: value, in: places, isSource: false)
            }
        }
        .background(Theme.fill, in: .capsule)
        .animation(Theme.motion(0.24), value: value)
    }
}

struct Bar: View {
    let percent: Double
    var color: Color?

    var body: some View {
        // read here: the closure runs later
        let track = Theme.fill
        let front = color ?? Theme.accent
        GeometryReader { g in
            Capsule().fill(track)
            Capsule().fill(front).frame(width: g.size.width * min(100, max(0, percent)) / 100)
        }
        .frame(height: 6)
        .animation(Theme.motion(0.38), value: percent)
        .accessibilityHidden(true)
    }
}

/// A reminder to act on.
struct Banner: View {
    let text: String
    var warn = true
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            Text(text).font(.footnote).multilineTextAlignment(.leading)
                .foregroundStyle(warn ? Theme.warning : Theme.accent)
                .leading()
                .padding(.horizontal, Theme.pad).padding(.vertical, 11)
                .frame(minHeight: 44)
                .panel(warn ? Theme.warningSoft : Theme.accentSoft)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
    }
}

struct Hint: View {
    let text: String
    let color: Color?

    init(_ text: String, _ color: Color? = nil) {
        self.text = text
        self.color = color
    }

    var body: some View {
        if !text.isEmpty {
            Text(text).font(.caption).foregroundStyle(color ?? Theme.muted).fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// A setting to turn on or off: a tap anywhere in the row does it.
struct SwitchRow: View {
    let label: String
    var hint = ""
    @Binding var on: Bool

    private var words: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(label).font(.subheadline).foregroundStyle(Theme.text)
            Hint(hint)
        }
        .multilineTextAlignment(.leading)
    }

    private var knob: some View {
        Capsule().fill(on ? Theme.accent : Theme.borderStrong)
            .frame(width: 48, height: 28)
            .overlay {
                Circle().fill(on ? Theme.accentText : Color.white).frame(width: 22, height: 22).offset(x: on ? 10 : -10)
            }
            .animation(Theme.motion(0.24), value: on)
    }

    var body: some View {
        Button { on.toggle() } label: {
            HStack(spacing: Theme.pad) {
                words.leading()
                knob
            }
            .padding(.horizontal, Theme.pad).padding(.vertical, Theme.row)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityRepresentation {
            Toggle(isOn: $on) {
                Text(label)
                if !hint.isEmpty { Text(hint) }
            }
        }
    }
}

struct Empty: View {
    let text: String

    init(_ text: String) { self.text = text }

    var body: some View {
        Text(text).font(.footnote).foregroundStyle(Theme.faint).multilineTextAlignment(.center)
            .padding(16)
            .frame(maxWidth: .infinity, minHeight: 140)
            .panel()
    }
}

/// One line of text to type, with its label above and a hint below.
struct Input: View {
    let label: String
    @Binding var value: String
    var hint = ""
    var bad = false
    var secret = false
    var keyboard = UIKeyboardType.default
    var example = ""
    @FocusState private var typing: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(label).font(.subheadline).foregroundStyle(bad ? Theme.danger : Theme.text)
            Group {
                if secret {
                    SecureField(example, text: $value)
                } else {
                    TextField(example, text: $value)
                }
            }
            .font(.subheadline)
            .foregroundStyle(Theme.text)
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .keyboardType(keyboard)
            .focused($typing)
            .padding(.horizontal, 12)
            .frame(minHeight: 44)
            .panel(border: bad ? Theme.danger : typing ? Theme.accent : Theme.border, radius: Theme.radius)
            .accessibilityLabel(label)
            Hint(hint, bad ? Theme.danger : Theme.muted)
        }
    }
}

/// A line of a menu: a title, what is chosen, and an arrow.
struct MenuLine: View {
    let title: String
    var text = ""
    /// An SF Symbol.
    var icon = ""
    var mark = "chevron.right"
    var alert = false

    var body: some View {
        HStack(spacing: 12) {
            if !icon.isEmpty {
                Image(systemName: icon).font(.system(size: 18)).foregroundStyle(Theme.muted).frame(width: 26)
                    .accessibilityHidden(true)
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.subheadline.weight(.medium)).foregroundStyle(Theme.text)
                if !text.isEmpty {
                    Text(text).font(.caption).foregroundStyle(Theme.muted).lineLimit(1)
                }
            }
            .multilineTextAlignment(.leading)
            .leading()
            if alert {
                Circle().fill(Theme.danger).frame(width: 7, height: 7).accessibilityLabel("需要设置")
            }
            if !mark.isEmpty {
                Image(systemName: mark).font(.footnote).foregroundStyle(Theme.faint)
            }
        }
        .padding(.horizontal, 10).padding(.vertical, 12)
        .frame(minHeight: 44)
        .contentShape(.rect)
    }
}

/// Buttons side by side, going on in the next line when there is no room.
struct Flow: Layout {
    var spacing: CGFloat = 8
    /// Between two lines: chips bring their own room.
    var lines: CGFloat = 0

    private func place(_ width: CGFloat, _ views: Subviews) -> (size: CGSize, at: [CGPoint]) {
        var at: [CGPoint] = [], x: CGFloat = 0, y: CGFloat = 0, line: CGFloat = 0, widest: CGFloat = 0
        for v in views {
            let s = v.sizeThatFits(.init(width: width, height: nil))
            if x > 0 && x + s.width > width {
                x = 0
                y += line + lines
                line = 0
            }
            at.append(CGPoint(x: x, y: y))
            x += s.width + spacing
            line = max(line, s.height)
            widest = max(widest, x - spacing)
        }
        return (CGSize(width: widest, height: y + line), at)
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        place(proposal.width ?? .infinity, subviews).size
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        for (v, p) in zip(subviews, place(bounds.width, subviews).at) {
            v.place(at: CGPoint(x: bounds.minX + p.x, y: bounds.minY + p.y), proposal: .init(width: bounds.width, height: nil))
        }
    }
}

/// The pill of a chip, 36 pt high in the 44 pt that a finger needs.
struct ChipFace: View {
    let text: String
    var on = false

    var body: some View {
        Text(text).font(.footnote.weight(on ? .semibold : .regular)).lineLimit(1)
            .foregroundStyle(on ? Theme.accentText : Theme.text)
            .padding(.horizontal, 14)
            .frame(minHeight: 36)
            .background(on ? Theme.accent : Theme.fill, in: .capsule)
            .padding(.vertical, 4)
            .contentShape(.rect)
    }
}

struct Chip: View {
    let text: String
    var on = false
    let press: () -> Void

    var body: some View {
        Button(action: press) { ChipFace(text: text, on: on) }
            .buttonStyle(.plain)
            .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// A page of cards: scrolls, and stays readable on a wide screen.
struct PageBody<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.between) { content }
                .leading()
                .frame(maxWidth: 720)
                .padding(Theme.pad)
                .frame(maxWidth: .infinity)
                .underGlass()
        }
        .scrollDismissesKeyboard(.interactively)
        .background(Theme.bg)
        .bars()
    }
}

extension View {
    /// The system's bars in the colour of the look. From iOS 26 on they are glass over the page. Where the
    /// app draws the glass, its own bar stands in for the system's.
    @MainActor @ViewBuilder
    func bars() -> some View {
        let bar: Visibility = GlassLook.shared.drawn ? .hidden : .automatic
        if #available(iOS 26.0, *) {
            toolbar(bar, for: .tabBar)
        } else {
            toolbarBackground(Theme.pane, for: .tabBar, .navigationBar).toolbar(bar, for: .tabBar)
        }
    }
}

/// The system's share sheet.
struct ShareSheet: UIViewControllerRepresentable {
    let file: URL
    func makeUIViewController(context: Context) -> UIActivityViewController {
        UIActivityViewController(activityItems: [file], applicationActivities: nil)
    }
    func updateUIViewController(_ controller: UIActivityViewController, context: Context) {}
}
