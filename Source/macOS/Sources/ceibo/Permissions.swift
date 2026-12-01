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
