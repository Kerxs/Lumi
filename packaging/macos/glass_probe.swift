// CI (macOS 26): what the system's glass looks like on this machine, without the app: both styles over the
// same page, plain and tinted, in the light and in the dark look. The app's pictures are judged by it: a
// machine without a graphics card may draw glass in a simpler way.
//   swift packaging/macos/glass_probe.swift & sleep 40; screencapture -x probe.png
import AppKit

final class Page: NSView {
    let dark: Bool
    init(frame: NSRect, dark: Bool) {
        self.dark = dark
        super.init(frame: frame)
        appearance = NSAppearance(named: dark ? .darkAqua : .aqua)
    }
    required init?(coder: NSCoder) { nil }

    override func draw(_ dirty: NSRect) {
        NSColor(white: dark ? 0.067 : 0.96, alpha: 1).setFill()
        bounds.fill()
        let words: [NSAttributedString.Key: Any] = [
            .font: NSFont.systemFont(ofSize: 14), .foregroundColor: NSColor(white: dark ? 0.96 : 0.067, alpha: 1),
        ]
        let colours: [NSColor] = [.systemBlue, .systemPurple, .systemPink, .systemOrange, .systemGreen, .systemTeal]
        for row in 0..<4 {
            let y = CGFloat(row) * 70 + 12
            for column in 0..<17 {
                colours[(row + column) % 6].setFill()
                NSBezierPath(ovalIn: NSRect(x: CGFloat(column) * 58 + 10, y: y, width: 26, height: 26)).fill()
            }
            ("液态玻璃 Glass 下面的内容 0123456789 " + String(repeating: "弯折和彩边 bends ", count: 9))
                .draw(at: NSPoint(x: 10, y: y + 36), withAttributes: words)
        }
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let window = NSWindow(contentRect: NSRect(x: 12, y: 100, width: 1000, height: 600), styleMask: [.borderless], backing: .buffered, defer: false)
window.level = .floating
let all = NSView(frame: NSRect(x: 0, y: 0, width: 1000, height: 600))
for dark in [true, false] {
    let page = Page(frame: NSRect(x: 0, y: dark ? 0 : 300, width: 1000, height: 300), dark: dark)
    // style, how much of the app's own colour
    let kinds: [(NSGlassEffectView.Style, CGFloat)] = [(.regular, 0), (.regular, 0.5), (.clear, 0), (.clear, 0.4), (.clear, 0.7)]
    for (i, kind) in kinds.enumerated() {
        let pane = NSGlassEffectView(frame: NSRect(x: 16 + CGFloat(i) * 196, y: 50, width: 180, height: 200))
        pane.style = kind.0
        pane.cornerRadius = 22
        if kind.1 > 0 { pane.tintColor = NSColor(white: dark ? 0.19 : 1, alpha: kind.1) }
        let name = NSTextField(labelWithString: (kind.0 == .clear ? "clear " : "regular ") + "\(kind.1)")
        name.frame = NSRect(x: 0, y: 0, width: 180, height: 200)
        name.alignment = .center
        pane.contentView = name
        page.addSubview(pane)
    }
    all.addSubview(page)
}
window.contentView = all
window.makeKeyAndOrderFront(nil)
app.activate(ignoringOtherApps: true)
DispatchQueue.main.asyncAfter(deadline: .now() + 60) { exit(0) }
app.run()
