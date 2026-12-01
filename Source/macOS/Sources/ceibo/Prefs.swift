import AppKit
import Sparkle

/// Persisted in UserDefaults. Defaults reproduce the previous fixed behavior.
/// Window and menu appearance chosen by the user; `.auto` follows the system.
enum Appearance: String, CaseIterable {
    case light, auto, dark

    var label: String { self == .light ? "Claro" : self == .auto ? "Auto" : "Oscuro" }
    var symbol: String { self == .light ? "sun.max" : self == .auto ? "circle.lefthalf.filled" : "moon" }
    var nsAppearance: NSAppearance? {
        self == .light ? NSAppearance(named: .aqua) : self == .dark ? NSAppearance(named: .darkAqua) : nil
    }
}

/// Frames per second offered by Settings, in picker order; `Prefs.fps` accepts only these.
let fpsChoices = [15, 30, 60]

enum Prefs {
    /// Where every setting is stored. Production keeps `.standard`; tests point it at a throwaway
    /// `UserDefaults(suiteName:)`. A plain static var like `Updates.controller` (the target builds in
    /// Swift 5 language mode, so no isolation annotation is needed).
    static var defaults: UserDefaults = .standard
    private static var d: UserDefaults { defaults }
    /// Update by itself: Sparkle's `automaticallyDownloadsUpdates` when the updater exists. Without it
    /// (headless snapshots, tests) the legacy "autoUpdate" key is read and written, and every write is also
    /// kept there so both stay in sync. Off: Sparkle only announces new versions.
    static var autoUpdate: Bool {
        get { Updates.controller?.updater.automaticallyDownloadsUpdates ?? d.object(forKey: "autoUpdate") as? Bool ?? false }
        set {
            d.set(newValue, forKey: "autoUpdate")
            Updates.controller?.updater.automaticallyDownloadsUpdates = newValue
        }
    }
    /// First launch with Sparkle: carries a stored legacy "autoUpdate" value over to Sparkle, once.
    static func migrateAutoUpdateToSparkle() {
        let legacy = d.object(forKey: "autoUpdate") as? Bool
        let done = d.bool(forKey: "autoUpdateMigratedToSparkle")
        if let v = Updates.autoUpdateMigration(legacy: legacy, alreadyMigrated: done) {
            Updates.controller?.updater.automaticallyDownloadsUpdates = v
        }
        d.set(true, forKey: "autoUpdateMigratedToSparkle")
    }
    static var appearance: Appearance {
        get { Appearance(rawValue: d.string(forKey: "appearance") ?? "") ?? .auto }
        set { d.set(newValue.rawValue, forKey: "appearance") }
    }
    static var resolution: VideoResolution {
        get { VideoResolution(rawValue: d.object(forKey: "resolution") as? Int ?? 0) ?? .original }
        set { d.set(newValue.rawValue, forKey: "resolution") }
    }
    static var fps: Int {
        get { fpsChoices.contains(d.integer(forKey: "fps")) ? d.integer(forKey: "fps") : 30 }
        set { d.set(newValue, forKey: "fps") }
    }
    static var codec: VideoCodec {
        get { VideoCodec(rawValue: d.string(forKey: "codec") ?? "") ?? .h264 }
        set { d.set(newValue.rawValue, forKey: "codec") }
    }
    /// Empty = default folder (~/Movies/Grabaciones).
    static var recordingsPath: String {
        get { d.string(forKey: "recordingsPath") ?? "" }
        set { d.set(newValue, forKey: "recordingsPath") }
    }
    static var systemAudio: Bool {
        get { d.object(forKey: "systemAudio") as? Bool ?? true }
        set { d.set(newValue, forKey: "systemAudio") }
    }
    static var mic: Bool {
        get { d.object(forKey: "mic") as? Bool ?? false }
        set { d.set(newValue, forKey: "mic") }
    }
    /// "screen" or the bundle identifier of the last app chosen; one click repeats it.
    static var lastTarget: String {
        get { d.string(forKey: "lastTarget") ?? "screen" }
        set { d.set(newValue, forKey: "lastTarget") }
    }
    static var audio: AudioQuality {
        get { AudioQuality(rawValue: d.string(forKey: "audio") ?? "") ?? .high }
        set { d.set(newValue.rawValue, forKey: "audio") }
    }
    static var notifySaved: Bool {
        get { d.object(forKey: "notifySaved") as? Bool ?? true }
        set { d.set(newValue, forKey: "notifySaved") }
    }
    static var notifyStart: Bool {
        get { d.object(forKey: "notifyStart") as? Bool ?? false }
        set { d.set(newValue, forKey: "notifyStart") }
    }
    static var notifyDisk: Bool {
        get { d.object(forKey: "notifyDisk") as? Bool ?? true }
        set { d.set(newValue, forKey: "notifyDisk") }
    }
    static var notifyBig: Bool {
        get { d.object(forKey: "notifyBig") as? Bool ?? true }
        set { d.set(newValue, forKey: "notifyBig") }
    }
    static var notifyBigGB: Int {
        get { [2, 5, 10].contains(d.integer(forKey: "notifyBigGB")) ? d.integer(forKey: "notifyBigGB") : 5 }
        set { d.set(newValue, forKey: "notifyBigGB") }
    }
    /// Show the finished recording in Finder when it is saved (default on).
    static var revealOnStop: Bool {
        get { d.object(forKey: "revealOnStop") as? Bool ?? true }
        set { d.set(newValue, forKey: "revealOnStop") }
    }
    /// Screen recording was already requested at first open (the system gives no "not determined" state to tell).
    static var screenAccessAsked: Bool {
        get { d.bool(forKey: "screenAccessAsked") }
        set { d.set(newValue, forKey: "screenAccessAsked") }
    }
    /// Global shortcut as the design's symbol string; an unreadable or invalid stored value falls back to the default.
    static var shortcut: Shortcut {
        get {
            guard let text = d.string(forKey: "shortcut"), let s = Shortcut(text), s.problem == nil else { return .default }
            return s
        }
        set { d.set(newValue.formatted, forKey: "shortcut") }
    }
    static var launchAtLogin: Bool {
        get { d.object(forKey: "launchAtLogin") as? Bool ?? false }
        set { d.set(newValue, forKey: "launchAtLogin") }
    }
}
