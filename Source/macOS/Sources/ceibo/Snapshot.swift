import AppKit
import SwiftUI

struct SnapshotError: Error, CustomStringConvertible {
    let description: String
}

/// The directory after `--snapshot`, or nil when the flag is absent or has no value.
func snapshotDirectory(arguments: [String]) -> URL? {
    guard let i = arguments.firstIndex(of: "--snapshot"), i + 1 < arguments.count else { return nil }
    return URL(fileURLWithPath: arguments[i + 1])
}

/// Design review aid: `ceibo --snapshot <dir>` renders the real Settings view to PNG files
/// (light and dark) and exits, without opening any window on screen or asking for permissions.
/// With the environment variable CEIBO_SNAPSHOT_PERMISSIONS=missing the "Faltan permisos" block is rendered with
/// its three rows, the Micrófono row and the Notificaciones section hidden, and Sonido and Notificaciones open so the absence is
/// visible (a review aid only: the normal app never reads this variable).
@MainActor
func renderSettingsSnapshots(to dir: URL) throws {
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    let appearances: [(String, NSAppearance.Name)] = [("claro", .aqua), ("oscuro", .darkAqua)]
    for (name, appearance) in appearances {
        let model = SettingsModel()
        model.reload()
        if ProcessInfo.processInfo.environment["CEIBO_SNAPSHOT_PERMISSIONS"] == "missing" { model.showAllPermissionsMissing() }
        let host = NSHostingView(rootView: SettingsView(model: model, height: 1120))
        // Borderless and far off-screen: it can become key and active (so controls render
        // like the real window) without flashing on the user's screen.
        let window = NSWindow(contentRect: NSRect(x: -20000, y: -20000, width: 540, height: 1120),
                              styleMask: [.borderless], backing: .buffered, defer: false)
        window.appearance = NSAppearance(named: appearance)
        window.contentView = host
        window.orderFrontRegardless()
        window.makeKey()
        NSApp.activate(ignoringOtherApps: true)
        RunLoop.current.run(until: Date().addingTimeInterval(0.4))
        host.layoutSubtreeIfNeeded()
        guard let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) else {
            throw SnapshotError(description: "could not create the bitmap for the \(name) snapshot")
        }
        host.cacheDisplay(in: host.bounds, to: rep)
        guard let png = rep.representation(using: .png, properties: [:]) else {
            throw SnapshotError(description: "could not encode the \(name) snapshot as PNG")
        }
        let file = dir.appendingPathComponent("macos-\(name).png")
        try png.write(to: file)
        guard FileManager.default.fileExists(atPath: file.path) else {
            throw SnapshotError(description: "\(file.path) is missing after writing")
        }
    }
}
