import AppKit
import UserNotifications

@MainActor
extension RecApp {
    func post(_ title: String, body: String, category: String? = nil, userInfo: [String: Any] = [:]) {
        let c = UNMutableNotificationContent()
        c.title = title
        c.body = body
        c.userInfo = userInfo
        if let category { c.categoryIdentifier = category }
        UNUserNotificationCenter.current().add(UNNotificationRequest(identifier: UUID().uuidString, content: c, trigger: nil))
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

    func alert(_ text: String) {
        let a = NSAlert(); a.messageText = "Ceibo Cap"; a.informativeText = text
        NSApp.activate(ignoringOtherApps: true)
        a.runModal()
    }
}
