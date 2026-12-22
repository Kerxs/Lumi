import Foundation
import Security
import UIKit

/// The run's folder and files, the same names as in the other apps.
struct Paths {
    let root: URL
    var config: String { root.appending(path: "config.ini").path }
    var data: String { root.appending(path: "data").path }
    var pause: String { root.appending(path: "pause.flag").path }
    var cookies: URL { root.appending(path: "data/cookies.txt") }
    var previewRefresh: URL { root.appending(path: "data/preview_refresh.flag") }
    var template: String { Bundle.main.path(forResource: "config_template", ofType: "ini") ?? "" }
    var model: String { Bundle.main.path(forResource: "common_old.onnx", ofType: "xz") ?? "" }
}

/// The task core (rust/crates/xxt-ffi): requests by name, strings in and out.
enum Core {
    static let paths = Paths(root: URL.applicationSupportDirectory.appending(path: "Lumi"))
    static let version = Bundle.main.object(forInfoDictionaryKey: "LumiVersion") as? String ?? ""

    /// Must run before any other request. Throws when the key of the saved account cannot be read.
    @MainActor
    static func setup() throws {
        try FileManager.default.createDirectory(atPath: paths.data, withIntermediateDirectories: true)
        // the account stays on this device: not in the iCloud or computer backup
        var root = paths.root
        var off = URLResourceValues()
        off.isExcludedFromBackup = true
        try? root.setResourceValues(off)
        let key = try DataKey.hex()
        call("setup", [paths.data, key, paths.model, version, "iOS " + UIDevice.current.systemVersion])
    }

    @discardableResult
    static func call(_ name: String, _ args: [String] = []) -> String {
        let list = (try? JSONEncoder().encode(args)).flatMap { String(data: $0, encoding: .utf8) } ?? "[]"
        guard let answer = lumi_call(name, list) else { return "" }
        defer { lumi_free(answer) }
        return String(cString: answer)
    }

    /// For requests that use the network or read much: on a thread with room (GCD's have 512 KB).
    static func later(_ name: String, _ args: [String] = []) async -> String {
        await withCheckedContinuation { done in
            let t = Thread { done.resume(returning: call(name, args)) }
            t.stackSize = 4 << 20
            t.start()
        }
    }

    static func read<T: Decodable>(_ type: T.Type, _ json: String) -> T? {
        do {
            return try JSONDecoder().decode(type, from: Data(json.utf8))
        } catch {
            assertionFailure("\(type): \(error)")
            return nil
        }
    }

    /// One run, on its own thread; `ended` gets its code on the main thread.
    static func run(ended: @escaping @MainActor (Int32) -> Void) {
        let t = Thread {
            let code = lumi_run(paths.config, paths.data, paths.pause, { _, json in
                guard let json else { return }
                let text = String(cString: json)
                DispatchQueue.main.async { MainActor.assumeIsolated { Run.shared.event(text) } }
            }, nil)
            DispatchQueue.main.async { MainActor.assumeIsolated { ended(code) } }
        }
        t.start()
    }
}

/// The key that encrypts the account, password, API keys and saved cookies: 256 random bits in the
/// keychain, on this device only.
enum DataKey {
    struct Unavailable: Error { let status: OSStatus }

    private static let query: [CFString: Any] = [
        kSecClass: kSecClassGenericPassword,
        kSecAttrService: "lumi",
        kSecAttrAccount: "data-key",
    ]

    /// Any trouble but "there is none" is an error: a new key in place of an old one would make the
    /// saved account unreadable for good.
    static func hex() throws -> String {
        var find = query
        find[kSecReturnData] = true
        var found: CFTypeRef?
        let status = SecItemCopyMatching(find as CFDictionary, &found)
        if status == errSecSuccess, let key = found as? Data, key.count == 32 {
            return text(key)
        }
        guard status == errSecItemNotFound else { throw Unavailable(status: status) }
        var key = Data(count: 32)
        let made = key.withUnsafeMutableBytes { SecRandomCopyBytes(kSecRandomDefault, 32, $0.baseAddress!) }
        guard made == errSecSuccess else { throw Unavailable(status: made) }
        var add = query
        add[kSecValueData] = key
        add[kSecAttrAccessible] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        let added = SecItemAdd(add as CFDictionary, nil)
        guard added == errSecSuccess else { throw Unavailable(status: added) }
        return text(key)
    }

    private static func text(_ key: Data) -> String { key.map { String(format: "%02x", $0) }.joined() }
}
