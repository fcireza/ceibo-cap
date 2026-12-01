import Foundation
import Testing
@testable import ceibo

/// Contract `settings.*` defaults versus `Prefs` (S1, S6: `revealOnStop` default true, read by every platform).
///
/// `Prefs` reads a private `UserDefaults.standard`, so a per-test `UserDefaults(suiteName:)` cannot be injected
/// without changing production code. These tests therefore never write: they run only when the test process's own
/// defaults domain holds none of the contract keys (a fresh one, as on CI), so every getter returns its fallback.
private func settings() throws -> [String: [String: Any]] {
    let url = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent()  // ceiboTests/, Tests/
        .deletingLastPathComponent().deletingLastPathComponent()  // Source/macOS, Source
        .appendingPathComponent("contract/ceibo-contract.json")
    let object = try JSONSerialization.jsonObject(with: Data(contentsOf: url))
    let root = try #require(object as? [String: Any])
    return try #require(root["settings"] as? [String: [String: Any]])
}

/// UserDefaults key per contract setting (`swiftKey` overrides the contract name).
private func storedKeys() throws -> [String] {
    try settings().map { name, entry in entry["swiftKey"] as? String ?? name }
}

private func defaultsAreFresh() -> Bool {
    guard let keys = try? storedKeys() else { return false }
    return keys.allSatisfy { UserDefaults.standard.object(forKey: $0) == nil }
}

@Suite struct ContractSettingsTests {
    @Test func everyContractSettingIsCoveredHere() throws {
        // A new key under settings must get an assertion below; this fails until it does.
        let known: Set<String> = ["resolution", "fps", "codec", "audio", "systemAudio", "mic", "lastTarget",
                                  "notifySaved", "notifyStart", "notifyDisk", "notifyBig", "notifyBigGb",
                                  "launchAtLogin", "appearance", "autoUpdate", "revealOnStop", "shortcut"]
        #expect(Set(try settings().keys) == known)
    }

    @Test(.enabled(if: defaultsAreFresh(), "the test process defaults already hold a contract key"))
    func prefsDefaultsMatchTheContract() throws {
        let s = try settings()
        func def<T>(_ name: String, _ type: T.Type = T.self) throws -> T {
            try #require(s[name]?["default"] as? T, "settings.\(name).default")
        }
        let resolution: String = try def("resolution")
        #expect(resolutionKey(Prefs.resolution) == resolution, "resolution")
        #expect(Prefs.fps == (try def("fps") as Int), "fps")
        #expect(Prefs.codec.rawValue == (try def("codec") as String), "codec")
        #expect(Prefs.audio.rawValue == (try def("audio") as String), "audio")
        #expect(Prefs.systemAudio == (try def("systemAudio") as Bool), "systemAudio")
        #expect(Prefs.mic == (try def("mic") as Bool), "mic")
        #expect(Prefs.lastTarget == (try def("lastTarget") as String), "lastTarget")
        #expect(Prefs.notifySaved == (try def("notifySaved") as Bool), "notifySaved")
        #expect(Prefs.notifyStart == (try def("notifyStart") as Bool), "notifyStart")
        #expect(Prefs.notifyDisk == (try def("notifyDisk") as Bool), "notifyDisk")
        #expect(Prefs.notifyBig == (try def("notifyBig") as Bool), "notifyBig")
        #expect(Prefs.notifyBigGB == (try def("notifyBigGb") as Int), "notifyBigGb")
        #expect(Prefs.launchAtLogin == (try def("launchAtLogin") as Bool), "launchAtLogin")
        #expect(Prefs.appearance.rawValue == (try def("appearance") as String), "appearance")
        #expect(Prefs.autoUpdate == (try def("autoUpdate") as Bool), "autoUpdate")
        #expect(Prefs.revealOnStop == (try def("revealOnStop") as Bool), "revealOnStop (S1, S6)")
        let byOs = try #require(s["shortcut"]?["defaultByOs"] as? [String: String])
        #expect(Prefs.shortcut.formatted == byOs["macos"], "shortcut macOS default")
    }

    @Test func swiftKeyOverridesMatchPrefsKeys() throws {
        // Prefs persists notifyBigGB under that exact key; the contract names it notifyBigGb.
        #expect(try settings()["notifyBigGb"]?["swiftKey"] as? String == "notifyBigGB")
    }

    @Test func fpsValuesMatchThePrefsChoices() throws {
        // The Settings picker (SettingsView.swift:374) and Prefs.fps (Prefs.swift:46) hold the list inline as
        // [15, 30, 60], so no constant is reachable. Reachable: the contract list and the fps of every preset.
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("contract/ceibo-contract.json")
        let root = try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
        let fps = try #require(root["fpsValues"] as? [Int])
        #expect(fps == [15, 30, 60])
        for p in QualityPreset.allCases { #expect(fps.contains(p.fps), "\(p) fps offered") }
        let fpsDefault = try #require((root["settings"] as? [String: [String: Any]])?["fps"]?["default"] as? Int)
        #expect(fps.contains(fpsDefault))
    }
}

private func resolutionKey(_ r: VideoResolution) -> String {
    switch r {
    case .original: "original"
    case .p1080: "p1080"
    case .p720: "p720"
    }
}
