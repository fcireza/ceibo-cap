import Foundation
import Testing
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
        #expect(QualityPreset.high.hint.hasPrefix("Resolución original · 30 fps · H.264 · audio alto. "))
        #expect(QualityPreset.high.hint.contains("≈10 GB por hora"))
        #expect(!QualityPreset.normal.hint.contains("GB"))
    }
}

@Suite struct SettingsDraftTests {
    private func draft(path: String, autoUpdate: Bool = false) -> SettingsDraft {
        SettingsDraft(resolution: .original, fps: 30, codec: .h264, audio: .high, systemAudio: true, mic: false,
                      notifySaved: true, notifyStart: false, notifyDisk: true, notifyBig: true, notifyBigGB: 5,
                      launchAtLogin: false, autoUpdate: autoUpdate, recordingsPath: path)
    }
    @Test func recordingsPathMakesDraftDirty() {
        #expect(draft(path: "") == draft(path: ""))
        #expect(draft(path: "") != draft(path: "/tmp/x"))
    }
    @Test func autoUpdateMakesDraftDirty() {
        #expect(draft(path: "", autoUpdate: false) != draft(path: "", autoUpdate: true))
    }
}

@Suite struct UpdatesTests {
    @Test func newerStableVersionsCompareNumerically() {
        #expect(Updates.isNewer(current: "0.1.0", latest: "0.1.1"))
        #expect(Updates.isNewer(current: "0.9.0", latest: "0.10.0"))
        #expect(Updates.isNewer(current: "0.1.0", latest: "v1.0.0"))
        #expect(!Updates.isNewer(current: "0.2.0", latest: "0.2.0"))
        #expect(!Updates.isNewer(current: "0.3.0", latest: "0.2.9"))
    }

    @Test func prereleaseAndMalformedVersionsNeverNotify() {
        #expect(!Updates.isNewer(current: "0.1.0", latest: "0.2.0-rc.1"))
        #expect(!Updates.isNewer(current: "0.0.0-dev", latest: "0.1.0"))
        #expect(!Updates.isNewer(current: "0.1.0", latest: "1.2"))
    }

    @Test func releaseJSONIsParsedAndDraftsOrPrereleasesIgnored() {
        let ok = Data(#"{"tagName":"v0.2.0","url":"https://x/y","isPrerelease":false,"isDraft":false}"#.utf8)
        #expect(Updates.parseRelease(ok) == Updates.Release(version: "0.2.0", url: "https://x/y"))
        #expect(Updates.parseRelease(Data(#"{"tagName":"v0.2.0","url":"u","isPrerelease":true}"#.utf8)) == nil)
        #expect(Updates.parseRelease(Data(#"{"tagName":"v0.2.0","url":"u","isDraft":true}"#.utf8)) == nil)
        #expect(Updates.parseRelease(Data("nope".utf8)) == nil)
    }

    @Test func expectedHashReadsTheMatchingLineOnly() {
        let h = String(repeating: "a", count: 64)
        let sums = "\(h)  CeiboCap-0.2.0.dmg\n\(String(repeating: "b", count: 64))  other.zip\n"
        #expect(Updates.expectedHash(sums: sums, name: "CeiboCap-0.2.0.dmg") == h)
        #expect(Updates.expectedHash(sums: sums, name: "missing.dmg") == nil)
        #expect(Updates.expectedHash(sums: "short  x.dmg", name: "x.dmg") == nil)
    }

    @Test func installScriptWaitsQuotesPathsAndOnlyReopensWhenAsked() {
        let s = Updates.installScript(dmg: "/tmp/it's/a.dmg", appPath: "/Users/x/Applications/Ceibo Cap.app", pid: 42, relaunch: true)
        #expect(s.contains("kill -0 42"))
        #expect(s.contains("'/tmp/it'\\''s/a.dmg'"))
        #expect(s.contains("DEST='/Users/x/Applications/Ceibo Cap.app'"))
        #expect(s.contains("open \"$DEST\""))
        #expect(!Updates.installScript(dmg: "/tmp/a.dmg", appPath: "/x/A.app", pid: 1, relaunch: false).contains("open \"$DEST\""))
    }
}
