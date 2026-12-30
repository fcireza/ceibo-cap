import Foundation
import Testing
@testable import ceibo

@Suite struct RecordingTargetTests {
    @Test func screenAndApp() {
        #expect(RecordingTarget("screen") == .screen)
        #expect(RecordingTarget("com.google.Chrome") == .app("com.google.Chrome"))
        #expect(RecordingTarget.screen.string == "screen")
        #expect(RecordingTarget.app("com.apple.Safari").string == "com.apple.Safari")
    }

    @Test func window() {
        #expect(RecordingTarget("com.google.Chrome::123") == .window(bundleId: "com.google.Chrome", windowID: 123))
        #expect(RecordingTarget.window(bundleId: "com.google.Chrome", windowID: 123).string == "com.google.Chrome::123")
        #expect(RecordingTarget.window(bundleId: "a.b", windowID: 7).bundleId == "a.b")
        #expect(RecordingTarget.app("a.b").bundleId == "a.b")
        #expect(RecordingTarget.screen.bundleId == nil)
    }

    @Test func malformed() {
        for s in ["", "::5", "a.b::", "a.b::x", "a.b::-1", "a.b::99999999999", "::"] {
            #expect(RecordingTarget(s) == nil, "\(s)")
        }
    }

    @Test func roundTrip() {
        for t in [RecordingTarget.screen, .app("x.y"), .window(bundleId: "x.y", windowID: 4294967295)] {
            #expect(RecordingTarget(t.string) == t)
        }
    }

    @Test func menuTitles() {
        #expect(windowMenuTitle("") == nil)
        #expect(windowMenuTitle("   ") == nil)
        #expect(windowMenuTitle(" Inbox ") == "Inbox")
        #expect(windowMenuTitle("a\nb") == "a b")
        let long = String(repeating: "x", count: 100)
        let t = windowMenuTitle(long)
        #expect(t?.count == 60)
        #expect(t?.hasSuffix("…") == true)
        #expect(windowMenuTitle(String(repeating: "x", count: 60))?.count == 60)
    }

    @Test func recordsTheDisplayUnderThePointer() {
        let displays: [UInt32] = [1, 5, 9]
        #expect(displayToRecord(displays, id: { $0 }, pointed: 5) == 5)
        #expect(displayToRecord(displays, id: { $0 }, pointed: 7) == 1)
        #expect(displayToRecord(displays, id: { $0 }, pointed: nil) == 1)
        #expect(displayToRecord([], id: { $0 }, pointed: 5) == nil)
    }
}
