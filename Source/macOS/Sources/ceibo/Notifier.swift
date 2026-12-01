import AppKit
import UserNotifications

/// What macOS lets Ceibo Cap do with notifications, reduced to what the settings window needs.
enum NotificationAccess: Equatable {
    case authorized, denied, notDetermined
    /// Provisional, ephemeral or any status added later: delivered quietly or unknown; no warning is shown.
    case other
}

/// Pure mapping from the system values. Authorized but with alerts switched off counts as denied.
func notificationAccess(authorizationStatus: UNAuthorizationStatus, alertSetting: UNNotificationSetting) -> NotificationAccess {
    switch authorizationStatus {
    case .authorized: return alertSetting == .disabled ? .denied : .authorized
    case .denied: return .denied
    case .notDetermined: return .notDetermined
    default: return .other
    }
}

enum NotificationStatus {
    /// Deep link to System Settings → Notifications (macOS 13+ extension id); the legacy pane id is the fallback.
    static let settingsURL = "x-apple.systempreferences:com.apple.Notifications-Settings.extension"
    static let legacySettingsURL = "x-apple.systempreferences:com.apple.preference.notifications"

    static func current() async -> NotificationAccess {
        let s = await UNUserNotificationCenter.current().notificationSettings()
        return notificationAccess(authorizationStatus: s.authorizationStatus, alertSetting: s.alertSetting)
    }

    @MainActor static func openSystemSettings() {
        guard let url = URL(string: settingsURL) else { return }
        NSWorkspace.shared.open(url, configuration: NSWorkspace.OpenConfiguration()) { _, error in
            guard error != nil, let legacy = URL(string: legacySettingsURL) else { return }
            Task { @MainActor in NSWorkspace.shared.open(legacy) }
        }
    }
}

/// Logs a failed delivery request. Only the system error, never the notification content.
@Sendable private func logAddFailure(_ error: Error?) {
    if let error { NSLog("Ceibo Cap: could not schedule a notification: %@", error.localizedDescription) }
}

/// Opens a System Settings deep link; the notifications pane falls back to its legacy id.
@MainActor func openSystemSettings(_ link: String) {
    if link == NotificationStatus.settingsURL { NotificationStatus.openSystemSettings(); return }
    guard let url = URL(string: link) else { return }
    NSWorkspace.shared.open(url)
}

@MainActor
extension RecApp {
    func post(_ title: String, body: String, category: String? = nil, userInfo: [String: Any] = [:]) {
        let c = UNMutableNotificationContent()
        c.title = title
        c.body = body
        c.userInfo = userInfo
        if let category { c.categoryIdentifier = category }
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: UUID().uuidString, content: c, trigger: nil), withCompletionHandler: logAddFailure)
    }

    func notifyMissingPermission() {
        post("Falta un permiso", body: "Ceibo Cap necesita el permiso de Grabación de pantalla.", category: NoticeCategory.missingPermission)
    }

    /// Runs every 30 s while recording: low disk space and oversized file warnings, once each per recording.
    func checkLimits() {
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

    func notifySaved(_ url: URL) {
        let bytes = (try? FileManager.default.attributesOfItem(atPath: url.path)[.size] as? Int64) ?? 0
        let size = ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file)
        let c = UNMutableNotificationContent()
        c.title = "Grabación guardada"
        c.body = "\(url.lastPathComponent) · \(size). Clic para mostrarla."
        c.userInfo = ["path": url.path]
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: UUID().uuidString, content: c, trigger: nil), withCompletionHandler: logAddFailure)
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

    func alert(_ text: String) {
        let a = NSAlert(); a.messageText = "Ceibo Cap"; a.informativeText = text
        NSApp.activate(ignoringOtherApps: true)
        a.runModal()
    }
}
