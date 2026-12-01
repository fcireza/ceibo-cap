import AppKit
import Carbon.HIToolbox

/// The global shortcut, stored as the symbol string the design uses: modifiers in the order ⌃⌥⇧⌘
/// followed by one key (a letter, a digit or F1–F12), for example "⌥⌘R".
struct Shortcut: Equatable {
    struct Modifiers: OptionSet {
        let rawValue: Int
        static let control = Modifiers(rawValue: 1)
        static let option = Modifiers(rawValue: 2)
        static let shift = Modifiers(rawValue: 4)
        static let command = Modifiers(rawValue: 8)
    }

    enum Problem: Equatable { case needsModifier, reserved }

    var modifiers: Modifiers
    /// "A"…"Z", "0"…"9" or "F1"…"F12".
    var keyName: String

    /// Default for macOS; the contract (`settings.shortcut.defaultByOs.macos`) is checked in tests.
    static let `default` = Shortcut(modifiers: [.option, .command], keyName: "R")

    private static let symbols: [(Modifiers, Character)] =
        [(.control, "⌃"), (.option, "⌥"), (.shift, "⇧"), (.command, "⌘")]

    /// Combinations macOS reserves for itself (⌘ plus the key, no other modifier). Kept tiny on purpose:
    /// ⌘Q quits the app, ⌘W closes the window, ⌘H hides the app, ⌘M minimizes the window.
    /// ⌘Space (Spotlight) is also taken but Space is not an allowed key here.
    static let reserved: [Shortcut] = ["Q", "W", "H", "M"].map { Shortcut(modifiers: [.command], keyName: $0) }

    /// US layout key codes (kVK_ANSI_* are physical positions, so on other layouts the key is the one in that position).
    private static let keyCodes: [String: Int] = [
        "A": kVK_ANSI_A, "B": kVK_ANSI_B, "C": kVK_ANSI_C, "D": kVK_ANSI_D, "E": kVK_ANSI_E, "F": kVK_ANSI_F,
        "G": kVK_ANSI_G, "H": kVK_ANSI_H, "I": kVK_ANSI_I, "J": kVK_ANSI_J, "K": kVK_ANSI_K, "L": kVK_ANSI_L,
        "M": kVK_ANSI_M, "N": kVK_ANSI_N, "O": kVK_ANSI_O, "P": kVK_ANSI_P, "Q": kVK_ANSI_Q, "R": kVK_ANSI_R,
        "S": kVK_ANSI_S, "T": kVK_ANSI_T, "U": kVK_ANSI_U, "V": kVK_ANSI_V, "W": kVK_ANSI_W, "X": kVK_ANSI_X,
        "Y": kVK_ANSI_Y, "Z": kVK_ANSI_Z,
        "0": kVK_ANSI_0, "1": kVK_ANSI_1, "2": kVK_ANSI_2, "3": kVK_ANSI_3, "4": kVK_ANSI_4,
        "5": kVK_ANSI_5, "6": kVK_ANSI_6, "7": kVK_ANSI_7, "8": kVK_ANSI_8, "9": kVK_ANSI_9,
        "F1": kVK_F1, "F2": kVK_F2, "F3": kVK_F3, "F4": kVK_F4, "F5": kVK_F5, "F6": kVK_F6,
        "F7": kVK_F7, "F8": kVK_F8, "F9": kVK_F9, "F10": kVK_F10, "F11": kVK_F11, "F12": kVK_F12,
    ]

    init(modifiers: Modifiers, keyName: String) {
        self.modifiers = modifiers
        self.keyName = keyName.uppercased()
    }

    /// Parses "⌥⌘R" (modifiers in any order, then the key). Nil when the text is not a well-formed shortcut.
    init?(_ text: String) {
        var mods: Modifiers = []
        var rest = Substring(text)
        while let c = rest.first, let m = Shortcut.symbols.first(where: { $0.1 == c })?.0 {
            if mods.contains(m) { return nil }
            mods.insert(m)
            rest = rest.dropFirst()
        }
        let name = rest.uppercased()
        guard Shortcut.keyCodes[name] != nil else { return nil }
        self.init(modifiers: mods, keyName: name)
    }

    /// Symbol string, modifiers in the order ⌃⌥⇧⌘.
    var formatted: String {
        String(Shortcut.symbols.filter { modifiers.contains($0.0) }.map(\.1)) + keyName
    }

    /// Carbon virtual key code (US layout).
    var keyCode: UInt32 { UInt32(Shortcut.keyCodes[keyName] ?? kVK_ANSI_R) }

    /// Carbon modifier mask for RegisterEventHotKey.
    var carbonModifiers: UInt32 {
        var m = 0
        if modifiers.contains(.control) { m |= controlKey }
        if modifiers.contains(.option) { m |= optionKey }
        if modifiers.contains(.shift) { m |= shiftKey }
        if modifiers.contains(.command) { m |= cmdKey }
        return UInt32(m)
    }

    /// Nil when usable; at least one of ⌘ ⌥ ⌃ is required (⇧ alone types a character).
    var problem: Problem? {
        if modifiers.isDisjoint(with: [.command, .option, .control]) { return .needsModifier }
        if Shortcut.reserved.contains(self) { return .reserved }
        return nil
    }

    /// Builds a shortcut from a key-down: flags and key code (US layout table first), falling back to the typed character.
    init?(flags: NSEvent.ModifierFlags, keyCode: Int, charactersIgnoringModifiers: String?) {
        var mods: Modifiers = []
        if flags.contains(.control) { mods.insert(.control) }
        if flags.contains(.option) { mods.insert(.option) }
        if flags.contains(.shift) { mods.insert(.shift) }
        if flags.contains(.command) { mods.insert(.command) }
        if let name = Shortcut.keyCodes.first(where: { $0.value == keyCode })?.key {
            self.init(modifiers: mods, keyName: name)
        } else if let c = charactersIgnoringModifiers?.uppercased(), Shortcut.keyCodes[c] != nil {
            self.init(modifiers: mods, keyName: c)
        } else {
            return nil
        }
    }

    init?(event: NSEvent) {
        self.init(flags: event.modifierFlags, keyCode: Int(event.keyCode), charactersIgnoringModifiers: event.charactersIgnoringModifiers)
    }
}

/// Menu display of the saved shortcut. The global hotkey stays Carbon; these values only let NSMenu draw the
/// shortcut at the right of the item (and run it while the menu is open).
extension Shortcut {
    /// NSMenuItem.keyEquivalent: letters lowercase, digits as is, F1–F12 as the NSF1FunctionKey… characters.
    /// Nil for anything else (never a multi-character string, which NSMenuItem would take as a literal key).
    var menuKeyEquivalent: String? {
        let k = keyName.uppercased()
        if k.count == 1, let c = k.unicodeScalars.first, c.isASCII {
            if (65...90).contains(c.value) { return k.lowercased() }
            if (48...57).contains(c.value) { return k }
            return nil
        }
        if k.hasPrefix("F"), let n = Int(k.dropFirst()), (1...12).contains(n), String(n) == String(k.dropFirst()),
           let scalar = Unicode.Scalar(UInt32(NSF1FunctionKey) + UInt32(n - 1)) {
            return String(Character(scalar))
        }
        return nil
    }

    /// NSMenuItem.keyEquivalentModifierMask for the saved modifiers.
    var menuModifierMask: NSEvent.ModifierFlags {
        var m: NSEvent.ModifierFlags = []
        if modifiers.contains(.control) { m.insert(.control) }
        if modifiers.contains(.option) { m.insert(.option) }
        if modifiers.contains(.shift) { m.insert(.shift) }
        if modifiers.contains(.command) { m.insert(.command) }
        return m
    }
}
