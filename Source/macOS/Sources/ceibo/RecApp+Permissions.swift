import AppKit
import AVFoundation
import CoreGraphics
import UserNotifications

@MainActor
extension RecApp {
    /// First-open asking in sequence: screen recording → microphone → notifications. Only what is still undecided is
    /// asked: a denied permission is never re-prompted (macOS ignores it); the notice in Ajustes links to System Settings.
    /// `CGRequestScreenCaptureAccess()` returns immediately (it does not wait for the answer), so after it we poll
    /// `CGPreflightScreenCaptureAccess()` for up to 60 s before the next prompt; if the user has not granted it by then
    /// (denied, or opened System Settings), the next prompt appears anyway. The microphone and notification requests
    /// do wait for their answer. The source list is refreshed after every step, independently of this sequence.
    func requestPermissionsAtLaunch() async {
        // Screen recording has no "not determined" state, so the ask is remembered and made once.
        if shouldRequestScreenRecording(granted: CGPreflightScreenCaptureAccess(), alreadyAsked: Prefs.screenAccessAsked) {
            Prefs.screenAccessAsked = true
            _ = CGRequestScreenCaptureAccess()
            for _ in 0..<120 where !CGPreflightScreenCaptureAccess() {
                try? await Task.sleep(for: .milliseconds(500))
            }
            await refreshSources()
        }
        if shouldRequestMicrophone(microphoneAccess(AVCaptureDevice.authorizationStatus(for: .audio))) {
            _ = await AVCaptureDevice.requestAccess(for: .audio)
            await refreshSources()
        }
        let center = UNUserNotificationCenter.current()
        do {
            let granted = try await center.requestAuthorization(options: [.alert])
            if !granted { NSLog("Ceibo Cap: notification authorization was not granted") }
        } catch {
            NSLog("Ceibo Cap: notification authorization failed: %@", error.localizedDescription)
        }
        await refreshSources()
    }
}
