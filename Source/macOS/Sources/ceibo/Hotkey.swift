import AppKit
import Carbon.HIToolbox

@MainActor
extension RecApp {
    /// Global ⌥⌘R via Carbon (no Accessibility permission). Acts like a left click on the status item.
    func registerHotKey() {
        var spec = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        let handler: EventHandlerUPP = { _, _, userData in
            guard let userData else { return noErr }
            let me = Unmanaged<RecApp>.fromOpaque(userData).takeUnretainedValue()
            MainActor.assumeIsolated { me.toggleRecording() }
            return noErr
        }
        InstallEventHandler(GetApplicationEventTarget(), handler, 1, &spec, Unmanaged.passUnretained(self).toOpaque(), nil)
        let id = EventHotKeyID(signature: OSType(0x72656321), id: 1)
        let status = RegisterEventHotKey(UInt32(kVK_ANSI_R), UInt32(cmdKey | optionKey), id, GetApplicationEventTarget(), 0, &hotKey)
        if status != noErr { NSLog("ceibo: no se pudo registrar el atajo ⌥⌘R (OSStatus \(status))") }
    }
}
