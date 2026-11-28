import AppKit
import SwiftUI

/// Design review aid: `ceibo --snapshot <dir>` renders the real Settings view to PNG files
/// (light and dark) and exits, without opening any window on screen or asking for permissions.
@MainActor
func renderSettingsSnapshots(to dir: URL) throws {
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    let appearances: [(String, NSAppearance.Name)] = [("claro", .aqua), ("oscuro", .darkAqua)]
    for (name, appearance) in appearances {
        let model = SettingsModel()
        model.reload()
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
        guard let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) else { continue }
        host.cacheDisplay(in: host.bounds, to: rep)
        guard let png = rep.representation(using: .png, properties: [:]) else { continue }
        try png.write(to: dir.appendingPathComponent("macos-\(name).png"))
    }
}
