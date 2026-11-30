import Foundation
import Testing
@testable import ceibo

/// Reads Source/contract/ceibo-contract.json (shared with Rust and JS) relative to this file.
private func contract() throws -> [String: Any] {
    let url = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent()  // ceiboTests/, Tests/
        .deletingLastPathComponent().deletingLastPathComponent()  // Source/macOS, Source
        .appendingPathComponent("contract/ceibo-contract.json")
    let object = try JSONSerialization.jsonObject(with: Data(contentsOf: url))
    return try #require(object as? [String: Any])
}

private func resolutionKey(_ r: VideoResolution) -> String {
    switch r {
    case .original: "original"
    case .p1080: "p1080"
    case .p720: "p720"
    }
}

@Suite struct ContractTests {
    @Test func presetsMatchTheContract() throws {
        let presets = try #require(try contract()["presets"] as? [String: [String: Any]])
        let ids: [QualityPreset: String] = [.small: "small", .normal: "normal", .high: "high"]
        #expect(presets.count == QualityPreset.allCases.count)
        for p in QualityPreset.allCases {
            let id = try #require(ids[p])
            let e = try #require(presets[id])
            #expect(p.label == e["label"] as? String, "\(id) label")
            #expect(resolutionKey(p.resolution) == e["resolution"] as? String, "\(id) resolution")
            #expect(p.fps == e["fps"] as? Int, "\(id) fps")
            #expect(p.codec.rawValue == e["codec"] as? String, "\(id) codec")
            #expect(p.audio.rawValue == e["audio"] as? String, "\(id) audio")
            #expect(p.hint == e["hint"] as? String, "\(id) hint")
        }
    }

    @Test func qualitiesMatchTheContract() throws {
        let c = try contract()
        let res = try #require(c["resolutions"] as? [String: [String: Any]])
        for r in VideoResolution.allCases {
            let e = try #require(res[resolutionKey(r)])
            #expect(r.label == e["label"] as? String)
            #expect(r.maxHeight == e["maxHeight"] as? Int)
        }
        let codecs = try #require(c["codecs"] as? [String: [String: Any]])
        for k in VideoCodec.allCases {
            #expect(k.label == codecs[k.rawValue]?["label"] as? String)
        }
        let audio = try #require(c["audioQualities"] as? [String: [String: Any]])
        for a in AudioQuality.allCases {
            let e = try #require(audio[a.rawValue])
            #expect(a.label == e["label"] as? String)
            #expect(a.sampleRate == e["sampleRate"] as? Int)
            #expect(a.channels == e["channels"] as? Int)
        }
    }

    @Test func alertsAndAppearanceMatchTheContract() throws {
        let c = try contract()
        let alerts = try #require(c["alerts"] as? [String: Any])
        #expect(Int64(lowDiskThresholdBytes) == (alerts["lowDiskBytes"] as? NSNumber)?.int64Value)
        let big = try #require(alerts["bigFileGb"] as? [String: Any])
        #expect(big["options"] as? [Int] == [2, 5, 10])
        #expect(big["default"] as? Int == 5)
        let appearance = try #require(c["appearance"] as? [String: Any])
        #expect(appearance["values"] as? [String] == Appearance.allCases.map(\.rawValue))
        #expect(appearance["default"] as? String == "auto")
        #expect(c["customHint"] as? String == "Personalizada: elegiste valores de video o audio a mano.")
    }
}
