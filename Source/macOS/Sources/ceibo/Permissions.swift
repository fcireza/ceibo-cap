import AVFoundation
import CoreGraphics

/// What macOS lets Ceibo Cap do with the microphone, reduced to what the settings window needs.
enum MicrophoneAccess: Equatable {
    case authorized, denied, notDetermined
    /// Restricted by a profile or any status added later.
    case restricted
}

/// Pure mapping from AVFoundation's status.
func microphoneAccess(_ status: AVAuthorizationStatus) -> MicrophoneAccess {
    switch status {
    case .authorized: return .authorized
    case .denied: return .denied
    case .notDetermined: return .notDetermined
    default: return .restricted
    }
}

/// The OS permissions Ceibo Cap needs (macOS only).
enum Permission: CaseIterable, Equatable {
    case screenRecording, microphone, notifications

    /// System Settings pane that holds the switch.
    var settingsURL: String {
        switch self {
        case .screenRecording: return "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture"
        case .microphone: return "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone"
        case .notifications: return NotificationStatus.settingsURL
        }
    }

    /// Row title and caption of the "Faltan permisos" block (design 02).
    var title: String {
        switch self {
        case .screenRecording: return "Grabación de pantalla"
        case .microphone: return "Micrófono"
        case .notifications: return "Notificaciones"
        }
    }

    var caption: String {
        switch self {
        case .screenRecording: return "Necesario para grabar la pantalla y el audio del sistema"
        case .microphone: return "Solo hace falta si activás el micrófono"
        case .notifications: return "Para los avisos de grabación guardada y de poco espacio"
        }
    }
}

/// Block texts (design 02).
enum PermissionsNotice {
    static let title = "Faltan permisos"
    static let explanation = "Ceibo Cap los pide al abrirse. Si no los diste, activalos en Ajustes del Sistema (esta sección desaparece cuando están todos)."
    static let buttonTitle = "Abrir Ajustes"
    static let buttonLabel = "Abrir Ajustes del Sistema"
}

/// Permissions to list in the notice, in display order. Screen recording and notifications always count when not
/// granted; the microphone only when the Micrófono option is on (an explicit denial with the option off is not a problem).
func missingPermissions(screenRecording: Bool, microphone: MicrophoneAccess, microphoneWanted: Bool,
                        notifications: NotificationAccess) -> [Permission] {
    var out: [Permission] = []
    if !screenRecording { out.append(.screenRecording) }
    if microphoneWanted, microphone != .authorized { out.append(.microphone) }
    if notifications == .denied || notifications == .notDetermined { out.append(.notifications) }
    return out
}

/// Whether the first-launch prompt for each permission should be shown now. Denied or restricted ones are never
/// asked again (macOS ignores it); the notice with the deep link is the way.
func shouldRequestMicrophone(_ access: MicrophoneAccess) -> Bool { access == .notDetermined }

/// Screen recording has no "not determined" state: ask only if not granted and never asked before.
func shouldRequestScreenRecording(granted: Bool, alreadyAsked: Bool) -> Bool { !granted && !alreadyAsked }

/// Settings that only make sense while their permission is granted (S10).
enum DependentSetting: Equatable, Hashable {
    case microphoneRow, notificationsSection
}

/// Dependent settings to hide. Depends on the permission state only, never on the stored option: a denied user must not
/// be able to switch the microphone on. The microphone row hides unless authorized; the Notificaciones section hides
/// when notifications are denied or not determined (quiet states count as granted, as in `missingPermissions`).
/// Screen recording has no dependent setting.
func hiddenSettings(microphone: MicrophoneAccess, notifications: NotificationAccess) -> Set<DependentSetting> {
    var out: Set<DependentSetting> = []
    if microphone != .authorized { out.insert(.microphoneRow) }
    if notifications == .denied || notifications == .notDetermined { out.insert(.notificationsSection) }
    return out
}

/// Whether a recording may capture the microphone: the option is on AND the permission is granted. The stored option is
/// left untouched when the permission is missing; it simply has no effect until the permission is granted.
func shouldCaptureMicrophone(optionOn: Bool, access: MicrophoneAccess) -> Bool { optionOn && access == .authorized }

/// Whether to tell the user that a recording started without the microphone: the option is on, the permission is not
/// granted, and it was not already said during this launch.
func shouldWarnMicrophoneMissing(optionOn: Bool, access: MicrophoneAccess, alreadyWarned: Bool) -> Bool {
    optionOn && access != .authorized && !alreadyWarned
}

/// Ignores a toggle request that arrives within `window` seconds of the previous accepted one.
func shouldAcceptToggle(now: Date, last: Date?, window: TimeInterval) -> Bool {
    guard let last else { return true }
    return now.timeIntervalSince(last) >= window
}
