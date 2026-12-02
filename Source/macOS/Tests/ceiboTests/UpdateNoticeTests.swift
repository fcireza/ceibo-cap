import Testing
@testable import ceibo

@Suite struct UpdateNoticeTests {
    @Test func newerVersionShowsTheItem() {
        #expect(UpdateNotice.found("0.9.3", running: "0.9.2") == .pending(version: "0.9.3"))
        #expect(UpdateNotice.pending(version: "1.0.0").menuVersion(running: "0.9.2", isRecording: false) == "1.0.0")
    }
    @Test func equalVersionHidesTheItem() {
        #expect(UpdateNotice.found("0.9.2", running: "0.9.2") == .none)
        #expect(!UpdateNotice.isNewer(found: "1.0", than: "1.0.0"))
        // After installing, the new launch runs the found version: the item disappears.
        #expect(UpdateNotice.pending(version: "0.9.3").menuVersion(running: "0.9.3", isRecording: false) == nil)
    }
    @Test func olderVersionHidesTheItem() {
        #expect(UpdateNotice.found("0.9.1", running: "0.9.2") == .none)
        #expect(UpdateNotice.pending(version: "0.8.9").menuVersion(running: "0.9.2", isRecording: false) == nil)
    }
    @Test func comparesNumericallyNotLexically() {
        #expect(UpdateNotice.isNewer(found: "0.9.10", than: "0.9.2"))
        #expect(!UpdateNotice.isNewer(found: "0.9.2", than: "0.9.10"))
        #expect(UpdateNotice.isNewer(found: "1.0.1", than: "1.0"))
        #expect(UpdateNotice.isNewer(found: "v0.10.0", than: "0.9.99"))
    }
    @Test func malformedVersionsNeverShowTheItem() {
        for bad in ["", "abc", "1..2", "1.2.", "1.2-beta", " ", "1.x"] {
            #expect(!UpdateNotice.isNewer(found: bad, than: "0.9.2"), "\(bad)")
            #expect(!UpdateNotice.isNewer(found: "9.9.9", than: bad), "\(bad)")
            #expect(UpdateNotice.found(bad, running: "0.9.2") == .none, "\(bad)")
        }
    }
    @Test func hiddenWhileRecording() {
        #expect(UpdateNotice.pending(version: "1.0.0").menuVersion(running: "0.9.2", isRecording: true) == nil)
        #expect(UpdateNotice.none.menuVersion(running: "0.9.2", isRecording: false) == nil)
    }
    @Test func titleAndAccessibilityLabel() {
        #expect(UpdateNotice.title("0.10.0") == "Actualizar a 0.10.0")
        #expect(UpdateNotice.accessibilityLabel("0.10.0") == "Actualizar a 0.10.0, versión nueva")
    }
    @Test func foundSetsOnlyWhenNewer() {
        #expect(UpdateNotice.afterFound(version: "0.9.10", running: "0.9.2") == .pending(version: "0.9.10"))
        #expect(UpdateNotice.afterFound(version: "0.9.2", running: "0.9.2") == .none)
        #expect(UpdateNotice.afterFound(version: "1.x", running: "0.9.2") == .none)
    }
    @Test func notFoundClears() {
        #expect(UpdateNotice.afterNotFound() == .none)
    }
    @Test func failedCycleKeepsThePendingVersion() {
        let p = UpdateNotice.pending(version: "0.9.3")
        #expect(UpdateNotice.afterCycle(current: p, running: "0.9.3", failed: true) == p)
        #expect(UpdateNotice.afterCycle(current: p, running: "0.9.2", failed: true) == p)
    }
    @Test func finishedCycleDropsOnlyAStaleVersion() {
        let p = UpdateNotice.pending(version: "0.9.10")
        #expect(UpdateNotice.afterCycle(current: p, running: "0.9.2", failed: false) == p)
        #expect(UpdateNotice.afterCycle(current: p, running: "0.9.10", failed: false) == .none)
        #expect(UpdateNotice.afterCycle(current: p, running: "0.10.0", failed: false) == .none)
        #expect(UpdateNotice.afterCycle(current: .pending(version: "bad"), running: "0.9.2", failed: false) == .none)
        #expect(UpdateNotice.afterCycle(current: .none, running: "0.9.2", failed: false) == .none)
    }
}
