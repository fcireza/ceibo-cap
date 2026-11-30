import AppKit

/// Quality presets. SCRecordingOutput has no bitrate knob, so video quality is
/// controlled through resolution, frame rate and codec; audio through sample rate and channels.
enum VideoResolution: Int, CaseIterable {
    case original = 0, p1080 = 1080, p720 = 720
    var label: String { self == .original ? "Original" : "\(rawValue)p" }
    var maxHeight: Int? { self == .original ? nil : rawValue }
}

enum VideoCodec: String, CaseIterable {
    case h264, hevc
    var label: String { self == .h264 ? "H.264 (compatible)" : "HEVC (archivos más chicos)" }
}

enum AudioQuality: String, CaseIterable {
    case high, medium, low
    var label: String {
        switch self {
        case .high: "Alta (48 kHz estéreo)"
        case .medium: "Media (24 kHz estéreo)"
        case .low: "Baja (16 kHz mono)"
        }
    }
    var shortLabel: String { self == .high ? "alto" : self == .medium ? "medio" : "bajo" }
    var sampleRate: Int { self == .high ? 48000 : self == .medium ? 24000 : 16000 }
    var channels: Int { self == .low ? 1 : 2 }
}

// MARK: preset-begin
/// One-tap bundles of the four fine settings. Alta equals the app defaults.
enum QualityPreset: CaseIterable {
    case small, normal, high
    var label: String {
        switch self {
        case .small: "Pequeña (720p, 15 fps, HEVC)"
        case .normal: "Normal (1080p, 30 fps)"
        case .high: "Alta (resolución original)"
        }
    }
    var resolution: VideoResolution { self == .small ? .p720 : self == .normal ? .p1080 : .original }
    var fps: Int { self == .small ? 15 : 30 }
    var codec: VideoCodec { self == .small ? .hevc : .h264 }
    var audio: AudioQuality { self == .small ? .medium : .high }

    /// Settings caption built from the preset's real values, so it cannot drift from them.
    /// Canonical texts live in Source/contract/ceibo-contract.json (ContractTests checks them).
    var hint: String {
        let size = resolution == .original ? "Resolución original" : resolution.label
        let video = [size, "\(fps) fps", codec == .hevc ? "HEVC" : "H.264"]
        switch self {
        case .small: return (video + ["audio \(audio.shortLabel)"]).joined(separator: " · ") + ". El más liviano."
        case .normal: return (video + ["audio \(audio.shortLabel)"]).joined(separator: " · ") + ". Equilibrado."
        case .high: return video.joined(separator: " · ") + ". ≈10 GB por hora (medido en tu Mac)."
        }
    }

    /// The preset whose four values equal the given ones, or nil when customized.
    static func matching(resolution: VideoResolution, fps: Int, codec: VideoCodec, audio: AudioQuality) -> QualityPreset? {
        allCases.first { $0.resolution == resolution && $0.fps == fps && $0.codec == codec && $0.audio == audio }
    }
}
// MARK: preset-end

/// Output pixel size: keep the aspect ratio, never upscale, always even numbers (encoder requirement).
func outputSize(width: CGFloat, height: CGFloat, maxHeight: Int?) -> (Int, Int) {
    var k: CGFloat = 1
    if let maxHeight, height > CGFloat(maxHeight) { k = CGFloat(maxHeight) / height }
    func even(_ v: CGFloat) -> Int { max(2, Int(v.rounded()) & ~1) }
    return (even(width * k), even(height * k))
}
