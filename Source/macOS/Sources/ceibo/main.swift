import AppKit
import AVFoundation
import Carbon.HIToolbox
import ScreenCaptureKit
import Sparkle
import UserNotifications

@MainActor
final class RecApp: NSObject, NSApplicationDelegate, SPUUpdaterDelegate, NSMenuDelegate, SCStreamDelegate, SCRecordingOutputDelegate, UNUserNotificationCenterDelegate {
    let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
    var stream: SCStream?
    var output: SCRecordingOutput?
    var apps: [SCRunningApplication] = []
    var windows: [SCWindow] = []
    let settings = SettingsWindow()
    var recordingFinished = false
    var finishWaiter: (() -> Void)?
    var display: SCDisplay?
    var startedAt: Date?
    var ticker: Timer?
    var lastFile: URL?
    var monitor: Timer?
    var warnedDisk = false
    var warnedBig = false
    var hotKey: EventHotKeyRef?
    var registeredShortcut: Shortcut?
    var hotKeyHandlerInstalled = false
    var systemAudio: Bool { get { Prefs.systemAudio } set { Prefs.systemAudio = newValue } }
    var mic: Bool { get { Prefs.mic } set { Prefs.mic = newValue } }
    let statusMenu = NSMenu()
    var busy = false
    var lastToggle: Date?
    let toggleWindow: TimeInterval = 0.4
    var warnedMicrophoneMissing = false
    var warnedFolderFallback = false
    /// Newer version found by Sparkle; drives the «Actualizar a X ●» menu item.
    var updateNotice: UpdateNotice = .none

    var isRecording: Bool { stream != nil }

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.appearance = Prefs.appearance.nsAppearance
        Updates.controller = SPUStandardUpdaterController(startingUpdater: true, updaterDelegate: self, userDriverDelegate: nil)
        Prefs.migrateAutoUpdateToSparkle()
        // A launch within Sparkle's scheduled interval (1 day) runs no check, so the menu would not know about a
        // newer version until the next one. A silent information-only probe fills it in (no UI, no download);
        // it follows the person's choice to turn automatic checks off.
        if let updater = Updates.controller?.updater, updater.automaticallyChecksForUpdates {
            updater.checkForUpdateInformation()
        }
        statusMenu.delegate = self
        item.button?.target = self
        item.button?.action = #selector(statusClicked)
        item.button?.sendAction(on: [.leftMouseUp, .rightMouseUp])
        updateStatusTooltip()
        setIcon(recording: false)
        let center = UNUserNotificationCenter.current()
        center.delegate = self
        let openSettings = UNNotificationAction(identifier: NoticeCategory.openSettingsAction, title: "Abrir Ajustes del Sistema", options: [.foreground])
        center.setNotificationCategories([UNNotificationCategory(identifier: NoticeCategory.missingPermission, actions: [openSettings], intentIdentifiers: [])])
        // The source list never waits behind the permission prompts; each answered prompt refreshes it again.
        Task { await refreshSources() }
        Task { await requestPermissionsAtLaunch() }
        settings.applyShortcut = { [weak self] in
            let ok = self?.registerHotKey($0) ?? false
            if ok { self?.updateStatusTooltip($0) }
            return ok
        }
        registerHotKey()
    }

    /// Status-item tooltip; names the saved shortcut instead of a fixed one.
    func updateStatusTooltip(_ shortcut: Shortcut = Prefs.shortcut) {
        item.button?.toolTip = "Clic: grabar o detener (\(shortcut.formatted)) · Clic derecho: opciones"
    }

    func applicationWillTerminate(_ notification: Notification) {
        if let hotKey { UnregisterEventHotKey(hotKey) }
    }


    /// Starts with the last target, or stops when recording.
    func toggleRecording() { requestToggle(target: nil) }

    /// The single entry for the hotkey, the status item and the menu key equivalents: a second request within
    /// `toggleWindow` (the same keystroke reaching both the Carbon hotkey and an open menu) is ignored, on top of the
    /// busy/isRecording guards in begin/stop.
    func requestToggle(target: String?) {
        let now = Date()
        guard shouldAcceptToggle(now: now, last: lastToggle, window: toggleWindow) else { return }
        lastToggle = now
        if isRecording { stop() } else { begin(target: target ?? Prefs.lastTarget) }
    }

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

    // MARK: Sparkle delegate: never interrupt a recording

    func updater(_ updater: SPUUpdater, mayPerform updateCheck: SPUUpdateCheck) throws {
        guard Updates.shouldAllowCheck(isRecording: isRecording, userInitiated: updateCheck == .updates) else {
            throw NSError(domain: "dev.fcireza.ceibo.updates", code: 1,
                          userInfo: [NSLocalizedDescriptionKey: "Hay una grabación en curso."])
        }
    }

    /// After installing, the relaunch waits for the recording to stop.
    func updater(_ updater: SPUUpdater, shouldPostponeRelaunchForUpdate item: SUAppcastItem, untilInvokingBlock installHandler: @escaping () -> Void) -> Bool {
        guard Updates.shouldPostponeRelaunch(isRecording: isRecording) else { return false }
        pendingRelaunch = installHandler
        return true
    }

    var pendingRelaunch: (() -> Void)?

    // MARK: Sparkle delegate: the «Actualizar a X ●» menu item

    func updater(_ updater: SPUUpdater, didFindValidUpdate item: SUAppcastItem) {
        updateNotice = UpdateNotice.found(item.displayVersionString, running: Updates.currentVersion)
    }

    func updaterDidNotFindUpdate(_ updater: SPUUpdater) {
        updateNotice = .none
    }

    /// A failed cycle (offline, feed error) keeps what was found before; a finished one drops a stale version.
    func updater(_ updater: SPUUpdater, didFinishUpdateCycleFor updateCheck: SPUUpdateCheck, error: (any Error)?) {
        guard error == nil, case .pending(let v) = updateNotice,
              !UpdateNotice.isNewer(found: v, than: Updates.currentVersion) else { return }
        updateNotice = .none
    }

    func recordingEnded() {
        guard let go = pendingRelaunch else { return }
        pendingRelaunch = nil
        go()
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
