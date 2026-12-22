import SwiftUI

/// The colours of theme.slint / Theme.kt, light and dark.
enum Theme {
    static let bg = pair(0xF5F5F5, 0x111111)
    static let surface = pair(0xFFFFFF, 0x1C1C1C)
    static let surfaceAlt = pair(0xF7F7F7, 0x242424)
    static let sunken = pair(0xF0F0F0, 0x0C0C0C)
    static let border = pair(0xE5E5E5, 0x2A2A2A)
    static let text = pair(0x111111, 0xF5F5F5)
    static let muted = pair(0x5F5F63, 0xA1A1A6)
    static let faint = pair(0x8E8E93, 0x6E6E73)
    static let accent = pair(0x111111, 0xF5F5F5)
    static let accentText = pair(0xFFFFFF, 0x111111)
    static let accentSoft = pair(0xEBEBEB, 0x2C2C2C)
    static let success = pair(0x13865A, 0x5FD39B)
    static let successSoft = pair(0xE2F5EB, 0x1E3A2D)
    static let warning = pair(0xA86200, 0xF2C45F)
    static let warningSoft = pair(0xFFF2DB, 0x3D331B)
    static let danger = pair(0xC8323F, 0xFF8A8A)
    static let dangerSoft = pair(0xFDE8EA, 0x45242A)

    static let radius: CGFloat = 10
    static let radiusLarge: CGFloat = 14
    static let gap: CGFloat = 12
    static let pad: CGFloat = 16

    static func level(_ level: String) -> Color {
        switch level {
        case "ERROR", "CRITICAL": danger
        case "WARNING": warning
        case "SUCCESS": success
        default: text
        }
    }

    /// The shared durations (0.14 / 0.24 / 0.38 s); none when 界面动画 is off.
    @MainActor
    static func motion(_ seconds: Double) -> Animation? {
        Prefs.shared.motion ? .timingCurve(0.33, 1, 0.68, 1, duration: seconds) : nil
    }

    private static func pair(_ light: UInt32, _ dark: UInt32) -> Color {
        func color(_ v: UInt32) -> UIColor {
            UIColor(red: CGFloat(v >> 16 & 255) / 255, green: CGFloat(v >> 8 & 255) / 255, blue: CGFloat(v & 255) / 255, alpha: 1)
        }
        return Color(UIColor { color($0.userInterfaceStyle == .dark ? dark : light) })
    }
}
