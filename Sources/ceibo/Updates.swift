import Foundation

/// Looks for a newer published release. The repository is private, so the lookup uses the GitHub CLI
/// (`gh`) with the user's session; without `gh` or a session there is simply no check.
/// Mirrors ceibo-core's `update` module, so every platform answers the same way.
enum Updates {
    static let repo = "fcireza/ceibo-cap"

    struct Release: Equatable {
        let version: String
        let url: String
    }

    /// Version of this build, from the app bundle (stamped by the release workflow).
    static var currentVersion: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.0.0"
    }

    /// `X.Y.Z` as numbers; nil for prereleases or anything else.
    static func parse(version: String) -> [Int]? {
        let v = version.hasPrefix("v") ? String(version.dropFirst()) : version
        let parts = v.split(separator: ".", omittingEmptySubsequences: false).map { Int($0) }
        guard parts.count == 3, !parts.contains(where: { $0 == nil }) else { return nil }
        return parts.compactMap { $0 }
    }

    /// True only when `latest` is a stable version greater than `current`.
    static func isNewer(current: String, latest: String) -> Bool {
        guard let c = parse(version: current), let l = parse(version: latest) else { return false }
        return l.lexicographicallyPrecedes(c) ? false : l != c
    }

    /// Reads `gh release view --json tagName,url,isPrerelease,isDraft`; drafts and prereleases are ignored.
    static func parseRelease(_ data: Data) -> Release? {
        guard let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              obj["isPrerelease"] as? Bool != true, obj["isDraft"] as? Bool != true,
              let tag = obj["tagName"] as? String, parse(version: tag) != nil,
              let url = obj["url"] as? String else { return nil }
        return Release(version: tag.hasPrefix("v") ? String(tag.dropFirst()) : tag, url: url)
    }

    /// A GUI app does not inherit the shell PATH, so the usual install places are tried.
    private static var ghPath: String? {
        ["/opt/homebrew/bin/gh", "/usr/local/bin/gh", "/usr/bin/gh"].first { FileManager.default.isExecutableFile(atPath: $0) }
    }

    /// The latest published release, or nil when it cannot be fetched. Blocking: call it off the main thread.
    static func fetchLatest() -> Release? {
        guard let gh = ghPath else { return nil }
        let p = Process()
        p.executableURL = URL(fileURLWithPath: gh)
        p.arguments = ["release", "view", "--repo", repo, "--json", "tagName,url,isPrerelease,isDraft"]
        let out = Pipe()
        p.standardOutput = out
        p.standardError = FileHandle.nullDevice
        p.standardInput = FileHandle.nullDevice
        do { try p.run() } catch { return nil }
        let data = out.fileHandleForReading.readDataToEndOfFile()
        p.waitUntilExit()
        return p.terminationStatus == 0 ? parseRelease(data) : nil
    }
}
