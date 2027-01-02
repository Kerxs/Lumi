import SwiftUI

/// 液态玻璃: only the bar with the tabs that floats over the pages; buttons, dialogs and cards are flat. From iOS 26 on
/// it is the system's own bar, and how it bends and colours what is under it is the system's matter. Before that the app draws it: SwiftUI
/// can blur what is under a view but not bend it, so a picture of it goes to the core, which draws the pane
/// as the other apps do (glasspane.rs).
@MainActor @Observable
final class GlassLook {
    static let shared = GlassLook()

    /// The system has glass of its own.
    static let native: Bool = {
#if DEBUG
        if ProcessInfo.processInfo.environment["LUMI_OWN_GLASS"] == "1" { return false }
#endif
        if #available(iOS 26.0, *) { return true }
        return false
    }()

    /// The room the app's own bar takes from the end of a page, with the gap above it.
    static let room: CGFloat = 84

    /// Goes up whenever the page may look different.
    private(set) var turn = 0
    @ObservationIgnored private var rest: Task<Void, Never>?
    @ObservationIgnored private var going: Task<Void, Never>?

    var on: Bool { Prefs.shared.glass != "none" }
    /// The app draws the glass itself; its own bar then floats over the page in place of the system's.
    var drawn: Bool { on && !Self.native }

    func moved() {
        guard drawn else { return }
        turn += 1
        // once more when it has come to rest: the last picture may be of the frame before
        rest?.cancel()
        rest = Task {
            try? await Task.sleep(for: .milliseconds(120))
            if !Task.isCancelled { turn += 1 }
        }
    }

    /// The page moves by itself for a while: another tab, another look.
    func moving() {
        guard drawn else { return }
        going?.cancel()
        going = Task {
            for _ in 0..<24 {
                turn += 1
                try? await Task.sleep(for: .milliseconds(20))
                if Task.isCancelled { return }
            }
        }
    }
}

/// The app's own glass, for systems without any.
@MainActor
private enum Drawing {
    /// Pixels per point: what the glass shows is soft anyway.
    static let fine: CGFloat = 1.75

    struct Pane: Encodable {
        var x = 0.0
        var y = 0.0
        let width: Double
        let height: Double
        let radius: Double
        let unit: Double
        let level: Int
        let kind: String
        let tint: String
    }

    /// The view that the pages are in. What floats lies outside of it, so that glass never shows itself.
    static func page() -> UIView? {
        func tabs(_ controller: UIViewController?) -> UIView? {
            guard let controller else { return nil }
            if controller is UITabBarController { return controller.view }
            for child in controller.children {
                if let found = tabs(child) { return found }
            }
            return nil
        }
        for scene in UIApplication.shared.connectedScenes {
            guard let scene = scene as? UIWindowScene else { continue }
            for window in scene.windows {
                if let found = tabs(window.rootViewController) { return found }
            }
        }
        return nil
    }

    /// The pane at `place` in the window over the page as it is now; nil when there is no page.
    static func pane(_ kind: String, at place: CGRect, radius: CGFloat, dark: Bool) -> CGImage? {
        guard let page = Drawing.page(), page.window != nil, let space = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
        let at = page.convert(place, from: nil)
        let width = Int((at.width * fine).rounded(.up))
        let height = Int((at.height * fine).rounded(.up))
        guard width >= 8, height >= 8, width <= 4000, height <= 4000 else { return nil }
        let ground = UIColor(Theme.bg).resolvedColor(with: page.traitCollection).cgColor
        let whole = CGRect(x: -at.minX, y: -at.minY, width: page.bounds.width, height: page.bounds.height)

        var under = [UInt8](repeating: 0, count: width * height * 4)
        let seen = under.withUnsafeMutableBytes { memory -> Bool in
            guard let context = CGContext(
                data: memory.baseAddress, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
                space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
            ) else { return false }
            context.setFillColor(ground)
            context.fill(CGRect(x: 0, y: 0, width: width, height: height))
            // UIKit's rows go down, Core Graphics' go up
            context.translateBy(x: 0, y: CGFloat(height))
            context.scaleBy(x: fine, y: -fine)
            UIGraphicsPushContext(context)
            defer { UIGraphicsPopContext() }
            return page.drawHierarchy(in: whole, afterScreenUpdates: false)
        }
        guard seen else { return nil }

        let ask = Pane(
            width: Double(width), height: Double(height), radius: Double(radius * fine), unit: Double(fine),
            level: Prefs.shared.glass == "ultra" ? 2 : 1, kind: kind,
            tint: dark ? (Prefs.shared.black ? "#252525" : "#303030") : "#FFFFFF"
        )
        guard let json = (try? JSONEncoder().encode(ask)).flatMap({ String(data: $0, encoding: .utf8) }) else { return nil }
        var w: Int32 = 0
        var h: Int32 = 0
        guard let pixels = lumi_glass(under, under.count, Int32(width), json, &w, &h) else { return nil }
        let data = Data(bytes: pixels, count: Int(w) * Int(h) * 4)
        lumi_free_glass(pixels, w, h)
        guard let from = CGDataProvider(data: data as CFData) else { return nil }
        return CGImage(
            width: Int(w), height: Int(h), bitsPerComponent: 8, bitsPerPixel: 32, bytesPerRow: Int(w) * 4, space: space,
            bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue), provider: from,
            decode: nil, shouldInterpolate: true, intent: .defaultIntent
        )
    }
}

/// A pane drawn by the app; solid as long as there is no page to picture (the first-run guide).
private struct DrawnPane: View {
    let kind: String
    let radius: CGFloat
    @Environment(\.colorScheme) private var scheme
    @State private var picture: CGImage?
    @State private var place = CGRect.zero

    private func draw() {
        picture = place.isEmpty ? nil : Drawing.pane(kind, at: place, radius: radius, dark: scheme == .dark)
    }

    var body: some View {
        ZStack {
            if let picture {
                Image(decorative: picture, scale: 1).resizable()
                    .shadow(color: .black.opacity(scheme == .dark ? 0.4 : 0.16), radius: 12, y: 6)
            } else {
                RoundedRectangle(cornerRadius: radius).fill(Theme.surface)
                RoundedRectangle(cornerRadius: radius).strokeBorder(Theme.border, lineWidth: 1)
            }
        }
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { now in
            place = now
            draw()
        }
        .onChange(of: GlassLook.shared.turn) { draw() }
        .accessibilityHidden(true)
    }
}

/// The drop of glass around the open tab: `color` with a little more light above than below. Held, it is a dome: darker
/// where it falls off toward its edge.
private struct Lit: View {
    let color: Color
    let dome: Bool
    @Environment(\.self) private var look

    /// A bright ground cannot get brighter, and shade makes it look dirty; on a dark one much light looks
    /// like dust.
    private var bright: Bool {
        let it = color.resolve(in: look)
        let own = 0.2126 * it.linearRed + 0.7152 * it.linearGreen + 0.0722 * it.linearBlue
        return own * it.opacity + (look.colorScheme == .dark ? 0 : 1 - it.opacity) > 0.5
    }

    var body: some View {
        ZStack {
            Capsule().fill(color)
            Capsule().fill(LinearGradient(
                stops: [
                    .init(color: .white.opacity(bright ? 0.3 : 0.1), location: 0), .init(color: .white.opacity(0), location: 0.5),
                    .init(color: .black.opacity(0), location: 0.5), .init(color: .black.opacity(bright ? 0.05 : 0.12), location: 1),
                ],
                startPoint: .top, endPoint: .bottom
            ))
            Capsule().strokeBorder(.black.opacity(look.colorScheme == .dark ? 0.45 : 0.16), lineWidth: 9).blur(radius: 5)
                .clipShape(.capsule).opacity(dome ? 1 : 0)
            // the fine light along its edge, strong above and below (measured on a phone's control centre)
            Capsule().strokeBorder(LinearGradient(
                stops: [
                    .init(color: .white.opacity(0.55), location: 0), .init(color: .white.opacity(0.4), location: 0.07),
                    .init(color: .white.opacity(0.15), location: 0.2), .init(color: .white.opacity(0.06), location: 0.36),
                    .init(color: .white.opacity(0.06), location: 0.64), .init(color: .white.opacity(0.15), location: 0.8),
                    .init(color: .white.opacity(0.4), location: 0.93), .init(color: .white.opacity(0.55), location: 1),
                ],
                startPoint: .top, endPoint: .bottom
            ), lineWidth: 0.8)
        }
    }
}

extension View {
    /// The content of a scrolling page: the glass over it follows, and its end stays above the app's own bar.
    @MainActor
    func underGlass() -> some View {
        onGeometryChange(for: CGFloat.self) { $0.frame(in: .global).minY } action: { _ in GlassLook.shared.moved() }
            .padding(.bottom, GlassLook.shared.drawn ? GlassLook.room : 0)
    }
}

/// The app's own bar with the tabs, over the page.
struct FloatingBar: View {
    @Binding var tab: Nav.Tab
    let alert: Bool
    @State private var across: CGFloat = 0
    @State private var held = false
    /// Where the mark is while a finger pulls it: 0 the first tab, 1 the second.
    @State private var pulled: CGFloat?
    /// On its way to the tab that was chosen.
    @State private var away = false
    /// How flat the drop is pressed by the speed of the finger, 0 to 1. It springs back like jelly.
    @State private var flat: CGFloat = 0

    @Environment(\.colorScheme) private var scheme

    /// Around the open tab at rest: calm and dark, or in a colour its soft shade.
    private var rest: Color {
        if !Prefs.shared.accent.color.isEmpty { return Theme.accentSoft }
        return scheme == .dark ? .black.opacity(0.55) : .black.opacity(0.1)
    }

    private var home: CGFloat { tab == .run ? 0 : 1 }

    private func open(_ mine: Nav.Tab) {
        guard tab != mine else { return }
        away = true
        withAnimation(Prefs.shared.motion ? .spring(response: 0.38, dampingFraction: 0.82) : nil) {
            tab = mine
        } completion: {
            away = false
        }
    }

    /// The mark around the picture and the name of the open tab, as high as the bar: flat at rest; a drop of glass
    /// that swells out of the bar under a finger and stays as large while it is pulled, the faster the longer and
    /// flatter; on its way to the tab that was chosen it stays in the bar.
    private var mark: some View {
        let glass = held || away || pulled != nil
        let swells = held && Prefs.shared.motion
        return ZStack {
            Capsule().fill(rest).opacity(glass ? 0 : 1)
            Lit(color: Theme.clear, dome: swells).opacity(glass ? 1 : 0)
        }
        .frame(width: max(across / 2, 0), height: 56)
        .scaleEffect(x: swells ? 1.08 : 1, y: swells ? 1.36 : 1)
        .animation(Theme.motion(0.24), value: glass)
        .animation(Theme.motion(0.24), value: swells)
        .scaleEffect(x: 1 + 0.16 * flat, y: 1 - 0.16 * flat)
        .offset(x: (pulled ?? home) * across / 2)
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    private func press(_ by: CGFloat) {
        guard Prefs.shared.motion else { return }
        withAnimation(.spring(response: 0.35, dampingFraction: 0.48)) { flat = min(by, 1) }
    }

    private var pull: some Gesture {
        DragGesture(minimumDistance: 0)
            .onChanged { it in
                guard across > 0 else { return }
                if !held {
                    guard Int(it.startLocation.x / (across / 2)) == Int(home) else { return }
                    held = true
                }
                if pulled != nil || abs(it.translation.width) > 8 {
                    let to = min(max(home + it.translation.width / (across / 2), 0), 1)
                    // at the end of the bar it stands, however fast the finger goes on
                    press(to == pulled ? 0 : abs(it.velocity.width) / 1100)
                    pulled = to
                }
            }
            .onEnded { _ in
                held = false
                press(0)
                guard let at = pulled else { return }
                let to: Nav.Tab = at >= 0.5 ? .settings : .run
                withAnimation(Prefs.shared.motion ? .spring(response: 0.38, dampingFraction: 0.82) : nil) {
                    pulled = nil
                    tab = to
                }
            }
    }

    private func item(_ name: String, _ icon: String, _ mine: Nav.Tab, dot: Bool = false) -> some View {
        let on = tab == mine
        return Button {
            // the tab that is open goes back to its first page, as in the system's bar
            if on { Nav.shared.pages = [] }
            open(mine)
        } label: {
            VStack(spacing: 3) {
                Image(systemName: icon).font(.system(size: 21))
                    .overlay(alignment: .topTrailing) {
                        if dot { Circle().fill(Theme.danger).frame(width: 7, height: 7).offset(x: 5, y: -1) }
                    }
                Text(name).font(.caption2.weight(on ? .semibold : .regular))
            }
            .foregroundStyle(on ? Theme.accent : Theme.muted)
            .scaleEffect(near(mine))
            .animation(Theme.motion(0.24), value: near(mine))
            .frame(maxWidth: .infinity, minHeight: 56)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityValue(dot ? "需要设置" : "")
        .accessibilityAddTraits(on ? .isSelected : [])
    }

    /// The open tab is seen through the dome that lies on it: closer.
    private func near(_ mine: Nav.Tab) -> CGFloat {
        held && abs((pulled ?? home) - (mine == .run ? 0 : 1)) < 0.5 && Prefs.shared.motion ? 1.13 : 1
    }

    var body: some View {
        HStack(spacing: 0) {
            item("课程任务", "play.circle", .run)
            item("设置", "gearshape", .settings, dot: alert)
        }
        .background(alignment: .leading) { mark }
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { across = $0 }
        .simultaneousGesture(pull)
        .padding(.horizontal, 6)
        .padding(.vertical, 6)
        .background { DrawnPane(kind: "bar", radius: 34) }
        .frame(maxWidth: 480)
        .padding(.horizontal, 20)
        .padding(.bottom, 8)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("bar")
        // a finger that stands still sends nothing
        .task(id: pulled) {
            guard flat != 0 else { return }
            try? await Task.sleep(for: .milliseconds(60))
            if !Task.isCancelled { press(0) }
        }
        // a running task changes the page under the glass without a finger
        .task(id: Run.shared.running) {
            while Run.shared.running {
                try? await Task.sleep(for: .seconds(1))
                if Task.isCancelled { return }
                GlassLook.shared.moved()
            }
        }
    }
}
