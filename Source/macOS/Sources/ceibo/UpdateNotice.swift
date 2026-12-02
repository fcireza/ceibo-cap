import Foundation

/// What the menu knows about a newer version (design 04: «Actualizar a X ●» right after «Ajustes…»).
/// Pure: Sparkle's delegate feeds it, the menu reads it. No Sparkle or AppKit here so it can be tested alone.
enum UpdateNotice: Equatable {
    case none
    case pending(version: String)

    /// Numeric components of a version such as "0.9.10" (a leading "v" is accepted); nil when malformed.
    static func components(_ version: String) -> [Int]? {
        var s = version.trimmingCharacters(in: .whitespaces)
        if s.hasPrefix("v") || s.hasPrefix("V") { s.removeFirst() }
        let parts = s.split(separator: ".", omittingEmptySubsequences: false)
        guard !parts.isEmpty else { return nil }
        var out: [Int] = []
        for p in parts {
            guard !p.isEmpty, p.allSatisfy({ $0.isASCII && $0.isNumber }), let n = Int(p) else { return nil }
            out.append(n)
        }
        return out
    }

    /// True only when `found` is numerically newer than `running` ("0.9.10" > "0.9.2"; "1.0" == "1.0.0").
    /// A malformed version on either side never shows the item.
    static func isNewer(found: String, than running: String) -> Bool {
        guard let f = components(found), let r = components(running) else { return false }
        for i in 0..<max(f.count, r.count) {
            let a = i < f.count ? f[i] : 0, b = i < r.count ? r[i] : 0
            if a != b { return a > b }
        }
        return false
    }

    /// State after Sparkle reports a version: pending only if it is newer than the running one.
    static func found(_ version: String, running: String) -> UpdateNotice {
        isNewer(found: version, than: running) ? .pending(version: version) : .none
    }

    /// Sparkle found a valid update: pending only if it is newer than the running build.
    static func afterFound(version: String, running: String) -> UpdateNotice {
        found(version, running: running)
    }

    /// Sparkle found nothing: clear.
    static func afterNotFound() -> UpdateNotice { .none }

    /// End of a Sparkle cycle. A failed cycle (offline, feed error) keeps what was found before;
    /// a finished one drops the pending version once it is no longer newer than the running build.
    static func afterCycle(current: UpdateNotice, running: String, failed: Bool) -> UpdateNotice {
        guard !failed, case .pending(let v) = current, !isNewer(found: v, than: running) else { return current }
        return .none
    }

    /// Version to show in the menu, or nil (no update, the running build already has it, or while recording).
    func menuVersion(running: String, isRecording: Bool) -> String? {
        guard !isRecording, case .pending(let v) = self, UpdateNotice.isNewer(found: v, than: running) else { return nil }
        return v
    }

    static func title(_ version: String) -> String { "Actualizar a \(version)" }
    static func accessibilityLabel(_ version: String) -> String { "Actualizar a \(version), versión nueva" }
}
