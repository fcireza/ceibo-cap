import Foundation
import Testing
import UserNotifications
@testable import ceibo

@Suite struct PresetKeyboardTests {
    @Test func arrowsMoveAndClampAtTheEnds() {
        #expect(QualityPreset.moved(from: .small, by: 1) == .normal)
        #expect(QualityPreset.moved(from: .normal, by: 1) == .high)
        #expect(QualityPreset.moved(from: .high, by: 1) == .high)
        #expect(QualityPreset.moved(from: .normal, by: -1) == .small)
        #expect(QualityPreset.moved(from: .small, by: -1) == .small)
    }

    @Test func customValuesEnterFromTheArrowsDirection() {
        #expect(QualityPreset.moved(from: nil, by: 1) == .small)
        #expect(QualityPreset.moved(from: nil, by: -1) == .high)
    }
}

@Suite struct RecordingsFolderTests {
    private func scratch() throws -> URL {
        try FileManager.default.url(for: .itemReplacementDirectory, in: .userDomainMask,
                                    appropriateFor: FileManager.default.temporaryDirectory, create: true)
    }

    @Test func emptyCustomUsesDefault() {
        let d = URL(fileURLWithPath: "/tmp/default-x")
        #expect(RecordingsFolder.resolve(custom: "", default: d) == .init(url: d, fellBack: false))
    }

    @Test func existingWritableFolderIsUsed() throws {
        let dir = try scratch()
        defer { try? FileManager.default.removeItem(at: dir) }
        let r = RecordingsFolder.resolve(custom: dir.path, default: URL(fileURLWithPath: "/tmp/d"))
        #expect(r.url.path == dir.path && !r.fellBack)
    }

    @Test func missingFolderIsCreated() throws {
        let dir = try scratch()
        defer { try? FileManager.default.removeItem(at: dir) }
        let sub = dir.appendingPathComponent("nueva").path
        #expect(!RecordingsFolder.resolve(custom: sub, default: dir).fellBack)
        #expect(FileManager.default.fileExists(atPath: sub))
    }

    @Test func fileInsteadOfFolderFallsBack() throws {
        let dir = try scratch()
        defer { try? FileManager.default.removeItem(at: dir) }
        let file = dir.appendingPathComponent("f")
        try Data().write(to: file)
        #expect(RecordingsFolder.resolve(custom: file.path, default: dir) == .init(url: dir, fellBack: true))
    }

    @Test func readOnlyFolderFallsBack() throws {
        let dir = try scratch()
        let ro = dir.appendingPathComponent("ro")
        try FileManager.default.createDirectory(at: ro, withIntermediateDirectories: true)
        try FileManager.default.setAttributes([.posixPermissions: 0o500], ofItemAtPath: ro.path)
        defer {
            try? FileManager.default.setAttributes([.posixPermissions: 0o700], ofItemAtPath: ro.path)
            try? FileManager.default.removeItem(at: dir)
        }
        #expect(RecordingsFolder.resolve(custom: ro.path, default: dir) == .init(url: dir, fellBack: true))
    }

    @Test func uncreatableFolderFallsBack() {
        let d = URL(fileURLWithPath: "/tmp/d")
        #expect(RecordingsFolder.resolve(custom: "/dev/null/nope", default: d).fellBack)
    }
}

@Suite struct SnapshotArgumentTests {
    @Test func parsesDirectory() {
        #expect(snapshotDirectory(arguments: ["ceibo", "--snapshot", "/tmp/x"])?.path == "/tmp/x")
    }
    @Test func missingFlagOrValueIsNil() {
        #expect(snapshotDirectory(arguments: ["ceibo"]) == nil)
        #expect(snapshotDirectory(arguments: ["ceibo", "--snapshot"]) == nil)
    }
}

@Suite struct PresetHintTests {
    @Test func hintsComeFromValues() {
        #expect(QualityPreset.small.hint == "720p · 15 fps · HEVC · audio medio. El más liviano.")
        #expect(QualityPreset.normal.hint == "1080p · 30 fps · H.264 · audio alto. Equilibrado.")
        #expect(QualityPreset.high.hint == "Resolución original · 30 fps · H.264. ≈10 GB por hora (medido en tu Mac).")
        #expect(!QualityPreset.normal.hint.contains("GB"))
    }
}

@Suite struct SettingsDraftTests {
    private func draft(path: String, autoUpdate: Bool = false, reveal: Bool = true, shortcut: Shortcut = .default) -> SettingsDraft {
        SettingsDraft(resolution: .original, fps: 30, codec: .h264, audio: .high, systemAudio: true, mic: false,
                      notifySaved: true, notifyStart: false, notifyDisk: true, notifyBig: true, notifyBigGB: 5,
                      launchAtLogin: false, autoUpdate: autoUpdate, recordingsPath: path, revealOnStop: reveal, shortcut: shortcut)
    }
    @Test func recordingsPathMakesDraftDirty() {
        #expect(draft(path: "") == draft(path: ""))
        #expect(draft(path: "") != draft(path: "/tmp/x"))
    }
    @Test func revealOnStopMakesDraftDirty() {
        #expect(draft(path: "", reveal: true) != draft(path: "", reveal: false))
    }
    @Test func shortcutMakesDraftDirty() throws {
        let other = try #require(Shortcut("⌃⌥F5"))
        #expect(draft(path: "", shortcut: .default) == draft(path: "", shortcut: Shortcut("⌘⌥R")!))
        #expect(draft(path: "", shortcut: .default) != draft(path: "", shortcut: other))
    }
    @Test func autoUpdateMakesDraftDirty() {
        #expect(draft(path: "", autoUpdate: false) != draft(path: "", autoUpdate: true))
    }
}

@Suite struct NotificationAccessTests {
    @Test func mapsSystemValues() {
        #expect(notificationAccess(authorizationStatus: .authorized, alertSetting: .enabled) == .authorized)
        #expect(notificationAccess(authorizationStatus: .authorized, alertSetting: .disabled) == .denied)
        #expect(notificationAccess(authorizationStatus: .denied, alertSetting: .disabled) == .denied)
        #expect(notificationAccess(authorizationStatus: .notDetermined, alertSetting: .notSupported) == .notDetermined)
        #expect(notificationAccess(authorizationStatus: .provisional, alertSetting: .enabled) == .other)
    }
}

@Suite struct RevealOnStopTests {
    @Test func revealsOnlyWhenEnabledAndSaved() {
        #expect(shouldRevealRecording(revealOnStop: true, saved: true))
        #expect(!shouldRevealRecording(revealOnStop: false, saved: true))
        #expect(!shouldRevealRecording(revealOnStop: true, saved: false))
        #expect(!shouldRevealRecording(revealOnStop: false, saved: false))
    }
}

@Suite struct UpdatesPolicyTests {
    @Test func scheduledChecksWaitWhileRecordingButManualOnesRun() {
        #expect(!Updates.shouldAllowCheck(isRecording: true, userInitiated: false))
        #expect(Updates.shouldAllowCheck(isRecording: true, userInitiated: true))
        #expect(Updates.shouldAllowCheck(isRecording: false, userInitiated: false))
    }
    @Test func relaunchIsPostponedOnlyWhileRecording() {
        #expect(Updates.shouldPostponeRelaunch(isRecording: true))
        #expect(!Updates.shouldPostponeRelaunch(isRecording: false))
    }
    @Test func legacyAutoUpdateMigratesOnceAndOnlyWhenStored() {
        #expect(Updates.autoUpdateMigration(legacy: true, alreadyMigrated: false) == true)
        #expect(Updates.autoUpdateMigration(legacy: false, alreadyMigrated: false) == false)
        #expect(Updates.autoUpdateMigration(legacy: nil, alreadyMigrated: false) == nil)
        #expect(Updates.autoUpdateMigration(legacy: true, alreadyMigrated: true) == nil)
    }
}
