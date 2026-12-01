import Foundation
import Testing
@testable import ceibo

@Suite struct WindowListTests {
    func w(_ id: UInt32, _ b: String, _ name: String, _ title: String, layer: Int = 0, on: Bool = true) -> LiveWindow {
        LiveWindow(id: id, bundleId: b, appName: name, title: title, layer: layer, onScreen: on)
    }

    @Test func severalWindowsOfOneAppAreOneEntryWithAllWindows() {
        let r = groupWindowsByApp([w(1, "c", "Chrome", "A"), w(2, "c", "Chrome", "B"), w(3, "c", "Chrome", "C")])
        #expect(r.count == 1)
        #expect(r[0].windows.map(\.id) == [1, 2, 3])
    }

    @Test func skipsEmptyTitlesOffScreenAndOtherLayersButKeepsTheApp() {
        let r = groupWindowsByApp([w(1, "c", "Chrome", "  "), w(2, "c", "Chrome", "B", layer: 25), w(3, "c", "Chrome", "C", on: false), w(4, "c", "Chrome", "D")])
        #expect(r.count == 1)
        #expect(r[0].windows.map(\.id) == [4])
    }

    @Test func capsAtFifteenPerApp() {
        let many = (1...20).map { w(UInt32($0), "c", "Chrome", "T\($0)") }
        #expect(groupWindowsByApp(many)[0].windows.count == 15)
        #expect(groupWindowsByApp(many, limit: 2)[0].windows.map(\.id) == [1, 2])
    }

    @Test func sortsByNameAddsKnownAppsAndExcludesOwn() {
        let r = groupWindowsByApp([w(1, "z", "Zed", "x"), w(2, "me", "Ceibo", "s"), w(3, "a", "alpha", "y")],
                                  known: [(bundleId: "m", name: "Mail"), (bundleId: "z", name: "Zed"), (bundleId: "me", name: "Ceibo")],
                                  excluding: "me")
        #expect(r.map(\.name) == ["alpha", "Mail", "Zed"])
        #expect(r.first { $0.bundleId == "m" }?.windows.isEmpty == true)
    }

    @Test func windowIdsFitRecordingTarget() {
        let e = groupWindowsByApp([w(42, "c", "Chrome", "A")])[0]
        #expect(RecordingTarget.window(bundleId: e.bundleId, windowID: e.windows[0].id).string == "c::42")
    }

    @Test func windowTitlesComeNormalizedForDisplay() {
        let r = groupWindowsByApp([w(1, "c", "Chrome", "  Hello\nWorld  ")])
        #expect(r[0].windows == [AppWindow(id: 1, title: "Hello World")])
    }
}
