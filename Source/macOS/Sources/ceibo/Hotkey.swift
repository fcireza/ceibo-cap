import AppKit
import Carbon.HIToolbox

@MainActor
extension RecApp {
    /// Registers the saved global shortcut at launch (default ⌥⌘R). Acts like a left click on the status item.
    func registerHotKey() {
        if !registerHotKey(Prefs.shortcut) { NSLog("ceibo: no se pudo registrar el atajo \(Prefs.shortcut.formatted)") }
    }

    /// Registers `shortcut` through Carbon (no Accessibility permission). The new hotkey is registered before the old
    /// one is released, so when macOS refuses it (e.g. eventHotKeyExistsErr) the previous shortcut keeps working.
    /// Returns false on failure.
    @discardableResult
    func registerHotKey(_ shortcut: Shortcut) -> Bool {
        if !hotKeyHandlerInstalled {
            var spec = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
            let handler: EventHandlerUPP = { _, _, userData in
                guard let userData else { return noErr }
                let me = Unmanaged<RecApp>.fromOpaque(userData).takeUnretainedValue()
                MainActor.assumeIsolated { me.toggleRecording() }
                return noErr
            }
            InstallEventHandler(GetApplicationEventTarget(), handler, 1, &spec, Unmanaged.passUnretained(self).toOpaque(), nil)
            hotKeyHandlerInstalled = true
        }
        if hotKey != nil, registeredShortcut == shortcut { return true }
        var ref: EventHotKeyRef?
        let id = EventHotKeyID(signature: OSType(0x72656321), id: 1)
        let status = RegisterEventHotKey(shortcut.keyCode, shortcut.carbonModifiers, id, GetApplicationEventTarget(), 0, &ref)
        guard status == noErr, let ref else {
            NSLog("ceibo: RegisterEventHotKey falló para \(shortcut.formatted) (OSStatus \(status))")
            return false
        }
        if let old = hotKey { UnregisterEventHotKey(old) }
        hotKey = ref
        registeredShortcut = shortcut
        return true
    }
}
