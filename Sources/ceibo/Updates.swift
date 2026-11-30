import Foundation
import Sparkle

/// Automatic updates on macOS are handled by Sparkle (appcast signed with EdDSA, see the release workflow).
enum Updates {
    /// Created at launch by the app delegate; nil in headless modes such as `--snapshot`.
    static var controller: SPUStandardUpdaterController?

    /// Version of this build, from the app bundle (stamped by the release workflow).
    static var currentVersion: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "0.0.0"
    }
}
