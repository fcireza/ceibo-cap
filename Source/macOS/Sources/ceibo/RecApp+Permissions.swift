import AppKit
import AVFoundation
import CoreGraphics
import UserNotifications

@MainActor
extension RecApp {
    /// First-open asking, one permission at a time (never three prompts at once). Only what is still undecided is
    /// asked: a denied permission is never re-prompted (macOS ignores it); the notice in Ajustes links to System Settings.
    func requestPermissionsAtLaunch() async {
        // Screen recording has no "not determined" state, so the ask is remembered and made once.
        if shouldRequestScreenRecording(granted: CGPreflightScreenCaptureAccess(), alreadyAsked: Prefs.screenAccessAsked) {
            Prefs.screenAccessAsked = true
            _ = CGRequestScreenCaptureAccess()
        }
        if shouldRequestMicrophone(microphoneAccess(AVCaptureDevice.authorizationStatus(for: .audio))) {
            _ = await AVCaptureDevice.requestAccess(for: .audio)
        }
        let center = UNUserNotificationCenter.current()
        do {
            let granted = try await center.requestAuthorization(options: [.alert])
            if !granted { NSLog("Ceibo Cap: notification authorization was not granted") }
        } catch {
            NSLog("Ceibo Cap: notification authorization failed: %@", error.localizedDescription)
        }
    }
}
