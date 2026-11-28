import AppKit
import AVFoundation
import ScreenCaptureKit
import UserNotifications

/// Where recordings go: ~/Movies/Grabaciones (macOS Movies is the system Videos folder).
func recordingsDirectory() -> URL {
    let movies = FileManager.default.urls(for: .moviesDirectory, in: .userDomainMask)[0]
    return movies.appendingPathComponent("Grabaciones", isDirectory: true)
}

/// Quality presets. SCRecordingOutput has no bitrate knob, so video quality is
/// controlled through resolution, frame rate and codec; audio through sample rate and channels.
enum VideoResolution: Int, CaseIterable {
    case original = 0, p1080 = 1080, p720 = 720
    var label: String { self == .original ? "Original" : "\(rawValue)p" }
    var maxHeight: Int? { self == .original ? nil : rawValue }
}

enum VideoCodec: String, CaseIterable {
    case h264, hevc
    var label: String { self == .h264 ? "H.264 (compatible)" : "HEVC (archivos más chicos)" }
}

enum AudioQuality: String, CaseIterable {
    case high, medium, low
    var label: String {
        switch self {
        case .high: "Alta (48 kHz estéreo)"
        case .medium: "Media (24 kHz estéreo)"
        case .low: "Baja (16 kHz mono)"
        }
    }
    var sampleRate: Int { self == .high ? 48000 : self == .medium ? 24000 : 16000 }
    var channels: Int { self == .low ? 1 : 2 }
}

// MARK: preset-begin
/// One-tap bundles of the four fine settings. Alta equals the app defaults.
enum QualityPreset: CaseIterable {
    case small, normal, high
    var label: String {
        switch self {
        case .small: "Pequeña (720p, 15 fps, HEVC)"
        case .normal: "Normal (1080p, 30 fps)"
        case .high: "Alta (resolución original)"
        }
    }
    var resolution: VideoResolution { self == .small ? .p720 : self == .normal ? .p1080 : .original }
    var fps: Int { self == .small ? 15 : 30 }
    var codec: VideoCodec { self == .small ? .hevc : .h264 }
    var audio: AudioQuality { self == .small ? .medium : .high }

    /// The preset whose four values equal the given ones, or nil when customized.
    static func matching(resolution: VideoResolution, fps: Int, codec: VideoCodec, audio: AudioQuality) -> QualityPreset? {
        allCases.first { $0.resolution == resolution && $0.fps == fps && $0.codec == codec && $0.audio == audio }
    }
}
// MARK: preset-end

/// Persisted in UserDefaults. Defaults reproduce the previous fixed behavior.
enum Prefs {
    private static let d = UserDefaults.standard
    static var resolution: VideoResolution {
        get { VideoResolution(rawValue: d.object(forKey: "resolution") as? Int ?? 0) ?? .original }
        set { d.set(newValue.rawValue, forKey: "resolution") }
    }
    static var fps: Int {
        get { [15, 30, 60].contains(d.integer(forKey: "fps")) ? d.integer(forKey: "fps") : 30 }
        set { d.set(newValue, forKey: "fps") }
    }
    static var codec: VideoCodec {
        get { VideoCodec(rawValue: d.string(forKey: "codec") ?? "") ?? .h264 }
        set { d.set(newValue.rawValue, forKey: "codec") }
    }
    static var systemAudio: Bool {
        get { d.object(forKey: "systemAudio") as? Bool ?? true }
        set { d.set(newValue, forKey: "systemAudio") }
    }
    static var mic: Bool {
        get { d.object(forKey: "mic") as? Bool ?? false }
        set { d.set(newValue, forKey: "mic") }
    }
    /// "screen" or the bundle identifier of the last app chosen; one click repeats it.
    static var lastTarget: String {
        get { d.string(forKey: "lastTarget") ?? "screen" }
        set { d.set(newValue, forKey: "lastTarget") }
    }
    static var audio: AudioQuality {
        get { AudioQuality(rawValue: d.string(forKey: "audio") ?? "") ?? .high }
        set { d.set(newValue.rawValue, forKey: "audio") }
    }
}

/// Output pixel size: keep the aspect ratio, never upscale, always even numbers (encoder requirement).
func outputSize(width: CGFloat, height: CGFloat, maxHeight: Int?) -> (Int, Int) {
    var k: CGFloat = 1
    if let maxHeight, height > CGFloat(maxHeight) { k = CGFloat(maxHeight) / height }
    func even(_ v: CGFloat) -> Int { max(2, Int(v.rounded()) & ~1) }
    return (even(width * k), even(height * k))
}

final class Choice: NSObject {
    let apply: () -> Void
    init(_ apply: @escaping () -> Void) { self.apply = apply }
}

@MainActor
final class RecApp: NSObject, NSApplicationDelegate, NSMenuDelegate, SCStreamDelegate, SCRecordingOutputDelegate, UNUserNotificationCenterDelegate {
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    private var stream: SCStream?
    private var output: SCRecordingOutput?
    private var apps: [SCRunningApplication] = []
    private var display: SCDisplay?
    private var startedAt: Date?
    private var ticker: Timer?
    private var lastFile: URL?
    private var systemAudio: Bool { get { Prefs.systemAudio } set { Prefs.systemAudio = newValue } }
    private var mic: Bool { get { Prefs.mic } set { Prefs.mic = newValue } }
    private let statusMenu = NSMenu()
    private var busy = false

    var isRecording: Bool { stream != nil }

    func applicationDidFinishLaunching(_ notification: Notification) {
        statusMenu.delegate = self
        item.button?.target = self
        item.button?.action = #selector(statusClicked)
        item.button?.sendAction(on: [.leftMouseUp, .rightMouseUp])
        item.button?.toolTip = "Clic: grabar o detener · Clic derecho: opciones"
        setIcon(recording: false)
        UNUserNotificationCenter.current().delegate = self
        Task { await refreshSources() }
    }

    /// Left click toggles recording (repeating the last target); right click or ctrl-click opens the menu.
    @objc private func statusClicked() {
        let e = NSApp.currentEvent
        if e?.type == .rightMouseUp || e?.modifierFlags.contains(.control) == true {
            item.menu = statusMenu
            item.button?.performClick(nil)
            item.menu = nil
        } else if isRecording {
            stop()
        } else {
            Task {
                await refreshSources()
                if Prefs.lastTarget != "screen", let app = apps.first(where: { $0.bundleIdentifier == Prefs.lastTarget }) {
                    begin(filterFor(app: app), target: app.bundleIdentifier)
                } else {
                    startScreen()
                }
            }
        }
    }

    // MARK: Menu

    func menuNeedsUpdate(_ menu: NSMenu) {
        menu.removeAllItems()
        if isRecording {
            add(menu, "Detener grabación  \(elapsed())", #selector(stop))
        } else {
            let scr = add(menu, "Grabar pantalla completa", #selector(startScreen))
            scr.state = Prefs.lastTarget == "screen" ? .on : .off
            let sub = NSMenu()
            for app in apps {
                let mi = NSMenuItem(title: app.applicationName, action: #selector(startApp(_:)), keyEquivalent: "")
                mi.target = self
                mi.representedObject = app
                mi.state = Prefs.lastTarget == app.bundleIdentifier ? .on : .off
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
            menu.addItem(.separator())
            menu.addItem(settingsItem())
        }
        menu.addItem(.separator())
        if lastFile != nil { add(menu, "Mostrar última grabación", #selector(revealLast)) }
        add(menu, "Abrir carpeta de grabaciones", #selector(openFolder))
        add(menu, "Salir", #selector(quit))
        Task { await refreshSources() }
    }

    private func settingsItem() -> NSMenuItem {
        let root = NSMenuItem(title: "Ajustes", action: nil, keyEquivalent: "")
        let menu = NSMenu()
        let current = QualityPreset.matching(resolution: Prefs.resolution, fps: Prefs.fps, codec: Prefs.codec, audio: Prefs.audio)
        menu.addItem(radio("Calidad", QualityPreset.allCases.map { q in
            (q.label, current == q, {
                Prefs.resolution = q.resolution; Prefs.fps = q.fps; Prefs.codec = q.codec; Prefs.audio = q.audio
            })
        }))
        let advanced = NSMenuItem(title: current == nil ? "Avanzado (personalizado)" : "Avanzado", action: nil, keyEquivalent: "")
        let adv = NSMenu()
        advanced.submenu = adv
        menu.addItem(advanced)
        adv.addItem(radio("Resolución", VideoResolution.allCases.map { r in
            (r.label, Prefs.resolution == r, { Prefs.resolution = r })
        }))
        adv.addItem(radio("Fotogramas por segundo", [15, 30, 60].map { f in
            ("\(f) fps", Prefs.fps == f, { Prefs.fps = f })
        }))
        adv.addItem(radio("Códec de video", VideoCodec.allCases.map { c in
            (c.label, Prefs.codec == c, { Prefs.codec = c })
        }))
        adv.addItem(.separator())
        adv.addItem(radio("Calidad de audio", AudioQuality.allCases.map { a in
            (a.label, Prefs.audio == a, { Prefs.audio = a })
        }))
        root.submenu = menu
        return root
    }

    private func radio(_ title: String, _ options: [(String, Bool, () -> Void)]) -> NSMenuItem {
        let parent = NSMenuItem(title: title, action: nil, keyEquivalent: "")
        let sub = NSMenu()
        for (label, selected, apply) in options {
            let mi = NSMenuItem(title: label, action: #selector(pick(_:)), keyEquivalent: "")
            mi.target = self
            mi.representedObject = Choice(apply)
            mi.state = selected ? .on : .off
            sub.addItem(mi)
        }
        parent.submenu = sub
        return parent
    }

    @objc private func pick(_ sender: NSMenuItem) { (sender.representedObject as? Choice)?.apply() }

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
        begin(SCContentFilter(display: display, excludingApplications: [], exceptingWindows: []), target: "screen")
    }

    private func filterFor(app: SCRunningApplication) -> SCContentFilter {
        SCContentFilter(display: display!, including: [app], exceptingWindows: [])
    }

    @objc private func startApp(_ sender: NSMenuItem) {
        guard let app = sender.representedObject as? SCRunningApplication, let display else { return }
        begin(filterFor(app: app), target: app.bundleIdentifier)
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

    private func begin(_ filter: SCContentFilter, target: String) {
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
                let (w, h) = outputSize(width: filter.contentRect.width * scale,
                                        height: filter.contentRect.height * scale,
                                        maxHeight: Prefs.resolution.maxHeight)
                cfg.width = w
                cfg.height = h
                cfg.minimumFrameInterval = CMTime(value: 1, timescale: CMTimeScale(Prefs.fps))
                cfg.sampleRate = Prefs.audio.sampleRate
                cfg.channelCount = Prefs.audio.channels
                cfg.showsCursor = true
                cfg.capturesAudio = systemAudio
                cfg.excludesCurrentProcessAudio = true
                cfg.captureMicrophone = mic

                let rc = SCRecordingOutputConfiguration()
                rc.outputURL = url
                rc.outputFileType = .mp4
                rc.videoCodecType = Prefs.codec == .hevc && rc.availableVideoCodecTypes.contains(.hevc) ? .hevc : .h264
                let out = SCRecordingOutput(configuration: rc, delegate: self)

                let s = SCStream(filter: filter, configuration: cfg, delegate: self)
                try s.addRecordingOutput(out)
                try await s.startCapture()
                Prefs.lastTarget = target
                _ = try? await UNUserNotificationCenter.current().requestAuthorization(options: [.alert])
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

    nonisolated func recordingOutputDidFinishRecording(_ recordingOutput: SCRecordingOutput) {
        Task { @MainActor in if let url = self.lastFile { self.notifySaved(url) } }
    }

    nonisolated func recordingOutput(_ recordingOutput: SCRecordingOutput, didFailWithError error: Error) {
        Task { @MainActor in self.alert("Falló la grabación: \(error.localizedDescription)") }
    }

    private func notifySaved(_ url: URL) {
        let bytes = (try? FileManager.default.attributesOfItem(atPath: url.path)[.size] as? Int64) ?? 0
        let size = ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file)
        let c = UNMutableNotificationContent()
        c.title = "Grabación guardada"
        c.body = "\(url.lastPathComponent) · \(size). Clic para mostrarla."
        c.userInfo = ["path": url.path]
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: UUID().uuidString, content: c, trigger: nil))
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, willPresent notification: UNNotification,
                                            withCompletionHandler completionHandler: @escaping (UNNotificationPresentationOptions) -> Void) {
        completionHandler([.banner])
    }

    nonisolated func userNotificationCenter(_ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse,
                                            withCompletionHandler completionHandler: @escaping () -> Void) {
        if let path = response.notification.request.content.userInfo["path"] as? String {
            Task { @MainActor in NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: path)]) }
        }
        completionHandler()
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
