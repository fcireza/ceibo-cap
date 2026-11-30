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
    var warnedFolderFallback = false

    var isRecording: Bool { stream != nil }

    func applicationDidFinishLaunching(_ notification: Notification) {
        NSApp.appearance = Prefs.appearance.nsAppearance
        Updates.controller = SPUStandardUpdaterController(startingUpdater: true, updaterDelegate: self, userDriverDelegate: nil)
        Prefs.migrateAutoUpdateToSparkle()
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
        Task {
            do {
                let granted = try await center.requestAuthorization(options: [.alert, .sound])
                if !granted { NSLog("Ceibo Cap: notification authorization was not granted") }
            } catch {
                NSLog("Ceibo Cap: notification authorization failed: %@", error.localizedDescription)
            }
            await refreshSources()
        }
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
    func toggleRecording() {
        if isRecording { stop() } else { begin(target: Prefs.lastTarget) }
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
