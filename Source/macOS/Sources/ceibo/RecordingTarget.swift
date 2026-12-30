import Foundation

/// What a recording captures, persisted as a string in Prefs.lastTarget:
/// "screen", a bundle id, or "<bundleId>::<windowID>".
enum RecordingTarget: Equatable {
    case screen
    case app(String)
    case window(bundleId: String, windowID: UInt32)

    static let separator = "::"

    /// Nil for a malformed string (empty, empty bundle id, empty or non-numeric window id).
    init?(_ text: String) {
        if text.isEmpty { return nil }
        if text == "screen" { self = .screen; return }
        if let r = text.range(of: RecordingTarget.separator, options: .backwards) {
            let bundle = String(text[..<r.lowerBound])
            let id = String(text[r.upperBound...])
            guard !bundle.isEmpty, !id.isEmpty, id.allSatisfy({ $0.isASCII && $0.isNumber }), let n = UInt32(id) else { return nil }
            self = .window(bundleId: bundle, windowID: n)
            return
        }
        self = .app(text)
    }

    var string: String {
        switch self {
        case .screen: return "screen"
        case .app(let b): return b
        case .window(let b, let id): return "\(b)\(RecordingTarget.separator)\(id)"
        }
    }

    /// Bundle id of the app the target belongs to (nil for the screen).
    var bundleId: String? {
        switch self {
        case .screen: return nil
        case .app(let b), .window(let b, _): return b
        }
    }
}

/// How many windows an app's submenu lists, and the longest title shown in the menu.
let maxWindowMenuItems = 15
let maxWindowTitleLength = 60

/// Menu title for a window: trimmed, one line, truncated with an ellipsis. Nil when empty.
func windowMenuTitle(_ raw: String, limit: Int = maxWindowTitleLength) -> String? {
    let t = raw.split(whereSeparator: \.isNewline).joined(separator: " ").trimmingCharacters(in: .whitespaces)
    if t.isEmpty { return nil }
    return t.count > limit ? String(t.prefix(limit - 1)) + "…" : t
}

/// The display the pointer is on, or the first one when it is unknown or not capturable.
func displayToRecord<Display>(_ displays: [Display], id: (Display) -> UInt32, pointed: UInt32?) -> Display? {
    displays.first { id($0) == pointed } ?? displays.first
}
