import AppKit
import Sparkle

/// Automatic updates on macOS are handled by Sparkle (appcast signed with EdDSA, see the release workflow).
enum Updates {
    /// Created at launch by the app delegate; nil in headless modes such as `--snapshot`.
    static var controller: SPUStandardUpdaterController?

    /// Orange of the «●» next to «Actualizar a X» (design 04, `#f08a1c`).
    static let dotColor = NSColor(srgbRed: 0xf0 / 255, green: 0x8a / 255, blue: 0x1c / 255, alpha: 1)

    /// «Actualizar a X ●»: the title plus the orange dot, built once with the menu font.
    /// Spanish-only like every menu label: the app's own UI is Spanish; only Sparkle's dialog follows the system language.
    static func menuTitle(version: String) -> NSAttributedString {
        let font = NSFont.menuFont(ofSize: 0)
        let styled = NSMutableAttributedString(string: UpdateNotice.title(version) + " ", attributes: [.font: font])
        styled.append(NSAttributedString(string: "●", attributes: [.font: font, .foregroundColor: dotColor]))
        return styled
    }

    /// Version of this build, from the app bundle (stamped by the release workflow).
    static var currentVersion: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.0.0"
    }

    /// Scheduled/automatic checks wait while recording; a check the person asked for always runs.
    static func shouldAllowCheck(isRecording: Bool, userInitiated: Bool) -> Bool { userInitiated || !isRecording }

    /// An installed update relaunches the app only when no recording would be cut.
    static func shouldPostponeRelaunch(isRecording: Bool) -> Bool { isRecording }

    /// Value to give Sparkle for the legacy "autoUpdate" preference: only once, and only if one was stored.
    static func autoUpdateMigration(legacy: Bool?, alreadyMigrated: Bool) -> Bool? { alreadyMigrated ? nil : legacy }
}
