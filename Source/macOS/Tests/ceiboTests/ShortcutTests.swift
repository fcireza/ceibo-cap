import AppKit
import Carbon.HIToolbox
import Foundation
import Testing
@testable import ceibo

@Suite struct ShortcutTests {
    @Test func roundTripsSeveralCombos() throws {
        for s in ["⌥⌘R", "⌃⌥⇧⌘F12", "⌃A", "⇧⌘7", "⌥F1", "⌃⌥Z"] {
            let p = try #require(Shortcut(s))
            #expect(p.formatted == s)
        }
    }

    @Test func formatsModifiersInCanonicalOrder() throws {
        #expect(try #require(Shortcut("⌘⌥R")).formatted == "⌥⌘R")
        #expect(Shortcut(modifiers: [.command, .control], keyName: "k").formatted == "⌃⌘K")
    }

    @Test func rejectsMalformedText() {
        for s in ["", "⌥⌘", "⌥⌘RR", "⌥⌥R", "⌥⌘F13", "⌥⌘-", "⌥ ⌘R", "Ctrl+Alt+R"] {
            #expect(Shortcut(s) == nil, "\(s)")
        }
    }

    @Test func mapsToCarbon() throws {
        let d = Shortcut.default
        #expect(d.keyCode == UInt32(kVK_ANSI_R))
        #expect(d.carbonModifiers == UInt32(cmdKey | optionKey))
        #expect(try #require(Shortcut("⌃⇧F5")).keyCode == UInt32(kVK_F5))
        #expect(try #require(Shortcut("⌃⇧F5")).carbonModifiers == UInt32(controlKey | shiftKey))
        #expect(try #require(Shortcut("⌥3")).keyCode == UInt32(kVK_ANSI_3))
    }

    @Test func validation() {
        #expect(Shortcut("⌥⌘R")?.problem == nil)
        #expect(Shortcut("⌃A")?.problem == nil)
        #expect(Shortcut("R")?.problem == .needsModifier)
        #expect(Shortcut("⇧R")?.problem == .needsModifier)
        #expect(Shortcut("F5")?.problem == .needsModifier)
        #expect(Shortcut("⌘Q")?.problem == .reserved)
        #expect(Shortcut("⌘W")?.problem == .reserved)
        #expect(Shortcut("⌥⌘Q")?.problem == nil)
    }

    @Test func buildsFromEventValues() throws {
        let s = try #require(Shortcut(flags: [.command, .option], keyCode: kVK_ANSI_R, charactersIgnoringModifiers: "r"))
        #expect(s == Shortcut.default)
        #expect(Shortcut(flags: [.command, .capsLock], keyCode: kVK_ANSI_1, charactersIgnoringModifiers: "1")?.formatted == "⌘1")
        #expect(Shortcut(flags: [.control], keyCode: kVK_F3, charactersIgnoringModifiers: nil)?.formatted == "⌃F3")
        #expect(Shortcut(flags: [.command], keyCode: kVK_Space, charactersIgnoringModifiers: " ") == nil)
        #expect(Shortcut(flags: [.command], keyCode: kVK_Escape, charactersIgnoringModifiers: "\u{1B}") == nil)
    }

    @Test func defaultMatchesTheContract() throws {
        let url = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("contract/ceibo-contract.json")
        let c = try #require(try JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
        let settings = try #require(c["settings"] as? [String: Any])
        let sc = try #require(settings["shortcut"] as? [String: Any])
        let byOs = try #require(sc["defaultByOs"] as? [String: String])
        let mac = try #require(byOs["macos"])
        #expect(Shortcut.default.formatted == mac)
        #expect(Shortcut(mac) == Shortcut.default)
    }
}

@Suite struct ShortcutMenuTests {
    @Test func defaultMapsToOptionCommandR() {
        let d = Shortcut.default
        #expect(d.menuKeyEquivalent == "r")
        #expect(d.menuModifierMask == [.option, .command])
    }

    @Test func lettersAreLowercaseAndDigitsStay() throws {
        #expect(try #require(Shortcut("⌃K")).menuKeyEquivalent == "k")
        #expect(try #require(Shortcut("⇧⌘7")).menuKeyEquivalent == "7")
        #expect(try #require(Shortcut("⌃⌥⇧⌘A")).menuModifierMask == [.control, .option, .shift, .command])
    }

    @Test func functionKeysUseTheFunctionKeyCharacters() throws {
        for n in 1...12 {
            let s = try #require(Shortcut("⌥F\(n)"))
            let scalar = try #require(Unicode.Scalar(UInt32(NSF1FunctionKey) + UInt32(n - 1)))
            #expect(s.menuKeyEquivalent == String(Character(scalar)))
        }
        #expect(try #require(Shortcut("⌥F1")).menuKeyEquivalent == String(Character(Unicode.Scalar(UInt32(NSF1FunctionKey))!)))
    }

    @Test func anythingElseHasNoMenuKey() {
        for name in ["", "ESC", "F0", "F13", "F01", "FF", "AB", "12", "-", "é", "RETURN", "F1F"] {
            #expect(Shortcut(modifiers: [.command], keyName: name).menuKeyEquivalent == nil, "\(name)")
        }
    }

    @Test func existingFormattingIsUnchanged() throws {
        #expect(try #require(Shortcut("⌘⌥R")).formatted == "⌥⌘R")
    }
}
