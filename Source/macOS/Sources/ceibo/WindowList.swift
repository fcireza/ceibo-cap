import AppKit
import CoreGraphics

/// One window as read from CGWindowListCopyWindowInfo (ids match SCWindow.windowID).
struct LiveWindow: Equatable {
    var id: UInt32
    var bundleId: String
    var appName: String
    var title: String
    var layer: Int
    var onScreen: Bool
}

/// What the "Grabar una app" menu shows for one app.
struct AppEntry: Equatable {
    var bundleId: String
    var name: String
    var windows: [LiveWindow]
}

/// Pure: groups windows by app (one entry per window, normal layer, on screen, non-empty title, at most `limit` per app),
/// adds the `known` apps (bundleId, name) that have no listed window, drops `excluding`, sorts by name.
func groupWindowsByApp(_ windows: [LiveWindow], known: [(bundleId: String, name: String)] = [],
                       excluding: String? = nil, limit: Int = maxWindowMenuItems) -> [AppEntry] {
    var order: [String] = []
    var entries: [String: AppEntry] = [:]
    func entry(_ id: String, _ name: String) {
        if entries[id] == nil { entries[id] = AppEntry(bundleId: id, name: name, windows: []); order.append(id) }
    }
    for w in windows where w.layer == 0 && w.onScreen && !w.bundleId.isEmpty && !w.appName.isEmpty && w.bundleId != excluding {
        entry(w.bundleId, w.appName)
        guard windowMenuTitle(w.title) != nil, entries[w.bundleId]!.windows.count < limit else { continue }
        entries[w.bundleId]!.windows.append(w)
    }
    for k in known where !k.name.isEmpty && !k.bundleId.isEmpty && k.bundleId != excluding { entry(k.bundleId, k.name) }
    return order.compactMap { entries[$0] }
        .sorted { $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending }
}

/// Reads the current on-screen windows synchronously. Chosen over a timer-refreshed ScreenCaptureKit list because it is
/// current at the exact moment the menu opens, needs no permission prompt (titles of other apps are simply empty without
/// Screen Recording access) and keeps window ids compatible with SCWindow.windowID. Other Spaces and minimized windows are
/// not on screen and are not listed.
func currentLiveWindows() -> [LiveWindow] {
    guard let info = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] else { return [] }
    var cache: [pid_t: (String, String)] = [:]
    return info.compactMap { d in
        guard let num = d[kCGWindowNumber as String] as? Int,
              let pid = (d[kCGWindowOwnerPID as String] as? Int).map(pid_t.init) else { return nil }
        if cache[pid] == nil {
            guard let app = NSRunningApplication(processIdentifier: pid), let b = app.bundleIdentifier else { return nil }
            cache[pid] = (b, app.localizedName ?? "")
        }
        let (b, n) = cache[pid]!
        return LiveWindow(id: UInt32(truncatingIfNeeded: num), bundleId: b, appName: n, title: d[kCGWindowName as String] as? String ?? "",
                          layer: d[kCGWindowLayer as String] as? Int ?? -1, onScreen: true)
    }
}
