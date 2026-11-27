import AppKit
import AVFoundation
import ScreenCaptureKit

/// Where recordings go: ~/Movies/Grabaciones (macOS Movies is the system Videos folder).
func recordingsDirectory() -> URL {
    let movies = FileManager.default.urls(for: .moviesDirectory, in: .userDomainMask)[0]
    return movies.appendingPathComponent("Grabaciones", isDirectory: true)
}

@MainActor
final class RecApp: NSObject, NSApplicationDelegate, NSMenuDelegate, SCStreamDelegate, SCRecordingOutputDelegate {
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    private var stream: SCStream?
    private var output: SCRecordingOutput?
    private var apps: [SCRunningApplication] = []
    private var display: SCDisplay?
    private var startedAt: Date?
    private var ticker: Timer?
    private var lastFile: URL?
    private var systemAudio = true
    private var mic = false
    private var busy = false

    var isRecording: Bool { stream != nil }

    func applicationDidFinishLaunching(_ notification: Notification) {
        let menu = NSMenu()
        menu.delegate = self
        item.menu = menu
        setIcon(recording: false)
        Task { await refreshSources() }
    }

    // MARK: Menu

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        if isRecording {
            add(menu, "Detener grabación  \(elapsed())", #selector(stop))
        } else {
            add(menu, "Grabar pantalla completa", #selector(startScreen))
            let sub = NSMenu()
            for app in apps {
                let mi = NSMenuItem(title: app.applicationName, action: #selector(startApp(_:)), keyEquivalent: "")
                mi.target = self
                mi.representedObject = app
                sub.addItem(mi)
            }
            let parent = NSMenuItem(title: "Grabar una app", action: nil, keyEquivalent: "")
            parent.submenu = sub
            parent.isEnabled = !apps.isEmpty
            menu.addItem(parent)
            menu.addItem(.separator())
            let sys = add(menu, "Audio del sistema", #selector(toggleSystem))
            sys.state = systemAudio ? .on : .off
            let m = add(menu, "Micrófono", #selector(toggleMic))
            m.state = mic ? .on : .off
        }
        menu.addItem(.separator())
        if lastFile != nil { add(menu, "Mostrar última grabación", #selector(revealLast)) }
        add(menu, "Abrir carpeta de grabaciones", #selector(openFolder))
        add(menu, "Salir", #selector(quit))
        Task { await refreshSources() }
    }

    @discardableResult
    private func add(_ menu: NSMenu, _ title: String, _ action: Selector) -> NSMenuItem {
        let mi = NSMenuItem(title: title, action: action, keyEquivalent: "")
        mi.target = self
        menu.addItem(mi)
        return mi
    }

    /// Idle: inverted badge (solid rounded block with a knocked-out dot) so it stands out
    /// in the menu bar. Recording: red filled dot plus the running timer.
    private func setIcon(recording: Bool) {
        let button = item.button
        if recording {
            let img = NSImage(systemSymbolName: "record.circle.fill", accessibilityDescription: "Rec grabando")
            img?.isTemplate = false
            button?.image = img
            button?.contentTintColor = .systemRed
            button?.title = " \(elapsed())"
        } else {
            let img = NSImage(size: NSSize(width: 24, height: 16), flipped: false) { rect in
                NSColor.black.setFill()
                NSBezierPath(roundedRect: rect, xRadius: 5, yRadius: 5).fill()
                let dot = NSRect(x: rect.midX - 4, y: rect.midY - 4, width: 8, height: 8)
                NSGraphicsContext.current?.compositingOperation = .destinationOut
                NSBezierPath(ovalIn: dot).fill()
                return true
            }
            img.isTemplate = true
            img.accessibilityDescription = "Rec"
            button?.image = img
            button?.contentTintColor = nil
            button?.title = ""
        }
    }

    private func elapsed() -> String {
        let s = Int(Date().timeIntervalSince(startedAt ?? Date()))
        return String(format: "%02d:%02d", s / 60, s % 60)
    }

    // MARK: Actions

    @objc private func toggleSystem() { systemAudio.toggle() }
    @objc private func toggleMic() { mic.toggle() }
    @objc private func quit() { NSApp.terminate(nil) }
    @objc private func openFolder() {
        let dir = recordingsDirectory()
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        NSWorkspace.shared.open(dir)
    }
    @objc private func revealLast() {
        if let f = lastFile { NSWorkspace.shared.activateFileViewerSelecting([f]) }
    }

    @objc private func startScreen() {
        guard let display else { return alert("No se pudo leer la pantalla. ¿Diste el permiso de Grabación de pantalla?") }
        begin(SCContentFilter(display: display, excludingApplications: [], exceptingWindows: []))
    }

    @objc private func startApp(_ sender: NSMenuItem) {
        guard let app = sender.representedObject as? SCRunningApplication, let display else { return }
        begin(SCContentFilter(display: display, including: [app], exceptingWindows: []))
    }

    @objc private func stop() {
        guard let stream, !busy else { return }
        busy = true
        Task {
            try? await stream.stopCapture()
            self.stream = nil
            self.output = nil
            self.ticker?.invalidate()
            self.setIcon(recording: false)
            self.busy = false
        }
    }

    // MARK: Capture

    private func refreshSources() async {
        guard let content = try? await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true) else { return }
        display = content.displays.first
        let me = Bundle.main.bundleIdentifier
        var seen = Set<String>()
        apps = content.applications
            .filter { !$0.applicationName.isEmpty && $0.bundleIdentifier != me && seen.insert($0.bundleIdentifier).inserted }
            .sorted { $0.applicationName.localizedCaseInsensitiveCompare($1.applicationName) == .orderedAscending }
    }

    private func begin(_ filter: SCContentFilter) {
        guard !isRecording, !busy else { return }
        busy = true
        Task {
            defer { busy = false }
            do {
                if mic { _ = await AVCaptureDevice.requestAccess(for: .audio) }
                let dir = recordingsDirectory()
                try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
                let f = DateFormatter(); f.dateFormat = "yyyy-MM-dd_HH-mm-ss"
                let url = dir.appendingPathComponent("rec-\(f.string(from: Date())).mp4")

                let cfg = SCStreamConfiguration()
                let scale = CGFloat(filter.pointPixelScale)
                cfg.width = max(2, Int(filter.contentRect.width * scale) & ~1)
                cfg.height = max(2, Int(filter.contentRect.height * scale) & ~1)
                cfg.minimumFrameInterval = CMTime(value: 1, timescale: 30)
                cfg.showsCursor = true
                cfg.capturesAudio = systemAudio
                cfg.excludesCurrentProcessAudio = true
                cfg.captureMicrophone = mic

                let rc = SCRecordingOutputConfiguration()
                rc.outputURL = url
                rc.outputFileType = .mp4
                rc.videoCodecType = .h264
                let out = SCRecordingOutput(configuration: rc, delegate: self)

                let s = SCStream(filter: filter, configuration: cfg, delegate: self)
                try s.addRecordingOutput(out)
                try await s.startCapture()
                stream = s; output = out; lastFile = url; startedAt = Date()
                setIcon(recording: true)
                ticker = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
                    MainActor.assumeIsolated { self?.setIcon(recording: true) }
                }
            } catch {
                alert("No se pudo iniciar la grabación:\n\(error.localizedDescription)\n\nRevisá Ajustes del Sistema → Privacidad y seguridad → Grabación de pantalla.")
            }
        }
    }

    nonisolated func stream(_ stream: SCStream, didStopWithError error: Error) {
        Task { @MainActor in
            self.stream = nil; self.output = nil
            self.ticker?.invalidate(); self.setIcon(recording: false)
            self.alert("La grabación se detuvo: \(error.localizedDescription)")
        }
    }

    private func alert(_ text: String) {
        let a = NSAlert(); a.messageText = "Rec"; a.informativeText = text
        NSApp.activate(ignoringOtherApps: true)
        a.runModal()
    }
}

let app = NSApplication.shared
let delegate = MainActor.assumeIsolated { RecApp() }
app.delegate = delegate
app.setActivationPolicy(.accessory)
app.run()
