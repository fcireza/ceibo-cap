import AppKit
import AVFoundation
import CoreGraphics
import ScreenCaptureKit

@MainActor
extension RecApp {
    /// Left click toggles recording (repeating the last target); right click or ctrl-click opens the menu.
    @objc func statusClicked() {
        let e = NSApp.currentEvent
        if e?.type == .rightMouseUp || e?.modifierFlags.contains(.control) == true {
            item.menu = statusMenu
            item.button?.performClick(nil)
            item.menu = nil
        } else {
            toggleRecording()
        }
    }

    // MARK: Menu

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        if isRecording {
            showShortcut(add(menu, "Detener grabación  \(elapsed())", #selector(menuToggle)))
        } else {
            let scr = add(menu, "Grabar pantalla completa", #selector(menuStartScreen))
            showShortcut(scr)
            scr.state = Prefs.lastTarget == "screen" ? .on : .off
            let sub = NSMenu()
            let current = RecordingTarget(Prefs.lastTarget) ?? .screen
            let known = apps.map { (bundleId: $0.bundleIdentifier, name: $0.applicationName) }
            let entries = groupWindowsByApp(currentLiveWindows(), known: known, excluding: Bundle.main.bundleIdentifier)
            for app in entries {
                let mi = NSMenuItem(title: app.name, action: #selector(startApp(_:)), keyEquivalent: "")
                mi.target = self
                mi.representedObject = RecordingTarget.app(app.bundleId).string
                // Checked when the app or any of its windows is the target.
                mi.state = current.bundleId == app.bundleId ? .on : .off
                let wins = app.windows
                if wins.count > 1 {
                    // Several windows: the app item becomes a submenu ("Todas las ventanas" + one item per window title).
                    mi.action = nil
                    let windowMenu = NSMenu()
                    let all = NSMenuItem(title: "Todas las ventanas", action: #selector(startApp(_:)), keyEquivalent: "")
                    all.target = self
                    all.representedObject = RecordingTarget.app(app.bundleId).string
                    all.state = current == .app(app.bundleId) ? .on : .off
                    windowMenu.addItem(all)
                    windowMenu.addItem(.separator())
                    for w in wins {
                        let wi = NSMenuItem(title: w.title, action: #selector(startApp(_:)), keyEquivalent: "")
                        wi.target = self
                        let t = RecordingTarget.window(bundleId: app.bundleId, windowID: w.id)
                        wi.representedObject = t.string
                        wi.state = current == t ? .on : .off
                        windowMenu.addItem(wi)
                    }
                    mi.submenu = windowMenu
                }
                sub.addItem(mi)
            }
            let parent = NSMenuItem(title: "Grabar una app", action: nil, keyEquivalent: "")
            parent.submenu = sub
            parent.isEnabled = !entries.isEmpty
            menu.addItem(parent)
            menu.addItem(.separator())
            // Design 04 «macOS · faltan permisos»: read fresh on every open (cheap status calls, never a prompt), same rule
            // as Ajustes. Hiding never touches the stored options.
            let hiddenItems = hiddenMenuItems(
                screenRecording: CGPreflightScreenCaptureAccess(),
                microphone: microphoneAccess(AVCaptureDevice.authorizationStatus(for: .audio)))
            if !hiddenItems.contains(.systemAudio) {
                let sys = add(menu, "Audio del sistema", #selector(toggleSystem))
                sys.state = systemAudio ? .on : .off
            }
            if !hiddenItems.contains(.microphone) {
                let m = add(menu, "Micrófono", #selector(toggleMic))
                m.state = mic ? .on : .off
            }
        }
        menu.addItem(.separator())
        add(menu, "Abrir carpeta de grabaciones", #selector(openFolder))
        let look = NSMenuItem(title: "Apariencia", action: nil, keyEquivalent: "")
        let lookMenu = NSMenu()
        for a in Appearance.allCases {
            let mi = NSMenuItem(title: a.label, action: #selector(setAppearance(_:)), keyEquivalent: "")
            mi.target = self
            mi.representedObject = a.rawValue
            mi.image = NSImage(systemSymbolName: a.symbol, accessibilityDescription: a.label)
            mi.state = Prefs.appearance == a ? .on : .off
            lookMenu.addItem(mi)
        }
        look.submenu = lookMenu
        menu.addItem(look)
        add(menu, "Ajustes…", #selector(showSettings), key: ",")
        // Design 04: «Actualizar a X ●» right after «Ajustes…», only when Sparkle found a newer version, never while recording.
        if let version = updateNotice.menuVersion(running: Updates.currentVersion, isRecording: isRecording) {
            let up = add(menu, UpdateNotice.title(version), #selector(checkForUpdates))
            let styled = NSMutableAttributedString(string: UpdateNotice.title(version) + " ",
                                                   attributes: [.font: NSFont.menuFont(ofSize: 0)])
            styled.append(NSAttributedString(string: "●", attributes: [.font: NSFont.menuFont(ofSize: 0),
                                                                     .foregroundColor: Updates.dotColor]))
            up.attributedTitle = styled
            up.setAccessibilityLabel(UpdateNotice.accessibilityLabel(version))
        }
        let check = add(menu, "Buscar actualizaciones…", #selector(checkForUpdates))
        check.isEnabled = !isRecording
        menu.addItem(.separator())
        add(menu, "Salir", #selector(quit), key: "q")
        Task { await refreshSources() }
    }

    /// Shows the saved shortcut on the item. Read from Prefs each time the menu opens (menuNeedsUpdate), so it follows a save.
    /// The global hotkey is Carbon; both entry points go through `requestToggle`, which drops a second request within 0.4 s.
    @discardableResult
    func showShortcut(_ mi: NSMenuItem, _ shortcut: Shortcut = Prefs.shortcut) -> NSMenuItem {
        guard let key = shortcut.menuKeyEquivalent else { return mi }
        mi.keyEquivalent = key
        mi.keyEquivalentModifierMask = shortcut.menuModifierMask
        return mi
    }

    @discardableResult
    func add(_ menu: NSMenu, _ title: String, _ action: Selector, key: String = "") -> NSMenuItem {
        let mi = NSMenuItem(title: title, action: action, keyEquivalent: key)
        mi.target = self
        menu.addItem(mi)
        return mi
    }

    /// Menu-bar icon from the brand assets (Resources/MenuBar*.png, 18 pt, @2x included):
    /// idle = gray petals, recording = full color with the red dot, plus the running timer.
    func menuBarImage(_ name: String) -> NSImage? {
        guard let img = NSImage(named: name) else { return nil }
        img.size = NSSize(width: 18, height: 18)
        img.isTemplate = false
        return img
    }

    func setIcon(recording: Bool) {
        let button = item.button
        if recording {
            button?.image = menuBarImage("MenuBarRecording")
                ?? NSImage(systemSymbolName: "record.circle.fill", accessibilityDescription: "Ceibo Cap grabando")
            button?.image?.accessibilityDescription = "Ceibo Cap grabando"
            button?.contentTintColor = nil
            button?.title = " \(elapsed())"
        } else {
            button?.image = menuBarImage("MenuBarIdle")
                ?? NSImage(systemSymbolName: "record.circle", accessibilityDescription: "Ceibo Cap")
            button?.image?.accessibilityDescription = "Ceibo Cap"
            button?.contentTintColor = nil
            button?.title = ""
        }
    }

    func elapsed() -> String {
        let s = Int(Date().timeIntervalSince(startedAt ?? Date()))
        return String(format: "%02d:%02d", s / 60, s % 60)
    }

    // MARK: Actions

    @objc func toggleSystem() { systemAudio.toggle() }
    @objc func toggleMic() { mic.toggle() }
    @objc func quit() { NSApp.terminate(nil) }

    @objc func openFolder() {
        let dir = recordingsDirectory()
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        NSWorkspace.shared.open(dir)
    }
    @objc func showSettings() { settings.show() }

    @objc func menuToggle() { requestToggle(target: nil) }
    @objc func menuStartScreen() { requestToggle(target: "screen") }

    /// Sparkle's own UI: looks for a newer version, shows the notes and installs it.
    @objc func checkForUpdates() {
        Updates.controller?.checkForUpdates(nil)
    }

    @objc func setAppearance(_ sender: NSMenuItem) {
        guard let raw = sender.representedObject as? String, let a = Appearance(rawValue: raw) else { return }
        Prefs.appearance = a
        NSApp.appearance = a.nsAppearance
    }

    @objc func startApp(_ sender: NSMenuItem) {
        guard let target = sender.representedObject as? String else { return }
        begin(target: target)
    }
}
