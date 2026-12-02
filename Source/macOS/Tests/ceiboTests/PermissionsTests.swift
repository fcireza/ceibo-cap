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
    private static let mics: [MicrophoneAccess] = [.authorized, .denied, .restricted, .notDetermined]
    private static let notifs: [NotificationAccess] = [.authorized, .denied, .notDetermined, .other]

    /// The expectation, written out per item rather than re-using the implementation's shape.
    @Test func everyCombinationOfTheThreeStates() {
        for screen in [true, false] {
            for mic in Self.mics {
                for n in Self.notifs {
                    let h = hiddenSettings(screenRecording: screen, microphone: mic, notifications: n)
                    #expect(h.contains(.quality) == !screen)
                    #expect(h.contains(.sound) == !screen)
                    #expect(h.contains(.video) == !screen)
                    #expect(h.contains(.microphoneRow) == (mic != .authorized))
                    #expect(h.contains(.notificationsSection) == (n == .denied || n == .notDetermined))
                }
            }
        }
    }

    @Test func nothingHiddenWhenEverythingIsGranted() {
        #expect(hiddenSettings(screenRecording: true, microphone: .authorized, notifications: .authorized).isEmpty)
        #expect(hiddenSettings(screenRecording: true, microphone: .authorized, notifications: .other).isEmpty)
    }

    @Test func screenRecordingHidesExactlyQualitySoundAndVideo() {
        #expect(hiddenSettings(screenRecording: false, microphone: .authorized, notifications: .authorized) == [.quality, .sound, .video])
    }

    @Test func everythingHiddenWhenNothingIsGranted() {
        #expect(hiddenSettings(screenRecording: false, microphone: .denied, notifications: .denied)
            == [.quality, .sound, .video, .microphoneRow, .notificationsSection])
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

@Suite struct HiddenMenuItemsTests {
    private static let mics: [MicrophoneAccess] = [.authorized, .denied, .notDetermined, .restricted]

    /// Every combination: «Audio del sistema» hides exactly when screen recording is missing, «Micrófono» exactly when
    /// the microphone is not authorized (not determined counts as missing).
    @Test func everyCombination() {
        for screen in [true, false] {
            for mic in Self.mics {
                let h = hiddenMenuItems(screenRecording: screen, microphone: mic)
                #expect(h.contains(.systemAudio) == !screen)
                #expect(h.contains(.microphone) == (mic != .authorized))
            }
        }
    }

    /// One rule for both places: a menu item hides exactly when its Settings counterpart hides.
    @Test func followsTheSettingsRule() {
        for screen in [true, false] {
            for mic in Self.mics {
                for n in [NotificationAccess.authorized, .denied, .notDetermined, .other] {
                    let s = hiddenSettings(screenRecording: screen, microphone: mic, notifications: n)
                    let m = hiddenMenuItems(screenRecording: screen, microphone: mic)
                    #expect(m.contains(.systemAudio) == s.contains(.sound))
                    #expect(m.contains(.microphone) == s.contains(.microphoneRow))
                }
            }
        }
    }

    @Test func extremes() {
        #expect(hiddenMenuItems(screenRecording: true, microphone: .authorized).isEmpty)
        #expect(hiddenMenuItems(screenRecording: false, microphone: .notDetermined) == [.systemAudio, .microphone])
        #expect(hiddenMenuItems(screenRecording: false, microphone: .authorized) == [.systemAudio])
        #expect(hiddenMenuItems(screenRecording: true, microphone: .denied) == [.microphone])
    }
}
