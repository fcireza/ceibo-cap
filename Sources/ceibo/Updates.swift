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

    // MARK: Install

    /// Hash listed for `name` in a SHA256SUMS file (`<hash>  <file>` per line).
    static func expectedHash(sums: String, name: String) -> String? {
        for line in sums.split(separator: "\n") {
            let parts = line.split(whereSeparator: { $0 == " " || $0 == "\t" })
            guard parts.count >= 2, parts[0].count == 64 else { continue }
            if parts[1].trimmingCharacters(in: CharacterSet(charactersIn: "*")) == name { return parts[0].lowercased() }
        }
        return nil
    }

    private static func sq(_ s: String) -> String { "'" + s.replacingOccurrences(of: "'", with: "'\\''") + "'" }

    /// Helper script: waits for this app to quit, swaps the app bundle for the one inside the dmg and,
    /// when asked, opens it again. The old bundle is only removed after the new one is in place.
    static func installScript(dmg: String, appPath: String, pid: Int32, relaunch: Bool) -> String {
        """
        #!/bin/sh
        while kill -0 \(pid) 2>/dev/null; do sleep 0.5; done
        DEST=\(sq(appPath))
        MNT=$(mktemp -d) || exit 1
        hdiutil attach \(sq(dmg)) -nobrowse -readonly -mountpoint "$MNT" >/dev/null || exit 1
        SRC=$(find "$MNT" -maxdepth 1 -name '*.app' | head -n 1)
        if [ -n "$SRC" ] && ditto "$SRC" "$DEST.new"; then
          rm -rf "$DEST.old"
          mv "$DEST" "$DEST.old" && mv "$DEST.new" "$DEST" && rm -rf "$DEST.old"
        fi
        rm -rf "$DEST.new"
        hdiutil detach "$MNT" >/dev/null 2>&1
        rm -f \(sq(dmg))
        \(relaunch ? "open \"$DEST\"" : "")
        """
    }

    /// Where this app lives, if that folder can be written (otherwise it cannot replace itself).
    static var installablePath: String? {
        let path = Bundle.main.bundlePath
        let parent = (path as NSString).deletingLastPathComponent
        return FileManager.default.isWritableFile(atPath: parent) && path.hasSuffix(".app") ? path : nil
    }

    private static func run(_ exe: String, _ args: [String]) -> Int32 {
        let p = Process()
        p.executableURL = URL(fileURLWithPath: exe)
        p.arguments = args
        p.standardOutput = FileHandle.nullDevice
        p.standardError = FileHandle.nullDevice
        p.standardInput = FileHandle.nullDevice
        do { try p.run() } catch { return -1 }
        p.waitUntilExit()
        return p.terminationStatus
    }

    /// Downloads `CeiboCap-<version>.dmg` with `gh` and checks it against SHA256SUMS. Blocking.
    static func downloadAndVerify(version: String) -> Result<String, Failure> {
        guard let gh = ghPath else { return .failure(Failure("hace falta la CLI gh con sesión para descargar")) }
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("ceibo-update-\(version)")
        try? FileManager.default.removeItem(at: dir)
        do { try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true) }
        catch { return .failure(Failure("no se pudo crear la carpeta temporal")) }
        let name = "CeiboCap-\(version).dmg"
        guard run(gh, ["release", "download", "v\(version)", "--repo", repo, "--pattern", name, "--pattern", "SHA256SUMS", "--dir", dir.path]) == 0 else {
            return .failure(Failure("no se pudo descargar \(name)"))
        }
        guard let sums = try? String(contentsOf: dir.appendingPathComponent("SHA256SUMS"), encoding: .utf8),
              let want = expectedHash(sums: sums, name: name) else {
            return .failure(Failure("SHA256SUMS no lista \(name)"))
        }
        let dmg = dir.appendingPathComponent(name).path
        let out = Pipe()
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/usr/bin/shasum")
        p.arguments = ["-a", "256", dmg]
        p.standardOutput = out
        p.standardError = FileHandle.nullDevice
        do { try p.run() } catch { return .failure(Failure("no se pudo calcular la suma")) }
        let text = String(data: out.fileHandleForReading.readDataToEndOfFile(), encoding: .utf8) ?? ""
        p.waitUntilExit()
        guard text.split(separator: " ").first.map({ $0.lowercased() }) == want else {
            try? FileManager.default.removeItem(at: dir)
            return .failure(Failure("la suma de \(name) no coincide: se descartó la descarga"))
        }
        return .success(dmg)
    }

    struct Failure: Error, CustomStringConvertible {
        let description: String
        init(_ d: String) { description = d }
    }

    /// Starts the helper script, detached from this process. `relaunch` reopens the app afterwards.
    static func applyOnExit(dmg: String, relaunch: Bool) -> Failure? {
        guard let appPath = installablePath else {
            return Failure("no se puede escribir en la carpeta de la app (instalá la versión nueva a mano)")
        }
        let script = (dmg as NSString).deletingLastPathComponent + "/apply.sh"
        let body = installScript(dmg: dmg, appPath: appPath, pid: ProcessInfo.processInfo.processIdentifier, relaunch: relaunch)
        do { try body.write(toFile: script, atomically: true, encoding: .utf8) } catch { return Failure("no se pudo escribir el instalador") }
        let p = Process()
        p.executableURL = URL(fileURLWithPath: "/bin/sh")
        p.arguments = [script]
        p.standardOutput = FileHandle.nullDevice
        p.standardError = FileHandle.nullDevice
        p.standardInput = FileHandle.nullDevice
        do { try p.run() } catch { return Failure("no se pudo lanzar el instalador") }
        return nil
    }
}
