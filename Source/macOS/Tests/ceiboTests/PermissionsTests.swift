import AVFoundation
import Foundation
import Testing
@testable import ceibo

@Suite struct PermissionsTests {
    @Test func nothingMissingWhenAllGranted() {
        #expect(missingPermissions(screenRecording: true, microphone: .authorized, microphoneWanted: true, notifications: .authorized).isEmpty)
    }

    @Test func screenAndNotificationsAlwaysReported() {
        let r = missingPermissions(screenRecording: false, microphone: .authorized, microphoneWanted: false, notifications: .denied)
        #expect(r == [.screenRecording, .notifications])
        #expect(missingPermissions(screenRecording: true, microphone: .authorized, microphoneWanted: false, notifications: .notDetermined) == [.notifications])
    }

    @Test func microphoneOnlyWhenWanted() {
        #expect(missingPermissions(screenRecording: true, microphone: .denied, microphoneWanted: false, notifications: .authorized).isEmpty)
        #expect(missingPermissions(screenRecording: true, microphone: .notDetermined, microphoneWanted: false, notifications: .authorized).isEmpty)
        #expect(missingPermissions(screenRecording: true, microphone: .denied, microphoneWanted: true, notifications: .authorized) == [.microphone])
        #expect(missingPermissions(screenRecording: true, microphone: .restricted, microphoneWanted: true, notifications: .authorized) == [.microphone])
    }

    @Test func quietNotificationStatesAreNotMissing() {
        #expect(missingPermissions(screenRecording: true, microphone: .authorized, microphoneWanted: false, notifications: .other).isEmpty)
    }

    @Test func allThreeInDisplayOrder() {
        #expect(missingPermissions(screenRecording: false, microphone: .denied, microphoneWanted: true, notifications: .denied) == Permission.allCases)
    }

    @Test func deepLinks() {
        #expect(Permission.screenRecording.settingsURL == "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture")
        #expect(Permission.microphone.settingsURL == "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
        #expect(Permission.notifications.settingsURL == NotificationStatus.settingsURL)
        for p in Permission.allCases { #expect(URL(string: p.settingsURL) != nil) }
    }

    @Test func rowTextsMatchTheDesign() {
        #expect(Permission.screenRecording.title == "Grabación de pantalla")
        #expect(Permission.screenRecording.caption == "Necesario para grabar la pantalla y el audio del sistema")
        #expect(Permission.microphone.title == "Micrófono")
        #expect(Permission.microphone.caption == "Solo hace falta si activás el micrófono")
        #expect(Permission.notifications.title == "Notificaciones")
        #expect(Permission.notifications.caption == "Para los avisos de grabación guardada y de poco espacio")
        #expect(PermissionsNotice.title == "Faltan permisos")
        #expect(PermissionsNotice.buttonTitle == "Abrir Ajustes")
        #expect(PermissionsNotice.buttonLabel == "Abrir Ajustes del Sistema")
    }

    @Test func mapsMicrophoneStatus() {
        #expect(microphoneAccess(.authorized) == .authorized)
        #expect(microphoneAccess(.denied) == .denied)
        #expect(microphoneAccess(.notDetermined) == .notDetermined)
        #expect(microphoneAccess(.restricted) == .restricted)
    }

    @Test func neverRepromptsADeniedPermission() {
        #expect(shouldRequestMicrophone(.notDetermined))
        #expect(!shouldRequestMicrophone(.denied))
        #expect(!shouldRequestMicrophone(.authorized))
        #expect(!shouldRequestMicrophone(.restricted))
        #expect(shouldRequestScreenRecording(granted: false, alreadyAsked: false))
        #expect(!shouldRequestScreenRecording(granted: false, alreadyAsked: true))
        #expect(!shouldRequestScreenRecording(granted: true, alreadyAsked: false))
    }
}

@Suite struct HiddenSettingsTests {
    @Test func microphoneRowFollowsPermissionState() {
        #expect(hiddenSettings(microphone: .authorized, notifications: .authorized).isEmpty)
        for a in [MicrophoneAccess.denied, .restricted, .notDetermined] {
            #expect(hiddenSettings(microphone: a, notifications: .authorized) == [.microphoneRow])
        }
    }

    @Test func notificationsSectionFollowsPermissionState() {
        for a in [NotificationAccess.denied, .notDetermined] {
            #expect(hiddenSettings(microphone: .authorized, notifications: a) == [.notificationsSection])
        }
        #expect(hiddenSettings(microphone: .authorized, notifications: .other).isEmpty)
    }

    @Test func bothHiddenTogether() {
        #expect(hiddenSettings(microphone: .denied, notifications: .denied) == [.microphoneRow, .notificationsSection])
    }

    @Test func microphoneCaptureNeedsOptionAndPermission() {
        #expect(shouldCaptureMicrophone(optionOn: true, access: .authorized))
        #expect(!shouldCaptureMicrophone(optionOn: false, access: .authorized))
        for a in [MicrophoneAccess.denied, .restricted, .notDetermined] {
            #expect(!shouldCaptureMicrophone(optionOn: true, access: a))
        }
    }
}

@Suite struct GuardTests {
    @Test func warnsOnlyWhenOptionOnPermissionMissingAndNotYetWarned() {
        for a in [MicrophoneAccess.denied, .restricted, .notDetermined] {
            #expect(shouldWarnMicrophoneMissing(optionOn: true, access: a, alreadyWarned: false))
            #expect(!shouldWarnMicrophoneMissing(optionOn: true, access: a, alreadyWarned: true))
            #expect(!shouldWarnMicrophoneMissing(optionOn: false, access: a, alreadyWarned: false))
        }
        #expect(!shouldWarnMicrophoneMissing(optionOn: true, access: .authorized, alreadyWarned: false))
    }

    @Test func toggleWindow() {
        let t = Date(timeIntervalSince1970: 1000)
        #expect(shouldAcceptToggle(now: t, last: nil, window: 0.4))
        #expect(!shouldAcceptToggle(now: t.addingTimeInterval(0.1), last: t, window: 0.4))
        // 0.5 is exact in binary floating point; 0.4 is not, so `1000.4 - 1000` would land just under the window.
        #expect(shouldAcceptToggle(now: t.addingTimeInterval(0.5), last: t, window: 0.5))
        #expect(!shouldAcceptToggle(now: t.addingTimeInterval(0.25), last: t, window: 0.5))
        #expect(shouldAcceptToggle(now: t.addingTimeInterval(2), last: t, window: 0.4))
    }
}
