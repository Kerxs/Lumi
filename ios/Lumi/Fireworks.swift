import SwiftUI

/// 新年快乐: a few fireworks over the guide, once (desktop fireworks.slint, the same numbers).
/// Six rockets, each rises for 0.5 s and bursts into 24 sparks for 1.4 s; 4 s in all, once. It takes no touches.
struct Fireworks: View {
    private struct Rocket {
        let x: Double
        let y: Double
        let at: Double
        let tint: UInt32
        /// On the light look.
        let deep: UInt32
        let reach: Double
    }

    private static let seconds = 4.0
    private static let rockets = [
        Rocket(x: 0.24, y: 0.3, at: 0.0, tint: 0xFFC857, deep: 0xD98E00, reach: 0.22),
        Rocket(x: 0.74, y: 0.22, at: 0.35, tint: 0xFF5D73, deep: 0xE0304E, reach: 0.26),
        Rocket(x: 0.5, y: 0.36, at: 0.8, tint: 0x5AC8FA, deep: 0x0A84D6, reach: 0.24),
        Rocket(x: 0.16, y: 0.18, at: 1.3, tint: 0xB78CFF, deep: 0x7C4DFF, reach: 0.2),
        Rocket(x: 0.86, y: 0.4, at: 1.6, tint: 0x6EE7A0, deep: 0x12A150, reach: 0.22),
        Rocket(x: 0.52, y: 0.17, at: 2.1, tint: 0xFFC857, deep: 0xD98E00, reach: 0.3),
    ]

    @Environment(\.accessibilityReduceMotion) private var reduced
    @Environment(\.colorScheme) private var scheme
    @State private var start: Date?
    @State private var over = false

    nonisolated private static func draw(_ g: GraphicsContext, _ size: CGSize, _ r: Rocket, _ tint: Color, _ t: Double) {
        if t <= 0 || t >= 1.9 { return }
        let x = size.width * r.x
        let y = size.height * r.y
        if t < 0.5 {
            let up = y + (size.height - y) * pow(1 - t / 0.5, 2)
            let line = CGRect(x: x - 1.5, y: up, width: 3, height: 14)
            g.fill(Path(roundedRect: line, cornerRadius: 1.5), with: .color(tint.opacity(0.9 - t)))
            return
        }
        let p = (t - 0.5) / 1.4
        let reach = min(size.width, size.height) * r.reach
        for tail in 0..<4 {
            let q = max(0, p - Double(tail) * 0.045)
            let far = reach * (1 - pow(1 - q, 3))
            let radius = (6 - Double(tail) * 1.2) / 2 * (1 - 0.4 * p)
            var sparks = Path()
            for i in 0..<24 {
                let a = Double(i) * .pi / 12
                let d = far * (i % 2 == 0 ? 1 : 0.6)
                let dot = CGRect(x: x + d * cos(a) - radius, y: y + d * sin(a) + reach * 0.3 * q * q - radius,
                                 width: radius * 2, height: radius * 2)
                sparks.addEllipse(in: dot)
            }
            g.fill(sparks, with: .color(tint.opacity((1 - pow(p, 2.5)) * (1 - Double(tail) * 0.24))))
        }
    }

    var body: some View {
        let ready = Splash.shared.done && Prefs.shared.motion && !reduced
        let lit = Self.rockets.map { ($0, Theme.solid(scheme == .dark ? $0.tint : $0.deep)) }
        Group {
            if let start, ready, !over {
                TimelineView(.animation) { now in
                    let t = now.date.timeIntervalSince(start)
                    Canvas { g, size in
                        for (rocket, tint) in lit { Self.draw(g, size, rocket, tint, t - rocket.at) }
                    }
                }
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
        .task(id: ready) {
            if !ready || start != nil { return }
            start = Date()
            try? await Task.sleep(for: .seconds(Self.seconds))
            over = true
        }
    }
}
