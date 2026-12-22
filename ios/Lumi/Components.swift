import SwiftUI

extension View {
    /// The rounded surface that cards and tiles share.
    func panel(_ color: Color = Theme.surface, border: Color = Theme.border, radius: CGFloat = Theme.radiusLarge, width: CGFloat = 1) -> some View {
        background(color, in: .rect(cornerRadius: radius))
            .overlay(RoundedRectangle(cornerRadius: radius).strokeBorder(border, lineWidth: width))
    }

    func leading() -> some View { frame(maxWidth: .infinity, alignment: .leading) }
}

/// A white card with a title, as in the other apps.
struct Card<Content: View>: View {
    var title = ""
    var subtitle = ""
    var inner: CGFloat = 14
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            if !title.isEmpty {
                VStack(alignment: .leading, spacing: 1) {
                    Text(title).font(.headline).foregroundStyle(Theme.text)
                    Hint(subtitle)
                }
            }
            content
        }
        .leading()
        .padding(inner)
        .panel()
    }
}

struct Btn: ButtonStyle {
    enum Kind { case primary, secondary, danger, warning, ghost }

    var kind = Kind.secondary
    var full = false
    @Environment(\.isEnabled) private var on

    private var colors: (front: Color, back: Color) {
        switch kind {
        case .primary: (Theme.accentText, Theme.accent)
        case .secondary: (Theme.text, Theme.surface)
        case .danger: (Theme.danger, Theme.dangerSoft)
        case .warning: (Theme.warning, Theme.warningSoft)
        case .ghost: (Theme.text, .clear)
        }
    }

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.subheadline.weight(kind == .primary ? .medium : .regular))
            .lineLimit(1)
            .minimumScaleFactor(0.8)
            .foregroundStyle(colors.front)
            .padding(.horizontal, 14)
            .frame(maxWidth: full ? .infinity : nil, minHeight: 42)
            .panel(colors.back, border: kind == .secondary ? Theme.border : .clear, radius: Theme.radius)
            .contentShape(.rect)
            .opacity(on ? 1 : 0.45)
            .scaleEffect(configuration.isPressed ? 0.97 : 1)
            .animation(Theme.motion(0.14), value: configuration.isPressed)
    }
}

struct Pill: View {
    enum Kind { case running, paused, error, idle }

    let kind: Kind
    let text: String

    private var colors: (front: Color, back: Color) {
        switch kind {
        case .running: (Theme.success, Theme.successSoft)
        case .paused: (Theme.accent, Theme.accentSoft)
        case .error: (Theme.danger, Theme.dangerSoft)
        case .idle: (Theme.muted, Theme.surfaceAlt)
        }
    }

    var body: some View {
        HStack(spacing: 7) {
            Circle().fill(colors.front).frame(width: 8, height: 8)
            Text(text).font(.footnote.weight(.medium)).foregroundStyle(colors.front)
        }
        .padding(.horizontal, 12)
        .frame(minHeight: 30)
        .background(colors.back, in: .capsule)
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
            .background(back, in: .rect(cornerRadius: 4))
    }
}

struct Tile: View {
    let label: String
    let value: String

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Hint(label)
            Text(value.isEmpty ? "—" : value).font(.callout.weight(.medium)).lineLimit(1)
                .foregroundStyle(value.isEmpty ? Theme.faint : Theme.text)
        }
        .leading()
        .padding(12)
        .panel()
        .accessibilityElement(children: .combine)
    }
}

struct Segmented: View {
    let options: [(value: String, label: String)]
    @Binding var value: String

    var body: some View {
        HStack(spacing: 2) {
            ForEach(options, id: \.value) { o in
                let on = o.value == value
                Button { value = o.value } label: {
                    Text(o.label).font(.footnote.weight(on ? .medium : .regular)).lineLimit(1).minimumScaleFactor(0.8)
                        .foregroundStyle(on ? Theme.text : Theme.muted)
                        .frame(maxWidth: .infinity, minHeight: 34)
                        .panel(on ? Theme.surface : .clear, border: on ? Theme.border : .clear, radius: Theme.radius - 2)
                        .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(on ? .isSelected : [])
            }
        }
        .padding(3)
        .background(Theme.sunken, in: .rect(cornerRadius: Theme.radius))
        .animation(Theme.motion(0.24), value: value)
    }
}

struct Bar: View {
    let percent: Double
    var color = Theme.accent

    var body: some View {
        GeometryReader { g in
            Capsule().fill(Theme.sunken)
            Capsule().fill(color).frame(width: g.size.width * min(100, max(0, percent)) / 100)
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
                .padding(.horizontal, 14).padding(.vertical, 10)
                .panel(warn ? Theme.warningSoft : Theme.accentSoft, border: warn ? Theme.warning : Theme.accent)
        }
        .buttonStyle(.plain)
    }
}

struct Hint: View {
    let text: String
    var color = Theme.muted

    init(_ text: String, _ color: Color = Theme.muted) {
        self.text = text
        self.color = color
    }

    var body: some View {
        if !text.isEmpty {
            Text(text).font(.caption).foregroundStyle(color).fixedSize(horizontal: false, vertical: true)
        }
    }
}

struct SwitchRow: View {
    let label: String
    var hint = ""
    @Binding var on: Bool

    var body: some View {
        Toggle(isOn: $on) {
            VStack(alignment: .leading, spacing: 2) {
                Text(label).font(.subheadline).foregroundStyle(Theme.text)
                Hint(hint)
            }
        }
        .tint(Theme.success)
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

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Hint(label, bad ? Theme.danger : Theme.muted)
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
            .padding(.horizontal, 12)
            .frame(minHeight: 44)
            .panel(border: bad ? Theme.danger : Theme.border, radius: Theme.radius)
            .accessibilityLabel(label)
            Hint(hint, bad ? Theme.danger : Theme.muted)
        }
    }
}

/// A line of a menu: a title, what is chosen, and an arrow or a tick.
struct MenuLine: View {
    let title: String
    var text = ""
    var mark = "chevron.right"
    var alert = false

    var body: some View {
        HStack(spacing: 8) {
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.subheadline.weight(.medium)).foregroundStyle(Theme.text)
                if !text.isEmpty {
                    Text(text).font(.caption).foregroundStyle(Theme.muted).lineLimit(1)
                }
            }
            .leading()
            if alert {
                Circle().fill(Theme.danger).frame(width: 7, height: 7).accessibilityLabel("需要设置")
            }
            if !mark.isEmpty {
                Image(systemName: mark).font(.footnote).foregroundStyle(Theme.faint)
            }
        }
        .padding(.horizontal, 10).padding(.vertical, 12)
        .contentShape(.rect)
    }
}

/// Buttons side by side, going on in the next line when there is no room.
struct Flow: Layout {
    var spacing: CGFloat = 8

    private func place(_ width: CGFloat, _ views: Subviews) -> (size: CGSize, at: [CGPoint]) {
        var at: [CGPoint] = [], x: CGFloat = 0, y: CGFloat = 0, line: CGFloat = 0, widest: CGFloat = 0
        for v in views {
            let s = v.sizeThatFits(.init(width: width, height: nil))
            if x > 0 && x + s.width > width {
                x = 0
                y += line + spacing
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

struct Chip: View {
    let text: String
    var on = false
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            Text(text).font(.footnote).foregroundStyle(Theme.text)
                .padding(.horizontal, 12).padding(.vertical, 7)
                .panel(on ? Theme.accentSoft : Theme.surface, border: on ? Theme.accent : Theme.border, radius: 8)
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// A page of cards: scrolls, and stays readable on a wide screen.
struct PageBody<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.gap) { content }
                .leading()
                .frame(maxWidth: 720)
                .padding(Theme.pad)
                .frame(maxWidth: .infinity)
        }
        .scrollDismissesKeyboard(.interactively)
        .background(Theme.bg)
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
