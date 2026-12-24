import CoreText
import SwiftUI

/// Whether the splash is over, and where the brand row is that it flies to.
@MainActor @Observable
final class Splash {
    static let shared = Splash()
    static let title = "Lumi 课光"

    /// The brand row shows itself from here on; the splash is gone.
    var done = true
    @ObservationIgnored var icon = CGRect.zero
    @ObservationIgnored var name = CGRect.zero

    /// What may cover the page (an update, a hot fix) waits until the page is there.
    func wait() async {
        while !done && !Task.isCancelled { try? await Task.sleep(for: .milliseconds(100)) }
    }
}

/// The brand in the top left: the splash's icon and letters land exactly on it.
struct BrandRow: View {
    var body: some View {
        HStack(spacing: 10) {
            Image("Brand").resizable().interpolation(.high).frame(width: 36, height: 36)
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { Splash.shared.icon = $0 }
            Text(Splash.title).font(.system(size: 15, weight: .semibold)).foregroundStyle(Theme.text)
                .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { Splash.shared.name = $0 }
        }
        .leading()
        .opacity(Splash.shared.done ? 1 : 0)
        .accessibilityHidden(true)
    }
}

/// 光环合拢, the same timeline as the desktop's splash.slint and Splash.kt: the dark tile grows, the
/// ring of light is drawn once round, the star lights up where its ends met, the name slides out
/// from behind the icon, and icon and letters fly to the brand row. One clock gives every frame.
struct SplashView: View {
    @State private var began: Date?

    var body: some View {
        TimelineView(.animation) { clock in
            let t = began.map { clock.date.timeIntervalSince($0) * 1000 } ?? 0
            Canvas { g, size in Self.draw(g, size, t) }
                .onChange(of: t >= Self.end) { if $1 { Splash.shared.done = true } }
        }
        .ignoresSafeArea()
        .contentShape(.rect) // the page below is not to be touched before it is seen
        .accessibilityHidden(true)
        .task {
            // the page below is built with the first frame: the clock starts after it
            try? await Task.sleep(for: .milliseconds(60))
            began = .now
        }
    }

    // MARK: the timeline, in ms

    private static let nameAt = 1240.0
    private static let flightAt = 1940.0
    private static let flight = 560.0
    /// The letters leave 60 ms apart; the place of a space counts.
    private static let apart = 60.0
    private static let end = flightAt + flight + Double(Splash.title.count - 1) * apart

    private static let ringCurve = UnitCurve.bezier(startControlPoint: UnitPoint(x: 0.45, y: 0), endControlPoint: UnitPoint(x: 0.2, y: 1))

    private static func part(_ t: Double, _ from: Double, _ ms: Double, _ curve: UnitCurve) -> Double {
        curve.value(at: min(1, max(0, (t - from) / ms)))
    }

    private static func mix(_ a: CGFloat, _ b: CGFloat, _ p: Double) -> CGFloat { a + (b - a) * CGFloat(p) }

    // MARK: the picture

    /// The icon's star on the 128-unit grid (`python assets/render_icon.py outline`), bent with the ring.
    private static let star: Path = {
        let n = """
        101.5 26.5 100.4 27.6 98.1 30.8 96.1 35.9 95.6 42.2 96.4 49.4 97.5 56.6 98.0 62.2 98.0 64.3 97.9 62.2 96.9 56.7 \
        93.6 50.7 88.4 47.2 83.0 47.3 78.6 49.7 75.7 52.3 74.6 53.4 75.7 52.3 78.3 49.4 80.7 45.0 80.8 39.6 77.3 34.4 \
        71.3 31.1 65.8 30.1 63.7 30.0 65.8 30.0 71.4 30.5 78.6 31.6 85.8 32.4 92.1 31.9 97.2 29.9 100.4 27.6
        """.split(separator: " ").compactMap { Double($0) }
        var path = Path()
        path.addLines(stride(from: 0, to: n.count - 1, by: 2).map { CGPoint(x: n[$0], y: n[$0 + 1]) })
        path.closeSubpath()
        return path
    }()
    private static let starAt = CGPoint(x: 88.04, y: 39.96) // its middle, on the ring

    private static func font(_ size: CGFloat) -> Font { .system(size: size, weight: .semibold) }

    /// Where each character of the title starts, at this size.
    private static func stops(_ size: CGFloat) -> [CGFloat] {
        let font = UIFont.systemFont(ofSize: size, weight: .semibold)
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: Splash.title, attributes: [.font: font]))
        return Splash.title.indices.map { CTLineGetOffsetForStringIndex(line, $0.utf16Offset(in: Splash.title), nil) }
    }
    private static let bigStops = stops(40)
    private static let smallStops = stops(15)

    @MainActor
    private static func draw(_ g: GraphicsContext, _ size: CGSize, _ t: Double) {
        let icon = Splash.shared.icon, title = Splash.shared.name
        let flies = t > flightAt && !icon.isEmpty && !title.isEmpty

        var back = g
        back.opacity = 1 - part(t, flightAt, 420, Theme.ease)
        back.fill(Path(CGRect(origin: .zero, size: size)), with: .color(Theme.bg))

        // Icon, a gap of 27 and the name in 40 pt: shrunk with the icon (96 to 36) they are the brand
        // row's 10 and 15. Before the name is out, the icon stands in the middle.
        let anywhere = CGSize(width: 1000, height: 200)
        let name = g.resolve(Text(Splash.title).font(font(40)).foregroundStyle(Theme.text))
        let wide = name.measure(in: anywhere)
        let out = part(t, nameAt, 320, Theme.glide)
        let hidden = (27 + wide.width) * CGFloat(1 - out)
        let left: CGFloat = (size.width - 96 - 27 - wide.width + hidden) / 2
        let middle = size.height / 2 - 12
        let home = CGRect(x: left, y: middle - 48, width: 96, height: 96)

        // the name, cut off where the icon hides it
        let text = CGPoint(x: home.maxX + 27, y: middle - wide.height / 2)
        if !flies && out > 0 {
            var c = g
            c.clip(to: Path(CGRect(x: text.x, y: 0, width: wide.width + 20, height: size.height)))
            c.opacity = out
            c.draw(name, at: CGPoint(x: text.x - hidden, y: text.y), anchor: .topLeading)
        }

        let p = flies ? part(t, flightAt, flight, Theme.glide) : 0
        let box = CGRect(x: mix(home.minX, icon.minX, p), y: mix(home.minY, icon.minY, p),
                         width: mix(home.width, icon.width, p), height: mix(home.height, icon.height, p))
        drawIcon(g, box, t)

        if flies { drawLetters(g, from: text, wide, to: title, t) }
    }

    @MainActor
    private static func drawIcon(_ g: GraphicsContext, _ box: CGRect, _ t: Double) {
        let glow = part(t, 980, 260, Theme.ease)
        if glow < 1 {
            let grown = part(t, 0, 300, Theme.back)
            let inset = box.width * CGFloat(0.45 - 0.45 * grown) / 2
            var tile = g
            tile.opacity = min(1, grown)
            tile.draw(Image("BrandTile").interpolation(.high), in: box.insetBy(dx: inset, dy: inset))

            let k = box.width / 128
            let sweep = 360 * part(t, 200, 640, ringCurve)
            if sweep > 0.5 {
                var ring = Path()
                ring.addArc(center: CGPoint(x: box.midX, y: box.midY), radius: 34 * k,
                            startAngle: .degrees(-45), endAngle: .degrees(-45 + min(sweep, 359.99)), clockwise: false)
                g.stroke(ring, with: .color(Color(red: 0x8C / 255, green: 0x9C / 255, blue: 1, opacity: 0.25)), lineWidth: 9 * k)
                g.stroke(ring, with: .color(Color(red: 0xE2 / 255, green: 0xDC / 255, blue: 1)), lineWidth: 3.6 * k)
            }
            let open = CGFloat(part(t, 860, 300, Theme.back))
            if open > 0 {
                let place = CGAffineTransform(translationX: box.minX, y: box.minY).scaledBy(x: k, y: k)
                    .translatedBy(x: starAt.x, y: starAt.y).scaledBy(x: open, y: open).translatedBy(x: -starAt.x, y: -starAt.y)
                g.fill(star.applying(place), with: .color(.white))
            }
        }
        if glow > 0 {
            // the icon's own picture, with its soft light: the very one that waits in the brand row
            var c = g
            c.opacity = glow
            c.draw(Image("Brand").interpolation(.high), in: box)
        }
    }

    /// The name one character at a time, each a little later than the one before, in its real size
    /// (40 to 15 pt): it ends as the same text in the same place as the brand row's title.
    @MainActor
    private static func drawLetters(_ g: GraphicsContext, from: CGPoint, _ wide: CGSize, to: CGRect, _ t: Double) {
        let anywhere = CGSize(width: 1000, height: 200)
        func line(_ size: CGFloat) -> CGFloat {
            g.resolve(Text(Splash.title).font(font(size))).firstBaseline(in: anywhere)
        }
        let y0 = from.y + line(40), y1 = to.minY + line(15)
        for (i, letter) in Splash.title.enumerated() where !letter.isWhitespace {
            let q = part(t, flightAt + Double(i) * apart, flight, Theme.glide)
            let one = g.resolve(Text(String(letter)).font(font(mix(40, 15, q))).foregroundStyle(Theme.text))
            g.draw(one, at: CGPoint(x: mix(from.x + bigStops[i], to.minX + smallStops[i], q),
                                    y: mix(y0, y1, q) - one.firstBaseline(in: anywhere)), anchor: .topLeading)
        }
    }
}
