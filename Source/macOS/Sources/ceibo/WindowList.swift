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

/// One listed window: its id and the title already normalized for display (see `windowMenuTitle`).
struct AppWindow: Equatable {
    var id: UInt32
    var title: String
}

/// What the "Grabar una app" menu shows for one app.
struct AppEntry: Equatable {
    var bundleId: String
    var name: String
    var windows: [AppWindow]
}

/// Pure: groups windows by app (one entry per window, normal layer, on screen, non-empty title, at most `limit` per app),
/// adds the `known` apps (bundleId, name) that have no listed window, drops `excluding`, sorts by name.
/// This is the single place that filters and normalizes window titles; callers use `AppWindow.title` as is.
func groupWindowsByApp(_ windows: [LiveWindow], known: [(bundleId: String, name: String)] = [],
                       excluding: String? = nil, limit: Int = maxWindowMenuItems) -> [AppEntry] {
    var order: [String] = []
    var entries: [String: AppEntry] = [:]
    func ensureEntry(_ id: String, _ name: String) {
        if entries[id] == nil { entries[id] = AppEntry(bundleId: id, name: name, windows: []); order.append(id) }
    }
    for w in windows where w.layer == 0 && w.onScreen && !w.bundleId.isEmpty && !w.appName.isEmpty && w.bundleId != excluding {
        ensureEntry(w.bundleId, w.appName)
        guard let title = windowMenuTitle(w.title), var entry = entries[w.bundleId], entry.windows.count < limit else { continue }
        entry.windows.append(AppWindow(id: w.id, title: title))
        entries[w.bundleId] = entry
    }
    for k in known where !k.name.isEmpty && !k.bundleId.isEmpty && k.bundleId != excluding { ensureEntry(k.bundleId, k.name) }
    return order.compactMap { entries[$0] }
        .sorted { $0.name.localizedCaseInsensitiveCompare($1.name) == .orderedAscending }
}

/// Reads the current on-screen windows synchronously. Chosen over a timer-refreshed ScreenCaptureKit list because it is
/// current at the exact moment the menu opens, needs no permission prompt (titles of other apps are simply empty without
/// Screen Recording access) and keeps window ids compatible with SCWindow.windowID. Other Spaces and minimized windows are
/// not on screen and are not listed.
func currentLiveWindows() -> [LiveWindow] {
    guard let info = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] else { return [] }
    struct Owner { var bundleId: String; var appName: String }
    var cache: [pid_t: Owner] = [:]
    return info.compactMap { d in
        guard let num = d[kCGWindowNumber as String] as? Int,
              let pid = (d[kCGWindowOwnerPID as String] as? Int).map(pid_t.init) else { return nil }
        let owner: Owner
        if let cached = cache[pid] {
            owner = cached
        } else {
            guard let app = NSRunningApplication(processIdentifier: pid), let b = app.bundleIdentifier else { return nil }
            owner = Owner(bundleId: b, appName: app.localizedName ?? "")
            cache[pid] = owner
        }
        return LiveWindow(id: UInt32(truncatingIfNeeded: num), bundleId: owner.bundleId, appName: owner.appName, title: d[kCGWindowName as String] as? String ?? "",
                          layer: d[kCGWindowLayer as String] as? Int ?? -1, onScreen: true)
    }
}
