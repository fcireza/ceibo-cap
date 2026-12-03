import Foundation
import Testing
@testable import ceibo

/// Contract `settings.*` defaults versus `Prefs` (S1, S6: `revealOnStop` default true, read by every platform).
///
/// Tests that read or write `Prefs` point `Prefs.defaults` at a fresh `UserDefaults(suiteName:)` and remove it
/// afterwards, so they always run and never touch the test process's own defaults.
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

/// Runs `body` with `Prefs` stored in a new empty suite, then restores `.standard` and deletes the suite.
private func withFreshPrefs<R>(_ body: (UserDefaults) throws -> R) throws -> R {
    let name = "ceibo-test-\(UUID().uuidString)"
    let suite = try #require(UserDefaults(suiteName: name))
    let previous = Prefs.defaults
    Prefs.defaults = suite
    defer {
        Prefs.defaults = previous
        suite.removePersistentDomain(forName: name)
    }
    return try body(suite)
}

/// `Prefs.defaults` is global state, so the tests that swap it run one at a time.
@Suite(.serialized) struct ContractSettingsTests {
    @Test func everyContractSettingIsCoveredHere() throws {
        // A new key under settings must get an assertion below; this fails until it does.
        let known: Set<String> = ["resolution", "fps", "codec", "audio", "systemAudio", "mic", "lastTarget",
                                  "notifySaved", "notifyStart", "notifyDisk", "notifyBig", "notifyBigGb",
                                  "launchAtLogin", "appearance", "autoUpdate", "revealOnStop", "shortcut", "saveDir"]
        // Keys whose `platforms` list leaves out macOS (e.g. `experimental`, Windows/Linux only) have no Prefs.
        let forMac = try settings().filter { _, entry in
            (entry["platforms"] as? [String])?.contains("macos") ?? true
        }
        #expect(Set(forMac.keys) == known)
    }

    @Test func prefsDefaultsMatchTheContract() throws {
        try withFreshPrefs { suite in
            let s = try settings()
            for key in try storedKeys() { #expect(suite.object(forKey: key) == nil, "fresh suite holds \(key)") }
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
            #expect(Prefs.recordingsPath == (try def("saveDir") as String), "saveDir (Prefs.recordingsPath)")
            let byOs = try #require(s["shortcut"]?["defaultByOs"] as? [String: String])
            #expect(Prefs.shortcut.formatted == byOs["macos"], "shortcut macOS default")
        }
    }

    @Test func prefsRoundTripStaysInItsSuite() throws {
        let otherName = "ceibo-test-\(UUID().uuidString)"
        let other = try #require(UserDefaults(suiteName: otherName))
        defer { other.removePersistentDomain(forName: otherName) }
        try withFreshPrefs { suite in
            #expect(Prefs.revealOnStop == true)
            Prefs.revealOnStop = false
            Prefs.fps = 60
            #expect(Prefs.revealOnStop == false)
            #expect(Prefs.fps == 60)
            #expect(suite.object(forKey: "revealOnStop") as? Bool == false)
            #expect(suite.integer(forKey: "fps") == 60)
            #expect(other.object(forKey: "revealOnStop") == nil)
            #expect(other.object(forKey: "fps") == nil)
        }
        #expect(Prefs.defaults === UserDefaults.standard)
    }

    @Test func swiftKeyOverridesMatchPrefsKeys() throws {
        // Prefs persists notifyBigGB under that exact key; the contract names it notifyBigGb.
        #expect(try settings()["notifyBigGb"]?["swiftKey"] as? String == "notifyBigGB")
        // «Guardar en»: macOS guarda la carpeta en `recordingsPath`; Windows y Linux en `saveDir`.
        #expect(try settings()["saveDir"]?["swiftKey"] as? String == "recordingsPath")
    }

    @Test func fpsValuesMatchThePrefsChoices() throws {
        // `fpsChoices` feeds both the Settings picker and `Prefs.fps`; it must equal the contract list, in order.
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("contract/ceibo-contract.json")
        let root = try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
        let fps = try #require(root["fpsValues"] as? [Int])
        #expect(fpsChoices == fps)
        for p in QualityPreset.allCases { #expect(fpsChoices.contains(p.fps), "\(p) fps offered") }
        let fpsDefault = try #require((root["settings"] as? [String: [String: Any]])?["fps"]?["default"] as? Int)
        #expect(fpsChoices.contains(fpsDefault))
    }
}

private func resolutionKey(_ r: VideoResolution) -> String {
    switch r {
    case .original: "original"
    case .p1080: "p1080"
    case .p720: "p720"
    }
}
