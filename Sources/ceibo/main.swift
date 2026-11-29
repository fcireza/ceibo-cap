import AppKit
import AVFoundation
import Carbon.HIToolbox
import ScreenCaptureKit
import UserNotifications

/// Where recordings go: ~/Movies/Grabaciones (macOS Movies is the system Videos folder).
func defaultRecordingsDirectory() -> URL {
    let movies = FileManager.default.urls(for: .moviesDirectory, in: .userDomainMask)[0]
    return movies.appendingPathComponent("Grabaciones", isDirectory: true)
}

/// Picks the folder recordings are written to.
enum RecordingsFolder {
    struct Resolution: Equatable {
        let url: URL
        /// True when a custom folder was chosen but is unusable, so the default one is used instead.
        let fellBack: Bool
    }

    /// The custom folder when it is (or can be created as) a writable directory; otherwise the default one.
    static func resolve(custom: String, default defaultURL: URL, fileManager: FileManager = .default) -> Resolution {
        guard !custom.isEmpty else { return Resolution(url: defaultURL, fellBack: false) }
        let url = URL(fileURLWithPath: custom, isDirectory: true)
        var isDir: ObjCBool = false
        if !fileManager.fileExists(atPath: url.path, isDirectory: &isDir) {
            try? fileManager.createDirectory(at: url, withIntermediateDirectories: true)
        }
        if fileManager.fileExists(atPath: url.path, isDirectory: &isDir), isDir.boolValue, fileManager.isWritableFile(atPath: url.path) {
            return Resolution(url: url, fellBack: false)
        }
        return Resolution(url: defaultURL, fellBack: true)
    }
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
    var shortLabel: String { self == .high ? "alto" : self == .medium ? "medio" : "bajo" }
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

    /// Settings caption built from the preset's real values, so it cannot drift from them.
    var hint: String {
        let values = ["\(resolution == .original ? "Resolución original" : resolution.label)", "\(fps) fps",
                      codec == .hevc ? "HEVC" : "H.264", "audio \(audio.shortLabel)"].joined(separator: " · ")
        switch self {
        case .small: return "\(values). El más liviano."
        case .normal: return "\(values). Equilibrado."
        case .high: return "\(values). En una grabación medida en esta Mac salió ≈10 GB por hora; no es una garantía."
        }
    }

    /// The preset whose four values equal the given ones, or nil when customized.
    static func matching(resolution: VideoResolution, fps: Int, codec: VideoCodec, audio: AudioQuality) -> QualityPreset? {
        allCases.first { $0.resolution == resolution && $0.fps == fps && $0.codec == codec && $0.audio == audio }
    }
}
// MARK: preset-end

/// Persisted in UserDefaults. Defaults reproduce the previous fixed behavior.
/// Window and menu appearance chosen by the user; `.auto` follows the system.
enum Appearance: String, CaseIterable {
    case light, auto, dark

    var label: String { self == .light ? "Claro" : self == .auto ? "Auto" : "Oscuro" }
    var symbol: String { self == .light ? "sun.max" : self == .auto ? "circle.lefthalf.filled" : "moon" }
    var nsAppearance: NSAppearance? {
        self == .light ? NSAppearance(named: .aqua) : self == .dark ? NSAppearance(named: .darkAqua) : nil
    }
}

enum Prefs {
    private static let d = UserDefaults.standard
    /// Update by itself. Off: the app looks for a newer version when it opens and announces it.
    /// Installing by itself does not exist yet: today, on or off, it only announces.
    static var autoUpdate: Bool {
        get { d.object(forKey: "autoUpdate") as? Bool ?? false }
        set { d.set(newValue, forKey: "autoUpdate") }
    }
    /// Last newer version already announced, so the notice is not repeated.
    static var notifiedVersion: String {
        get { d.string(forKey: "notifiedVersion") ?? "" }
        set { d.set(newValue, forKey: "notifiedVersion") }
    }
    static var appearance: Appearance {
        get { Appearance(rawValue: d.string(forKey: "appearance") ?? "") ?? .auto }
        set { d.set(newValue.rawValue, forKey: "appearance") }
    }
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
    /// Empty = default folder (~/Movies/Grabaciones).
    static var recordingsPath: String {
        get { d.string(forKey: "recordingsPath") ?? "" }
        set { d.set(newValue, forKey: "recordingsPath") }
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
    static var notifySaved: Bool {
        get { d.object(forKey: "notifySaved") as? Bool ?? true }
        set { d.set(newValue, forKey: "notifySaved") }
    }
    static var notifyStart: Bool {
        get { d.object(forKey: "notifyStart") as? Bool ?? false }
        set { d.set(newValue, forKey: "notifyStart") }
    }
    static var notifyDisk: Bool {
        get { d.object(forKey: "notifyDisk") as? Bool ?? true }
        set { d.set(newValue, forKey: "notifyDisk") }
    }
    static var notifyBig: Bool {
        get { d.object(forKey: "notifyBig") as? Bool ?? true }
        set { d.set(newValue, forKey: "notifyBig") }
    }
    static var notifyBigGB: Int {
        get { [2, 5, 10].contains(d.integer(forKey: "notifyBigGB")) ? d.integer(forKey: "notifyBigGB") : 5 }
        set { d.set(newValue, forKey: "notifyBigGB") }
    }
    static var launchAtLogin: Bool {
        get { d.object(forKey: "launchAtLogin") as? Bool ?? false }
        set { d.set(newValue, forKey: "launchAtLogin") }
    }
}

/// Output pixel size: keep the aspect ratio, never upscale, always even numbers (encoder requirement).
func outputSize(width: CGFloat, height: CGFloat, maxHeight: Int?) -> (Int, Int) {
    var k: CGFloat = 1
    if let maxHeight, height > CGFloat(maxHeight) { k = CGFloat(maxHeight) / height }
    func even(_ v: CGFloat) -> Int { max(2, Int(v.rounded()) & ~1) }
    return (even(width * k), even(height * k))
}

@MainActor
final class RecApp: NSObject, NSApplicationDelegate, NSMenuDelegate, SCStreamDelegate, SCRecordingOutputDelegate, UNUserNotificationCenterDelegate {
    private let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    private var stream: SCStream?
    private var output: SCRecordingOutput?
    private var apps: [SCRunningApplication] = []
    private var windows: [SCWindow] = []
    private let settings = SettingsWindow()
    private var recordingFinished = false
    private var finishWaiter: (() -> Void)?
    private var display: SCDisplay?
    private var startedAt: Date?
    private var ticker: Timer?
    private var lastFile: URL?
    private var monitor: Timer?
    private var warnedDisk = false
    private var warnedBig = false
    private var hotKey: EventHotKeyRef?
    private var systemAudio: Bool { get { Prefs.systemAudio } set { Prefs.systemAudio = newValue } }
    private var mic: Bool { get { Prefs.mic } set { Prefs.mic = newValue } }
    private let statusMenu = NSMenu()
    private var busy = false
    private var warnedFolderFallback = false

    var isRecording: Bool { stream != nil }

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.appearance = Prefs.appearance.nsAppearance
        scheduleUpdateChecks()
        statusMenu.delegate = self
        item.button?.target = self
        item.button?.action = #selector(statusClicked)
        item.button?.sendAction(on: [.leftMouseUp, .rightMouseUp])
        item.button?.toolTip = "Clic: grabar o detener · Clic derecho: opciones"
        setIcon(recording: false)
        let center = UNUserNotificationCenter.current()
        center.delegate = self
        let openSettings = UNNotificationAction(identifier: NoticeCategory.openSettingsAction, title: "Abrir Ajustes del Sistema", options: [.foreground])
        center.setNotificationCategories([UNNotificationCategory(identifier: NoticeCategory.missingPermission, actions: [openSettings], intentIdentifiers: [])])
        Task {
            _ = try? await center.requestAuthorization(options: [.alert])
            await refreshSources()
        }
        registerHotKey()
    }

    func applicationWillTerminate(_ notification: Notification) {
        if let hotKey { UnregisterEventHotKey(hotKey) }
        // Automatic updates: install a staged dmg when the app quits, without reopening it.
        if let dmg = stagedUpdate {
            stagedUpdate = nil
            _ = Updates.applyOnExit(dmg: dmg, relaunch: false)
        }
    }

    /// Global ⌥⌘R via Carbon (no Accessibility permission). Acts like a left click on the status item.
    private func registerHotKey() {
        var spec = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        let handler: EventHandlerUPP = { _, _, userData in
            guard let userData else { return noErr }
            let me = Unmanaged<RecApp>.fromOpaque(userData).takeUnretainedValue()
            MainActor.assumeIsolated { me.toggleRecording() }
            return noErr
        }
        InstallEventHandler(GetApplicationEventTarget(), handler, 1, &spec, Unmanaged.passUnretained(self).toOpaque(), nil)
        let id = EventHotKeyID(signature: OSType(0x72656321), id: 1)
        let status = RegisterEventHotKey(UInt32(kVK_ANSI_R), UInt32(cmdKey | optionKey), id, GetApplicationEventTarget(), 0, &hotKey)
        if status != noErr { NSLog("ceibo: no se pudo registrar el atajo ⌥⌘R (OSStatus \(status))") }
    }

    /// Starts with the last target, or stops when recording.
    func toggleRecording() {
        if isRecording { stop() } else { begin(target: Prefs.lastTarget) }
    }

    /// Left click toggles recording (repeating the last target); right click or ctrl-click opens the menu.
    @objc private func statusClicked() {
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
        if !isRecording, let r = availableUpdate { addUpdateItem(menu, r) }
        menu.addItem(.separator())
        add(menu, "Salir", #selector(quit), key: "q")
        Task { await refreshSources() }
    }

    @discardableResult
    private func add(_ menu: NSMenu, _ title: String, _ action: Selector, key: String = "") -> NSMenuItem {
        let mi = NSMenuItem(title: title, action: action, keyEquivalent: key)
        mi.target = self
        menu.addItem(mi)
        return mi
    }

    /// Menu-bar icon from the brand assets (Resources/MenuBar*.png, 18 pt, @2x included):
    /// idle = gray petals, recording = full color with the red dot, plus the running timer.
    private func menuBarImage(_ name: String) -> NSImage? {
        guard let img = NSImage(named: name) else { return nil }
        img.size = NSSize(width: 18, height: 18)
        img.isTemplate = false
        return img
    }

    private func setIcon(recording: Bool) {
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

    private func elapsed() -> String {
        let s = Int(Date().timeIntervalSince(startedAt ?? Date()))
        return String(format: "%02d:%02d", s / 60, s % 60)
    }

    // MARK: Actions

    @objc private func toggleSystem() { systemAudio.toggle() }
    @objc private func toggleMic() { mic.toggle() }
    @objc private func quit() { NSApp.terminate(nil) }

    /// While recording, stop the stream first so the file is finalized and the saved notification fires.
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard let stream else { return .terminateNow }
        Task {
            try? await stream.stopCapture()
            await waitForRecordingFinish()
            NSApp.reply(toApplicationShouldTerminate: true)
        }
        return .terminateLater
    }

    /// Waits for the recording output's finish callback, giving up after 3 seconds.
    private func waitForRecordingFinish() async {
        guard !recordingFinished else { return }
        await withCheckedContinuation { cont in
            finishWaiter = { [weak self] in
                self?.finishWaiter = nil
                cont.resume()
            }
            Task {
                try? await Task.sleep(for: .seconds(3))
                self.finishWaiter?()
            }
        }
    }

    /// The usable recordings folder; tells the user once per launch when the chosen one is unavailable.
    private func recordingsDirectory() -> URL {
        let r = RecordingsFolder.resolve(custom: Prefs.recordingsPath, default: defaultRecordingsDirectory())
        if r.fellBack, !warnedFolderFallback {
            warnedFolderFallback = true
            post("Carpeta no disponible", body: "La carpeta elegida no está disponible; se usa ~/Movies/Grabaciones.")
        }
        return r.url
    }

    @objc private func openFolder() {
        let dir = recordingsDirectory()
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        NSWorkspace.shared.open(dir)
    }
    @objc private func showSettings() { settings.show(availableUpdate: availableUpdate) }

    @objc private func startScreen() { begin(target: "screen") }

    /// Automatic updates: download and verify now, install when the app quits.
    private func stageUpdate(_ r: Updates.Release) {
        Task.detached {
            if case .success(let dmg) = Updates.downloadAndVerify(version: r.version) {
                await MainActor.run {
                    self.stagedUpdate = dmg
                    self.post("Ceibo Cap", body: "La versión \(r.version) se instalará al cerrar la app.")
                }
            }
        }
    }

    /// Newer version found at launch or by the daily check; the menu and Settings read it.
    private(set) var availableUpdate: Updates.Release?

    /// "Actualizar a X" with an orange dot next to it; only added when a newer version is known.
    private func addUpdateItem(_ menu: NSMenu, _ r: Updates.Release) {
        let mi = add(menu, "Actualizar a \(r.version)", #selector(openDownload))
        let dot = NSImage(size: NSSize(width: 9, height: 9), flipped: false) { rect in
            NSColor(srgbRed: 0.94, green: 0.54, blue: 0.11, alpha: 1).setFill()
            NSBezierPath(ovalIn: rect).fill()
            return true
        }
        let attachment = NSTextAttachment()
        attachment.image = dot
        attachment.bounds = CGRect(x: 0, y: -0.5, width: 9, height: 9)
        let title = NSMutableAttributedString(string: "Actualizar a \(r.version)  ")
        title.append(NSAttributedString(attachment: attachment))
        mi.attributedTitle = title
    }

    /// Downloaded and verified dmg waiting to be installed when the app quits (automatic updates).
    private var stagedUpdate: String?

    /// "Actualizar a X": downloads, verifies, installs and reopens the app. If anything fails it says why
    /// and opens the download page instead.
    @objc private func openDownload() {
        guard let r = availableUpdate else { return }
        if isRecording {
            post("Ceibo Cap", body: "Terminá la grabación antes de actualizar.")
            return
        }
        post("Ceibo Cap", body: "Descargando la versión \(r.version)…")
        Task.detached {
            let result = Updates.downloadAndVerify(version: r.version)
            await MainActor.run {
                switch result {
                case .success(let dmg):
                    if let failure = Updates.applyOnExit(dmg: dmg, relaunch: true) {
                        self.updateFailed(failure, page: r.url)
                    } else {
                        self.stagedUpdate = nil
                        self.post("Ceibo Cap", body: "Instalando; la app se reinicia sola.")
                        NSApp.terminate(nil)
                    }
                case .failure(let failure):
                    self.updateFailed(failure, page: r.url)
                }
            }
        }
    }

    private func updateFailed(_ failure: Updates.Failure, page: String) {
        post("Ceibo Cap", body: "No se pudo actualizar: \(failure).")
        if let url = URL(string: page) { NSWorkspace.shared.open(url) }
    }

    /// When the app opens and once a day: looks for a newer version, remembers it, and announces
    /// each new version a single time. With automatic updates on, it also stages the download.
    private func scheduleUpdateChecks() {
        Task.detached {
            try? await Task.sleep(for: .seconds(10))
            while !Task.isCancelled {
                let latest = Updates.fetchLatest()
                await MainActor.run {
                    let current = Updates.currentVersion
                    guard let r = latest, Updates.isNewer(current: current, latest: r.version) else {
                        self.availableUpdate = nil
                        return
                    }
                    self.availableUpdate = r
                    if Prefs.notifiedVersion != r.version {
                        Prefs.notifiedVersion = r.version
                        self.post("Ceibo Cap", body: "Hay una versión nueva: \(r.version) (instalada: \(current)). Usá «Actualizar a \(r.version)» en el menú.")
                    }
                    if Prefs.autoUpdate, self.stagedUpdate == nil, !self.isRecording, Updates.installablePath != nil {
                        self.stageUpdate(r)
                    }
                }
                try? await Task.sleep(for: .seconds(24 * 60 * 60))
            }
        }
    }

    @objc private func setAppearance(_ sender: NSMenuItem) {
        guard let raw = sender.representedObject as? String, let a = Appearance(rawValue: raw) else { return }
        Prefs.appearance = a
        NSApp.appearance = a.nsAppearance
    }

    @objc private func startApp(_ sender: NSMenuItem) {
        guard let app = sender.representedObject as? SCRunningApplication else { return }
        begin(target: app.bundleIdentifier)
    }

    @objc private func stop() {
        guard let stream, !busy else { return }
        busy = true
        Task {
            try? await stream.stopCapture()
            self.stream = nil
            self.output = nil
            self.ticker?.invalidate()
            self.monitor?.invalidate()
            self.setIcon(recording: false)
            self.busy = false
        }
    }

    // MARK: Capture

    private func refreshSources() async {
        guard let content = try? await SCShareableContent.excludingDesktopWindows(true, onScreenWindowsOnly: true) else { return }
        display = content.displays.first
        windows = content.windows
        let me = Bundle.main.bundleIdentifier
        var seen = Set<String>()
        apps = content.applications
            .filter { !$0.applicationName.isEmpty && $0.bundleIdentifier != me && seen.insert($0.bundleIdentifier).inserted }
            .sorted { $0.applicationName.localizedCaseInsensitiveCompare($1.applicationName) == .orderedAscending }
    }

    /// Display filter that leaves the settings window out of the recording.
    private func makeFilter(display: SCDisplay, app: SCRunningApplication?) -> SCContentFilter {
        let mine = windows.filter { Int($0.windowID) == settings.windowNumber }
        if let app { return SCContentFilter(display: display, including: [app], exceptingWindows: mine) }
        return SCContentFilter(display: display, excludingWindows: mine)
    }

    /// Starts recording "screen" or the app with this bundle id (falls back to the screen if it is gone).
    private func begin(target: String) {
        guard !isRecording, !busy else { return }
        busy = true
        Task {
            defer { busy = false }
            do {
                await refreshSources()
                guard let display else { return notifyMissingPermission() }
                let app = target == "screen" ? nil : apps.first { $0.bundleIdentifier == target }
                let filter = makeFilter(display: display, app: app)
                if mic { _ = await AVCaptureDevice.requestAccess(for: .audio) }
                let dir = recordingsDirectory()
                try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
                let f = DateFormatter(); f.dateFormat = "yyyy-MM-dd_HH-mm-ss"
                let url = dir.appendingPathComponent("ceibo-\(f.string(from: Date())).mp4")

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
                Prefs.lastTarget = app?.bundleIdentifier ?? "screen"
                stream = s; output = out; lastFile = url; recordingFinished = false; startedAt = Date()
                warnedDisk = false; warnedBig = false
                setIcon(recording: true)
                if Prefs.notifyStart { post("Grabando", body: app.map { "App: \($0.applicationName)" } ?? "Pantalla completa") }
                monitor = Timer.scheduledTimer(withTimeInterval: 30, repeats: true) { [weak self] _ in
                    MainActor.assumeIsolated { self?.checkLimits() }
                }
                ticker = Timer.scheduledTimer(withTimeInterval: 1, repeats: true) { [weak self] _ in
                    MainActor.assumeIsolated { self?.setIcon(recording: true) }
                }
            } catch {
                if (error as? SCStreamError)?.code == .userDeclined { return notifyMissingPermission() }
                alert("No se pudo iniciar la grabación:\n\(error.localizedDescription)\n\nRevisá Ajustes del Sistema → Privacidad y seguridad → Grabación de pantalla.")
            }
        }
    }

    nonisolated func recordingOutputDidFinishRecording(_ recordingOutput: SCRecordingOutput) {
        Task { @MainActor in 
            if let url = self.lastFile, Prefs.notifySaved { self.notifySaved(url) }
            self.recordingFinished = true
            self.finishWaiter?()
        }
    }

    nonisolated func recordingOutput(_ recordingOutput: SCRecordingOutput, didFailWithError error: Error) {
        Task { @MainActor in self.alert("Falló la grabación: \(error.localizedDescription)") }
    }

    private func post(_ title: String, body: String, category: String? = nil, userInfo: [String: Any] = [:]) {
        let c = UNMutableNotificationContent()
        c.title = title
        c.body = body
        c.userInfo = userInfo
        if let category { c.categoryIdentifier = category }
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: UUID().uuidString, content: c, trigger: nil))
    }

    private func notifyMissingPermission() {
        post("Falta un permiso", body: "Ceibo Cap necesita el permiso de Grabación de pantalla.", category: NoticeCategory.missingPermission)
    }

    /// Runs every 30 s while recording: low disk space and oversized file warnings, once each per recording.
    private func checkLimits() {
        let free = try? recordingsDirectory().resourceValues(forKeys: [.volumeAvailableCapacityForImportantUsageKey]).volumeAvailableCapacityForImportantUsage
        if Prefs.notifyDisk, let free, shouldWarnLowDisk(freeBytes: free, thresholdBytes: lowDiskThresholdBytes, alreadyWarned: warnedDisk) {
            warnedDisk = true
            post("Poco espacio en disco", body: "Quedan \(ByteCountFormatter.string(fromByteCount: free, countStyle: .file)) libres.")
        }
        guard Prefs.notifyBig, let url = lastFile,
              let bytes = try? FileManager.default.attributesOfItem(atPath: url.path)[.size] as? Int64,
              shouldWarnBigFile(bytes: bytes, limitGB: Prefs.notifyBigGB, alreadyWarned: warnedBig) else { return }
        warnedBig = true
        post("Archivo muy grande", body: "La grabación pesa \(ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file)).")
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
        if response.actionIdentifier == NoticeCategory.openSettingsAction, let url = URL(string: NoticeCategory.screenCaptureSettingsURL) {
            Task { @MainActor in NSWorkspace.shared.open(url) }
        } else if let path = response.notification.request.content.userInfo["path"] as? String {
            Task { @MainActor in NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: path)]) }
        }
        completionHandler()
    }

    nonisolated func stream(_ stream: SCStream, didStopWithError error: Error) {
        Task { @MainActor in
            self.stream = nil; self.output = nil
            self.ticker?.invalidate(); self.monitor?.invalidate(); self.setIcon(recording: false)
            self.alert("La grabación se detuvo: \(error.localizedDescription)")
        }
    }

    private func alert(_ text: String) {
        let a = NSAlert(); a.messageText = "Ceibo Cap"; a.informativeText = text
        NSApp.activate(ignoringOtherApps: true)
        a.runModal()
    }
}

let app = NSApplication.shared
if let dir = snapshotDirectory(arguments: CommandLine.arguments) {
    do {
        try MainActor.assumeIsolated { try renderSettingsSnapshots(to: dir) }
        exit(0)
    } catch {
        FileHandle.standardError.write(Data("snapshot failed: \(error)\n".utf8))
        exit(1)
    }
}
let delegate = MainActor.assumeIsolated { RecApp() }
app.delegate = delegate
app.setActivationPolicy(.accessory)
app.run()
