import AVFoundation
import SwiftUI

/// A muted, read-only picture of the video that a task is watching, kept at the task's position.
@MainActor @Observable
final class PreviewPlayer {
    enum State { case loading, playing, retrying, failed }

    private static let headers = [
        "Referer": "https://mooc1.chaoxing.com/ananas/modules/video/index.html?v=2025-0725-1842",
        "User-Agent": "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/118.0.0.0 Safari/537.36",
    ]
    /// Seconds before each new try; the third failure also asks the run for fresh addresses.
    private static let waits = [2.0, 4, 8, 16, 30]
    private static var refreshedAt = Date.distantPast

    private(set) var state = State.loading
    let player = AVPlayer()
    @ObservationIgnored private var sources: [String] = []
    @ObservationIgnored private var at = 0
    @ObservationIgnored private var failures = 0
    @ObservationIgnored private var retry: Task<Void, Never>?

    init() {
        player.isMuted = true
        player.allowsExternalPlayback = false
        // the user's music goes on: the preview has no sound
        try? AVAudioSession.sharedInstance().setCategory(.ambient, options: .mixWithOthers)
    }

    func show(_ item: VideoItem) {
        if item.sources != sources {
            sources = item.sources
            at = 0
            failures = 0
            open()
        }
    }

    private func open() {
        retry?.cancel()
        guard !sources.isEmpty, let url = URL(string: sources[at % sources.count]) else { return }
        state = .loading
        let asset = AVURLAsset(url: url, options: ["AVURLAssetHTTPHeaderFieldsKey": Self.headers])
        player.replaceCurrentItem(with: AVPlayerItem(asset: asset))
    }

    /// Every few seconds: follow the task (pause with it, catch up when more than 3 seconds away)
    /// and notice trouble.
    func sync(_ position: Int, paused: Bool) {
        guard let item = player.currentItem else { return }
        switch item.status {
        case .failed:
            failed()
        case .readyToPlay:
            failures = 0
            state = .playing
            if paused { return player.pause() }
            if position >= 0, abs(player.currentTime().seconds - Double(position)) > 3 {
                player.seek(to: CMTime(value: CMTimeValue(position), timescale: 1))
            }
            player.play()
        default:
            break
        }
    }

    func close() {
        retry?.cancel()
        player.replaceCurrentItem(with: nil)
        sources = []
    }

    private func failed() {
        player.replaceCurrentItem(with: nil)
        failures += 1
        at += 1 // the next address
        state = failures < 3 ? .retrying : .failed
        if failures == 3, Date.now.timeIntervalSince(Self.refreshedAt) > 90 {
            Self.refreshedAt = .now
            try? Data("refresh".utf8).write(to: Core.paths.previewRefresh)
        }
        let wait = Self.waits[min(failures, Self.waits.count) - 1]
        retry = Task {
            try? await Task.sleep(for: .seconds(wait))
            if !Task.isCancelled { open() }
        }
    }
}

private struct PlayerLayer: UIViewRepresentable {
    final class Layer: UIView {
        override class var layerClass: AnyClass { AVPlayerLayer.self }
    }

    let player: AVPlayer

    func makeUIView(context: Context) -> Layer {
        let v = Layer()
        (v.layer as? AVPlayerLayer)?.player = player
        v.isUserInteractionEnabled = false
        return v
    }

    func updateUIView(_ view: Layer, context: Context) {}
}

struct VideoTile: View {
    let item: VideoItem
    @State private var preview = PreviewPlayer()
    private let clock = Timer.publish(every: 3, on: .main, in: .common).autoconnect()

    private var text: String {
        switch preview.state {
        case .loading: "正在加载…"
        case .playing: ""
        case .retrying: "加载失败，正在重试…"
        case .failed: "视频暂时无法加载，正在重试（不影响任务运行）"
        }
    }

    var body: some View {
        ZStack {
            Color.black
            PlayerLayer(player: preview.player)
            Text(text).font(.caption).foregroundStyle(.white.opacity(0.8)).padding()
        }
        .aspectRatio(16 / 9, contentMode: .fit)
        .clipShape(.rect(cornerRadius: Theme.radius))
        .accessibilityLabel("视频预览")
        .onAppear { preview.show(item) }
        .onChange(of: item) { preview.show(item) }
        .onReceive(clock) { _ in preview.sync(item.position, paused: Run.shared.paused) }
        .onDisappear { preview.close() }
    }
}
