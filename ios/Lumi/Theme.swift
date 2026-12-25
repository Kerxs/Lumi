import SwiftUI

/// The accent in one look (palette.rs): itself, pressed, what stands on it, and its quiet background.
/// 0xRRGGBB.
struct Shades {
    let accent: UInt32
    let pressed: UInt32
    let text: UInt32
    let soft: UInt32
}

extension Shades {
    /// Nil when one of them is no "#RRGGBB".
    init?(_ s: Palette.Side) {
        guard let accent = Theme.rgb(s.accent), let pressed = Theme.rgb(s.pressed),
              let text = Theme.rgb(s.text), let soft = Theme.rgb(s.soft) else { return nil }
        self.init(accent: accent, pressed: pressed, text: text, soft: soft)
    }
}

/// 主题颜色: the picked colour, with the shades the core worked out for it.
struct Accent {
    /// "#RRGGBB"; "" is 黑白.
    let color: String
    let name: String
    /// Its place on the rainbow, 0 to 360.
    let hue: Double
    let light: Shades
    let dark: Shades

    /// 黑白, for the time before the core is asked: the same in every app (palette.rs has a test).
    static let plain = Accent(
        color: "", name: "黑白", hue: 0,
        light: Shades(accent: 0x111111, pressed: 0x000000, text: 0xFFFFFF, soft: 0xEBEBEB),
        dark: Shades(accent: 0xF5F5F5, pressed: 0xD9D9D9, text: 0x111111, soft: 0x2C2C2C)
    )
}

extension Accent {
    /// The core's answer to `palette`; nil when it is missing, damaged or about no colour.
    init?(json: String) {
        guard let p = try? JSONDecoder().decode(Palette.self, from: Data(json.utf8)), p.valid,
              p.color.isEmpty || Theme.rgb(p.color) != nil,
              let light = Shades(p.light), let dark = Shades(p.dark) else { return nil }
        self.init(color: p.color, name: p.name, hue: p.hue, light: light, dark: dark)
    }
}

/// The colours that 纯黑 and the accent change. Each is a pair for light and dark, which the system
/// switches; for another accent there is a new Look (Prefs.look), and what shows it is drawn again.
struct Look {
    let bg: Color
    let pane: Color
    let surface: Color
    let surfaceAlt: Color
    let fill: Color
    let sunken: Color
    let border: Color
    let accent: Color
    let accentPressed: Color
    let accentText: Color
    let accentSoft: Color

    init(black: Bool, accent a: Accent) {
        bg = Theme.pair(Look.page(dark: false, black: black), Look.page(dark: true, black: black))
        pane = Theme.pair(0xEFEFEF, black ? 0x060606 : 0x161616)
        surface = Theme.pair(Look.card(dark: false, black: black), Look.card(dark: true, black: black))
        surfaceAlt = Theme.pair(0xF7F7F7, black ? 0x191919 : 0x242424)
        fill = Theme.pair(0xF0F0F0, black ? 0x1F1F1F : 0x2A2A2A)
        sunken = Theme.pair(0xF0F0F0, black ? 0x000000 : 0x0C0C0C)
        border = Theme.pair(0xE5E5E5, black ? 0x242424 : 0x2A2A2A)
        accent = Theme.pair(a.light.accent, a.dark.accent)
        accentPressed = Theme.pair(a.light.pressed, a.dark.pressed)
        accentText = Theme.pair(a.light.text, a.dark.text)
        accentSoft = Theme.pair(a.light.soft, a.dark.soft)
    }

    /// The background of a page in this look, and of a card on it.
    static func page(dark: Bool, black: Bool) -> UInt32 { dark ? (black ? 0x000000 : 0x111111) : 0xF5F5F5 }
    static func card(dark: Bool, black: Bool) -> UInt32 { dark ? (black ? 0x101010 : 0x1C1C1C) : 0xFFFFFF }
}

/// The colours of theme.slint / Theme.kt, light and dark; radii, curves and durations.
enum Theme {
    static let text = pair(0x111111, 0xF5F5F5)
    static let muted = pair(0x5F5F63, 0xA1A1A6)
    static let faint = pair(0x8E8E93, 0x6E6E73)
    static let borderStrong = pair(0xD4D4D4, 0x3A3A3A)
    static let success = pair(0x13865A, 0x5FD39B)
    static let successSoft = pair(0xE2F5EB, 0x1E3A2D)
    static let warning = pair(0xA86200, 0xF2C45F)
    static let warningSoft = pair(0xFFF2DB, 0x3D331B)
    static let danger = pair(0xC8323F, 0xFF8A8A)
    static let dangerSoft = pair(0xFDE8EA, 0x45242A)

    // From the observed preferences: a view that reads one of these in its body follows them. So
    // not in a default argument or a `static let`, and not in a closure that runs after the body.
    @MainActor static var bg: Color { Prefs.shared.look.bg }
    /// Bars.
    @MainActor static var pane: Color { Prefs.shared.look.pane }
    @MainActor static var surface: Color { Prefs.shared.look.surface }
    @MainActor static var surfaceAlt: Color { Prefs.shared.look.surfaceAlt }
    /// Controls on a card.
    @MainActor static var fill: Color { Prefs.shared.look.fill }
    @MainActor static var sunken: Color { Prefs.shared.look.sunken }
    @MainActor static var border: Color { Prefs.shared.look.border }
    @MainActor static var accent: Color { Prefs.shared.look.accent }
    @MainActor static var accentPressed: Color { Prefs.shared.look.accentPressed }
    @MainActor static var accentText: Color { Prefs.shared.look.accentText }
    @MainActor static var accentSoft: Color { Prefs.shared.look.accentSoft }

    static let radius: CGFloat = 12
    static let radiusLarge: CGFloat = 18
    static let radiusDialog: CGFloat = 22
    static let gap: CGFloat = 12
    static let pad: CGFloat = 16
    /// Between two cards of a page.
    static let between: CGFloat = 18
    /// Above and below what stands in a row of a card.
    static let row: CGFloat = 12

    static func level(_ level: String) -> Color {
        switch level {
        case "ERROR", "CRITICAL": danger
        case "WARNING": warning
        case "SUCCESS": success
        default: text
        }
    }

    /// The curves every platform uses (theme.slint, Theme.kt): the usual one, a slight overshoot for
    /// what pops up, and the long run-out of what flies across.
    static let ease = UnitCurve.bezier(startControlPoint: UnitPoint(x: 0.33, y: 1), endControlPoint: UnitPoint(x: 0.68, y: 1))
    static let back = UnitCurve.bezier(startControlPoint: UnitPoint(x: 0.34, y: 1.56), endControlPoint: UnitPoint(x: 0.64, y: 1))
    static let glide = UnitCurve.bezier(startControlPoint: UnitPoint(x: 0.22, y: 1), endControlPoint: UnitPoint(x: 0.36, y: 1))

    /// The shared durations (0.14 / 0.24 / 0.38 s); none when 界面动画 is off.
    @MainActor
    static func motion(_ seconds: Double, _ curve: UnitCurve = ease) -> Animation? {
        Prefs.shared.motion ? .timingCurve(curve, duration: seconds) : nil
    }

    /// Before another look or colour is set: what is on the screen lies over the new colours and fades.
    @MainActor
    static func fade() {
        if !Prefs.shared.motion { return }
        for window in windows {
            guard let old = window.snapshotView(afterScreenUpdates: false) else { continue }
            old.isUserInteractionEnabled = false
            window.addSubview(old)
            UIView.animate(withDuration: 0.38, delay: 0, options: .curveEaseOut) {
                old.alpha = 0
            } completion: { _ in old.removeFromSuperview() }
        }
    }

    /// Light, dark or the system's, for everything in the windows. `preferredColorScheme` does this
    /// too, but does not always let go of the look before when it gets nil (跟随系统).
    @MainActor
    static func follow() {
        let style: UIUserInterfaceStyle
        switch Prefs.shared.theme {
        case "light": style = .light
        case "system": style = .unspecified
        default: style = .dark
        }
        for window in windows {
            window.overrideUserInterfaceStyle = style
            window.rootViewController?.overrideUserInterfaceStyle = style
        }
    }

    @MainActor
    private static var windows: [UIWindow] {
        UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.flatMap { $0.windows }
    }

    /// "#3B82F6" as a number; nil for anything else.
    static func rgb(_ text: String) -> UInt32? {
        text.count == 7 && text.hasPrefix("#") ? UInt32(text.dropFirst(), radix: 16) : nil
    }

    /// The same colour in the light and the dark look.
    static func solid(_ v: UInt32) -> Color { Color(color(v)) }

    /// The ground of a plain button of glass: the pane or the card under it is seen.
    static func clear(pressed: Bool) -> Color {
        let more: CGFloat = pressed ? 1.6 : 1
        return Color(UIColor {
            $0.userInterfaceStyle == .dark ? color(0xF5F5F5).withAlphaComponent(0.085 * more)
                : color(0x111111).withAlphaComponent(0.06 * more)
        })
    }

    static func pair(_ light: UInt32, _ dark: UInt32) -> Color {
        let day = color(light), night = color(dark)
        return Color(UIColor { $0.userInterfaceStyle == .dark ? night : day })
    }

    private static func color(_ v: UInt32) -> UIColor {
        UIColor(red: CGFloat(v >> 16 & 255) / 255, green: CGFloat(v >> 8 & 255) / 255, blue: CGFloat(v & 255) / 255, alpha: 1)
    }
}
