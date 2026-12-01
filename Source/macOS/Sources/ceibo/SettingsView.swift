import AppKit
import AVFoundation
import CoreGraphics
import ServiceManagement
import SwiftUI

/// Every value the settings window edits. Compared against the saved copy to know if there are pending changes.
struct SettingsDraft: Equatable {
    var resolution: VideoResolution
    var fps: Int
    var codec: VideoCodec
    var audio: AudioQuality
    var systemAudio: Bool
    var mic: Bool
    var notifySaved: Bool
    var notifyStart: Bool
    var notifyDisk: Bool
    var notifyBig: Bool
    var notifyBigGB: Int
    var launchAtLogin: Bool
    var autoUpdate: Bool
    /// Custom recordings folder; empty means the default ~/Movies/Grabaciones.
    var recordingsPath: String
    /// Reveal the finished recording in Finder when it is saved.
    var revealOnStop: Bool
    /// Global shortcut (applied when saved).
    var shortcut: Shortcut

    static func load() -> SettingsDraft {
        SettingsDraft(resolution: Prefs.resolution, fps: Prefs.fps, codec: Prefs.codec, audio: Prefs.audio,
                      systemAudio: Prefs.systemAudio, mic: Prefs.mic,
                      notifySaved: Prefs.notifySaved, notifyStart: Prefs.notifyStart, notifyDisk: Prefs.notifyDisk,
                      notifyBig: Prefs.notifyBig, notifyBigGB: Prefs.notifyBigGB,
                      launchAtLogin: SMAppService.mainApp.status == .enabled, autoUpdate: Prefs.autoUpdate,
                      recordingsPath: Prefs.recordingsPath, revealOnStop: Prefs.revealOnStop,
                      shortcut: Prefs.shortcut)
    }

    func store() {
        Prefs.resolution = resolution; Prefs.fps = fps; Prefs.codec = codec; Prefs.audio = audio
        Prefs.systemAudio = systemAudio; Prefs.mic = mic
        Prefs.notifySaved = notifySaved; Prefs.notifyStart = notifyStart; Prefs.notifyDisk = notifyDisk
        Prefs.notifyBig = notifyBig; Prefs.notifyBigGB = notifyBigGB; Prefs.launchAtLogin = launchAtLogin; Prefs.autoUpdate = autoUpdate
        Prefs.recordingsPath = recordingsPath; Prefs.revealOnStop = revealOnStop
        Prefs.shortcut = shortcut
    }

    /// The preset matching the four quality values, nil when customized.
    var preset: QualityPreset? {
        get { QualityPreset.matching(resolution: resolution, fps: fps, codec: codec, audio: audio) }
        set {
            guard let p = newValue else { return }
            resolution = p.resolution; fps = p.fps; codec = p.codec; audio = p.audio
        }
    }
}

@MainActor
final class SettingsModel: ObservableObject {
    @Published var draft = SettingsDraft.load()
    @Published private(set) var saved = SettingsDraft.load()
    @Published private(set) var justSaved = false
    /// Newer version known to the app (shown with an orange dot), set by the window owner.
    /// Which sections are open (only General starts open). Kept here, not in @State, so it builds without the SwiftUI macro plugin.
    @Published var openGeneral = true
    @Published var openSound = false
    @Published var openVideo = false
    @Published var openNotices = false
    /// Real macOS notification state for Ceibo Cap; nil until read (headless snapshots never read it).
    @Published private(set) var notificationAccess: NotificationAccess?

    /// Permissions to list in the "Faltan permisos" block; empty hides it.
    @Published private(set) var missing: [Permission] = []
    /// Settings hidden while their permission is missing (S10); empty until the states are read.
    @Published private(set) var hidden: HiddenSettings = []

    /// Re-reads every permission (window appears, app becomes active again after System Settings).
    func refreshPermissions() {
        Task {
            let n = await NotificationStatus.current()
            notificationAccess = n
            let mic = microphoneAccess(AVCaptureDevice.authorizationStatus(for: .audio))
            let screen = CGPreflightScreenCaptureAccess()
            missing = missingPermissions(
                screenRecording: screen,
                microphone: mic, microphoneWanted: Prefs.mic, notifications: n)
            hidden = hiddenSettings(screenRecording: screen, microphone: mic, notifications: n)
        }
    }

    /// Snapshot-only (CEIBO_SNAPSHOT_PERMISSIONS=missing): shows the block with every row.
    /// Also hides every dependent setting (Calidad, Sonido, Video, Notificaciones); the appearance switch stays.
    func showAllPermissionsMissing() {
        missing = Permission.allCases
        hidden = hiddenSettings(screenRecording: false, microphone: .denied, notifications: .denied)
    }
    /// Applies at once (not part of the draft): a look preference needs no Guardar.
    @Published var appearance = Prefs.appearance {
        didSet { Prefs.appearance = appearance; NSApp.appearance = appearance.nsAppearance }
    }

    /// Registers a new shortcut with the system; false when it cannot be used. Set by the app (nil in snapshots).
    var applyShortcut: ((Shortcut) -> Bool)?

    // MARK: Shortcut capture
    /// True while the Atajo key waits for a combination.
    @Published private(set) var capturingShortcut = false
    /// Message shown in the key while capturing (nil = "Presioná las teclas…").
    @Published private(set) var shortcutHint: String?
    private var captureMonitor: Any?
    private var captureBlur: NSObjectProtocol?

    func startShortcutCapture() {
        guard !capturingShortcut else { return }
        capturingShortcut = true
        shortcutHint = nil
        captureMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            guard let self else { return event }
            nonisolated(unsafe) let e = event  // delivered on the main thread
            return MainActor.assumeIsolated { self.handleCapture(e) ? nil : e }
        }
        captureBlur = NotificationCenter.default.addObserver(forName: NSWindow.didResignKeyNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.stopShortcutCapture() }
        }
    }

    func stopShortcutCapture() {
        if let m = captureMonitor { NSEvent.removeMonitor(m) }
        if let b = captureBlur { NotificationCenter.default.removeObserver(b) }
        captureMonitor = nil; captureBlur = nil
        capturingShortcut = false; shortcutHint = nil
    }

    /// Returns true when the key was consumed.
    private func handleCapture(_ event: NSEvent) -> Bool {
        if event.keyCode == 53 { stopShortcutCapture(); return true }  // Esc cancels
        guard let s = Shortcut(event: event) else {
            shortcutHint = "Esa tecla no se puede usar"
            return true
        }
        switch s.problem {
        case .needsModifier: shortcutHint = "Sumá ⌘, ⌥ o ⌃"
        case .reserved: shortcutHint = "Lo usa el sistema"
        case nil: draft.shortcut = s; stopShortcutCapture()
        }
        return true
    }

    func resetShortcut() { stopShortcutCapture(); draft.shortcut = .default }

    var isDirty: Bool { draft != saved }

    func reload() {
        saved = .load(); draft = saved; justSaved = false
        if appearance != Prefs.appearance { appearance = Prefs.appearance }
    }

    func save() {
        stopShortcutCapture()
        do {
            let service = SMAppService.mainApp
            if draft.launchAtLogin, service.status != .enabled { try service.register() }
            else if !draft.launchAtLogin, service.status == .enabled { try service.unregister() }
        } catch {
            draft.launchAtLogin = SMAppService.mainApp.status == .enabled
            let a = NSAlert(); a.messageText = "Ceibo Cap"
            a.informativeText = "No se pudo cambiar «Abrir Ceibo Cap al iniciar sesión»:\n\(error.localizedDescription)"
            a.runModal()
        }
        if draft.shortcut != saved.shortcut, let apply = applyShortcut, !apply(draft.shortcut) {
            draft.shortcut = saved.shortcut
            let a = NSAlert(); a.messageText = "Ceibo Cap"
            a.informativeText = "No se pudo usar ese atajo: ya lo usa otra app o el sistema."
            a.runModal()
        }
        draft.store(); saved = draft; justSaved = true
    }

    func cancel() {
        stopShortcutCapture()
        draft = saved; justSaved = false
    }

    /// Folder shown in "Guardar en": the draft's custom folder or the default one.
    var recordingsDisplayPath: String {
        let url = draft.recordingsPath.isEmpty ? defaultRecordingsDirectory() : URL(fileURLWithPath: draft.recordingsPath)
        return (url.path as NSString).abbreviatingWithTildeInPath
    }

    func chooseRecordingsFolder() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.canCreateDirectories = true
        panel.prompt = "Elegir"
        panel.message = "Elegí dónde guardar las grabaciones"
        panel.directoryURL = draft.recordingsPath.isEmpty ? defaultRecordingsDirectory() : URL(fileURLWithPath: draft.recordingsPath)
        if panel.runModal() == .OK, let url = panel.url { draft.recordingsPath = url.path }
    }
}

private extension QualityPreset {
    var shortName: String { self == .small ? "Pequeña" : self == .normal ? "Normal" : "Alta" }
}

private struct Caption: View {
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View { Text(text).font(.caption).foregroundStyle(.secondary) }
}

extension QualityPreset {
    /// The preset an arrow key moves to: `step` places along `allCases`, clamped at both ends.
    /// With nothing selected (custom values) → goes to the first preset, ← to the last.
    static func moved(from current: QualityPreset?, by step: Int) -> QualityPreset {
        let all = allCases
        guard let current, let i = all.firstIndex(of: current) else { return step < 0 ? all[all.count - 1] : all[0] }
        return all[min(max(i + step, 0), all.count - 1)]
    }
}

/// Segmented control for the quality presets; the active one carries a green dot (design 02).
/// Focusable, with ←/→ moving the selection like the native segmented control.
private struct PresetPicker: View {
    @Binding var selection: QualityPreset?

    /// Same green as the active-preset dot in design 02 (`--ok`).
    private static let dotColor = Color(red: 0.12, green: 0.54, blue: 0.23)

    private func move(_ step: Int) { selection = QualityPreset.moved(from: selection, by: step) }

    var body: some View {
        HStack(spacing: 2) {
            ForEach(QualityPreset.allCases, id: \.self) { preset in
                let active = selection == preset
                Button { selection = preset } label: {
                    HStack(spacing: 6) {
                        if active { Circle().fill(Self.dotColor).frame(width: 7, height: 7) }
                        Text(preset.shortName).fontWeight(active ? .semibold : .regular)
                    }
                    .frame(maxWidth: .infinity, minHeight: 28)
                    .background(RoundedRectangle(cornerRadius: 7).fill(active ? Color(nsColor: .controlBackgroundColor) : .clear)
                        .shadow(color: .black.opacity(active ? 0.2 : 0), radius: 1, y: 1))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityLabel(preset.shortName)
                .accessibilityAddTraits(active ? .isSelected : [])
            }
        }
        .padding(2)
        .background(RoundedRectangle(cornerRadius: 9).fill(Color.primary.opacity(0.08)))
        .focusable()
        .onMoveCommand { direction in
            switch direction {
            case .left: move(-1)
            case .right: move(1)
            default: break
            }
        }
    }
}

/// Logo watermark behind the form, as in design 02. Quietly absent when the resource is missing,
/// e.g. when running outside the .app bundle.
private struct Watermark: View {
    /// Design 02: the logo is 104 % of the window height, at 9 % opacity (the design pairs it with 93 % opaque cards).
    private static let heightFactor: CGFloat = 1.04
    private static let opacity = 0.09
    /// The REC dot sits at 61.6 % of the logo's width; shifting the centre left by (0.616 - 0.5) of it
    /// puts the dot on the window's vertical axis. Revisit if Resources/Watermark.png changes.
    private static let centerShift: CGFloat = 0.616 - 0.5

    private static let image: NSImage? = Bundle.main.url(forResource: "Watermark", withExtension: "png").flatMap { NSImage(contentsOf: $0) }

    var body: some View {
        GeometryReader { geo in
            if let image = Self.image {
                let side = geo.size.height * Self.heightFactor
                Image(nsImage: image)
                    .resizable()
                    .frame(width: side, height: side)
                    .position(x: geo.size.width / 2 - Self.centerShift * side, y: geo.size.height / 2)
                    .opacity(Self.opacity)
            }
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }
}

struct SettingsView: View {
    @ObservedObject var model: SettingsModel
    /// The window shows 700 pt and scrolls; snapshots pass a taller value to capture every section.
    var height: CGFloat = 700
    /// Design 02: cards are 93 % opaque over the watermark.
    private static let cardOpacity = 0.93

    var body: some View {
        ZStack {
            Watermark()
            VStack(spacing: 0) {
                Form {
                    Group {
                        permissions
                        if !model.hidden.contains(.quality) { quality }
                        appearanceSwitch
                        general
                        if !model.hidden.contains(.sound) { sound }
                        if !model.hidden.contains(.video) { video }
                        if !model.hidden.contains(.notificationsSection) { notices }
                    }
                    .listRowBackground(Color(nsColor: .controlBackgroundColor).opacity(Self.cardOpacity))
                }
                .formStyle(.grouped)
                .scrollContentBackground(.hidden)
                Divider()
                footer
            }
        }
        .frame(width: 540, height: height)
        .background(Color(nsColor: .windowBackgroundColor))
    }

    @ViewBuilder private var permissions: some View {
        if !model.missing.isEmpty {
            Section {
                ForEach(model.missing, id: \.self) { p in
                    LabeledContent {
                        Button(PermissionsNotice.buttonTitle) { openSystemSettings(p.settingsURL) }
                            .accessibilityLabel(PermissionsNotice.buttonLabel)
                    } label: {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(p.title)
                            Caption(p.caption)
                        }
                    }
                }
            } header: { Text(PermissionsNotice.title) }
        }
    }

    private var quality: some View {
        Section {
            PresetPicker(selection: $model.draft.preset)
            Caption(model.draft.preset?.hint ?? "Personalizada: elegiste valores de video o audio a mano.")
                .frame(maxWidth: .infinity, alignment: .center)
        } header: { Text("Calidad") }
    }

    /// Always visible: not part of Calidad (design 02).
    private var appearanceSwitch: some View {
        Section {
            Picker("Apariencia", selection: $model.appearance) {
                ForEach(Appearance.allCases, id: \.self) { Image(systemName: $0.symbol).help($0.label).tag($0) }
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .fixedSize()
            .frame(maxWidth: .infinity, alignment: .center)
        }
    }

    private var video: some View {
        Section(isExpanded: $model.openVideo) {
            VStack(alignment: .leading, spacing: 2) {
                Picker("Resolución", selection: $model.draft.resolution) {
                    ForEach(VideoResolution.allCases, id: \.self) { Text($0.label).tag($0) }
                }
                Caption("Original es la de tu pantalla")
            }
            VStack(alignment: .leading, spacing: 2) {
                Picker("Fotogramas por segundo", selection: $model.draft.fps) {
                    ForEach([15, 30, 60], id: \.self) { Text("\($0) fps").tag($0) }
                }
                Caption("Más fps, más fluido y más pesado")
            }
            VStack(alignment: .leading, spacing: 2) {
                Picker("Códec", selection: $model.draft.codec) {
                    Text("H.264").tag(VideoCodec.h264)
                    Text("HEVC").tag(VideoCodec.hevc)
                }
                Caption("HEVC pesa menos; H.264 abre en todos lados")
            }
        } header: { Text("Video") }
    }

    private var sound: some View {
        Section(isExpanded: $model.openSound) {
            VStack(alignment: .leading, spacing: 2) {
                Toggle("Audio del sistema", isOn: $model.draft.systemAudio)
                Caption("Lo que suena en la Mac (reuniones, videos)")
            }
            if !model.hidden.contains(.microphoneRow) {
                VStack(alignment: .leading, spacing: 2) {
                    Toggle("Micrófono", isOn: $model.draft.mic)
                    Caption("Tu voz")
                }
            }
            Picker("Calidad de audio", selection: $model.draft.audio) {
                ForEach(AudioQuality.allCases, id: \.self) { Text($0.label).tag($0) }
            }
        } header: { Text("Sonido") }
    }

    private var notices: some View {
        Section(isExpanded: $model.openNotices) {
            if model.notificationAccess == .denied || model.notificationAccess == .notDetermined {
                LabeledContent {
                    Button("Abrir Ajustes del Sistema") { NotificationStatus.openSystemSettings() }
                } label: {
                    Caption("macOS tiene las notificaciones desactivadas para Ceibo Cap")
                }
            }
            VStack(alignment: .leading, spacing: 2) {
                Toggle("Grabación guardada", isOn: $model.draft.notifySaved)
                Caption("Con el peso del archivo; un clic lo muestra")
            }
            VStack(alignment: .leading, spacing: 2) {
                Toggle("Grabación iniciada", isOn: $model.draft.notifyStart)
                Caption("Útil si grabás con el atajo sin mirar el ícono")
            }
            VStack(alignment: .leading, spacing: 2) {
                Toggle("Poco espacio en disco", isOn: $model.draft.notifyDisk)
                Caption("Avisa cuando queden menos de 10 GB libres")
            }
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Archivo muy grande")
                    Caption("Avisa una vez cuando la grabación pasa de…")
                }
                Spacer()
                Picker("Tamaño", selection: $model.draft.notifyBigGB) {
                    ForEach([2, 5, 10], id: \.self) { Text("\($0) GB").tag($0) }
                }
                .labelsHidden()
                .fixedSize()
                .disabled(!model.draft.notifyBig)
                Toggle("Archivo muy grande", isOn: $model.draft.notifyBig)
                    .labelsHidden()
            }
            LabeledContent {
                Text("Siempre").foregroundStyle(.secondary)
            } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Falta un permiso")
                    Caption("Siempre se avisa, con un botón para abrir Ajustes del Sistema")
                }
            }
        } header: { Text("Notificaciones") }
    }

    private var general: some View {
        Section(isExpanded: $model.openGeneral) {
            LabeledContent {
                HStack(spacing: 8) {
                    Button { model.capturingShortcut ? model.stopShortcutCapture() : model.startShortcutCapture() } label: {
                        Text(model.capturingShortcut ? (model.shortcutHint ?? "Presioná las teclas…") : model.draft.shortcut.formatted)
                            .font(.system(size: 12, weight: .semibold, design: .monospaced))
                            .foregroundStyle(model.capturingShortcut ? Color.accentColor : Color.primary)
                            .padding(.horizontal, 8).padding(.vertical, 3)
                            .background(RoundedRectangle(cornerRadius: 6).fill(Color(nsColor: .windowBackgroundColor)))
                            .overlay(RoundedRectangle(cornerRadius: 6)
                                .stroke(model.capturingShortcut ? Color.accentColor : Color(nsColor: .separatorColor), lineWidth: model.capturingShortcut ? 2 : 1))
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Atajo actual \(model.draft.shortcut.formatted). Clic para cambiarlo")
                    if model.draft.shortcut != .default {
                        Button("Restablecer") { model.resetShortcut() }
                    }
                }
            } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Atajo")
                    Caption("Iniciar o detener la grabación. Clic para cambiarlo")
                }
            }
            Toggle("Abrir al iniciar sesión", isOn: $model.draft.launchAtLogin)
            VStack(alignment: .leading, spacing: 2) {
                Toggle("Actualizaciones", isOn: $model.draft.autoUpdate)
                Caption("Activado: se descarga e instala sola.")
                Caption("Desactivado: te avisa cuando hay una versión nueva.")
            }
            LabeledContent {
                Button("Cambiar…") { model.chooseRecordingsFolder() }
            } label: {
                VStack(alignment: .leading, spacing: 2) {
                    Text("Guardar en")
                    Caption(model.recordingsDisplayPath)
                }
            }
            VStack(alignment: .leading, spacing: 2) {
                Toggle("Mostrar la carpeta al detener", isOn: $model.draft.revealOnStop)
                Caption("Abre la carpeta con la grabación terminada")
            }
        } header: { Text("General") }
    }

    private var footer: some View {
        HStack {
            Circle().fill(statusColor).frame(width: 8, height: 8)
            Text(statusText).font(.callout).foregroundStyle(.secondary)
            Spacer()
            Button("Cancelar") { model.cancel() }
                .disabled(!model.isDirty)
            Button("Guardar") { model.save() }
                .keyboardShortcut(.defaultAction)
                .disabled(!model.isDirty)
        }
        .padding(12)
    }

    private var statusColor: Color {
        model.isDirty ? .orange : model.justSaved ? .green : Color(nsColor: .tertiaryLabelColor)
    }

    private var statusText: String {
        model.isDirty ? "Cambios sin guardar" : model.justSaved ? "Guardado. Se aplica en la próxima grabación." : "Sin cambios"
    }
}

/// Owns the single settings window; reopens it if it was closed.
@MainActor
final class SettingsWindow {
    private let model = SettingsModel()
    private var window: NSWindow?

    /// Registers a shortcut chosen in the window; set by the app.
    var applyShortcut: ((Shortcut) -> Bool)? {
        get { model.applyShortcut }
        set { model.applyShortcut = newValue }
    }

    /// CGWindowID of the window while it exists, so the capture filter can exclude it.
    var windowNumber: Int? { window?.windowNumber }

    private var activeObserver: NSObjectProtocol?

    func show() {
        model.reload()
        model.refreshPermissions()
        if activeObserver == nil {
            // The user comes back from System Settings: re-read the permissions.
            activeObserver = NotificationCenter.default.addObserver(forName: NSApplication.didBecomeActiveNotification, object: nil, queue: .main) { [weak self] _ in
                MainActor.assumeIsolated { self?.model.refreshPermissions() }
            }
        }
        if window == nil {
            let w = NSWindow(contentRect: .zero, styleMask: [.titled, .closable], backing: .buffered, defer: false)
            w.title = "Ajustes"
            w.isReleasedWhenClosed = false
            w.sharingType = .none
            w.contentView = NSHostingView(rootView: SettingsView(model: model))
            w.center()
            window = w
        }
        window?.subtitle = "Ceibo Cap · Versión \(Updates.currentVersion)"
        NSApp.activate(ignoringOtherApps: true)
        window?.makeKeyAndOrderFront(nil)
    }
}
