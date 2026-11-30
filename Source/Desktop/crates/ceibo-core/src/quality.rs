//! Calidad de video y audio y presets (espejo de main.swift).

use serde::{Deserialize, Serialize};

pub const FPS_VALUES: [u32; 3] = [15, 30, 60];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VideoResolution {
    #[default]
    Original,
    P1080,
    P720,
}

impl VideoResolution {
    pub fn max_height(self) -> Option<u32> {
        match self {
            Self::Original => None,
            Self::P1080 => Some(1080),
            Self::P720 => Some(720),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Original => "Original",
            Self::P1080 => "1080p",
            Self::P720 => "720p",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VideoCodec {
    #[default]
    H264,
    Hevc,
}

impl VideoCodec {
    pub fn label(self) -> &'static str {
        match self {
            Self::H264 => "H.264 (compatible)",
            Self::Hevc => "HEVC (archivos más chicos)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AudioQuality {
    #[default]
    High,
    Medium,
    Low,
}

impl AudioQuality {
    pub fn sample_rate(self) -> u32 {
        match self {
            Self::High => 48_000,
            Self::Medium => 24_000,
            Self::Low => 16_000,
        }
    }

    pub fn channels(self) -> u32 {
        if self == Self::Low {
            1
        } else {
            2
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::High => "Alta (48 kHz estéreo)",
            Self::Medium => "Media (24 kHz estéreo)",
            Self::Low => "Baja (16 kHz mono)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityPreset {
    Small,
    Normal,
    High,
}

impl QualityPreset {
    pub const ALL: [QualityPreset; 3] = [Self::Small, Self::Normal, Self::High];

    pub fn label(self) -> &'static str {
        match self {
            Self::Small => "Pequeña (720p, 15 fps, HEVC)",
            Self::Normal => "Normal (1080p, 30 fps)",
            Self::High => "Alta (resolución original)",
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            Self::Small => "Pequeña",
            Self::Normal => "Normal",
            Self::High => "Alta",
        }
    }

    pub fn resolution(self) -> VideoResolution {
        match self {
            Self::Small => VideoResolution::P720,
            Self::Normal => VideoResolution::P1080,
            Self::High => VideoResolution::Original,
        }
    }

    pub fn fps(self) -> u32 {
        if self == Self::Small {
            15
        } else {
            30
        }
    }

    pub fn codec(self) -> VideoCodec {
        if self == Self::Small {
            VideoCodec::Hevc
        } else {
            VideoCodec::H264
        }
    }

    pub fn audio(self) -> AudioQuality {
        if self == Self::Small {
            AudioQuality::Medium
        } else {
            AudioQuality::High
        }
    }

    /// El preset cuyos cuatro valores coinciden, o `None` si está personalizado.
    pub fn matching(
        resolution: VideoResolution,
        fps: u32,
        codec: VideoCodec,
        audio: AudioQuality,
    ) -> Option<QualityPreset> {
        Self::ALL.into_iter().find(|p| {
            p.resolution() == resolution
                && p.fps() == fps
                && p.codec() == codec
                && p.audio() == audio
        })
    }
}

/// Tamaño de salida: mantiene la proporción, nunca agranda y siempre usa números pares (mínimo 2).
pub fn output_size(width: u32, height: u32, max_height: Option<u32>) -> (u32, u32) {
    let k = match max_height {
        Some(max) if height > max => f64::from(max) / f64::from(height),
        _ => 1.0,
    };
    let even = |v: u32| ((f64::from(v) * k).round() as u32 & !1).max(2);
    (even(width), even(height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolution_caps_and_labels() {
        assert_eq!(VideoResolution::Original.max_height(), None);
        assert_eq!(VideoResolution::P1080.max_height(), Some(1080));
        assert_eq!(VideoResolution::P720.max_height(), Some(720));
        assert_eq!(VideoResolution::Original.label(), "Original");
        assert_eq!(VideoResolution::P1080.label(), "1080p");
        assert_eq!(VideoResolution::P720.label(), "720p");
    }

    #[test]
    fn codec_labels() {
        assert_eq!(VideoCodec::H264.label(), "H.264 (compatible)");
        assert_eq!(VideoCodec::Hevc.label(), "HEVC (archivos más chicos)");
    }

    #[test]
    fn audio_values_and_labels() {
        assert_eq!(AudioQuality::High.sample_rate(), 48_000);
        assert_eq!(AudioQuality::Medium.sample_rate(), 24_000);
        assert_eq!(AudioQuality::Low.sample_rate(), 16_000);
        assert_eq!(AudioQuality::High.channels(), 2);
        assert_eq!(AudioQuality::Medium.channels(), 2);
        assert_eq!(AudioQuality::Low.channels(), 1);
        assert_eq!(AudioQuality::High.label(), "Alta (48 kHz estéreo)");
        assert_eq!(AudioQuality::Medium.label(), "Media (24 kHz estéreo)");
        assert_eq!(AudioQuality::Low.label(), "Baja (16 kHz mono)");
    }

    #[test]
    fn presets_have_swift_values() {
        use QualityPreset::*;
        assert_eq!(
            (
                Small.resolution(),
                Small.fps(),
                Small.codec(),
                Small.audio()
            ),
            (
                VideoResolution::P720,
                15,
                VideoCodec::Hevc,
                AudioQuality::Medium
            )
        );
        assert_eq!(
            (
                Normal.resolution(),
                Normal.fps(),
                Normal.codec(),
                Normal.audio()
            ),
            (
                VideoResolution::P1080,
                30,
                VideoCodec::H264,
                AudioQuality::High
            )
        );
        assert_eq!(
            (High.resolution(), High.fps(), High.codec(), High.audio()),
            (
                VideoResolution::Original,
                30,
                VideoCodec::H264,
                AudioQuality::High
            )
        );
    }

    #[test]
    fn preset_labels() {
        assert_eq!(QualityPreset::Small.label(), "Pequeña (720p, 15 fps, HEVC)");
        assert_eq!(QualityPreset::Normal.label(), "Normal (1080p, 30 fps)");
        assert_eq!(QualityPreset::High.label(), "Alta (resolución original)");
        assert_eq!(QualityPreset::Small.short_name(), "Pequeña");
        assert_eq!(QualityPreset::Normal.short_name(), "Normal");
        assert_eq!(QualityPreset::High.short_name(), "Alta");
    }

    #[test]
    fn matching_finds_each_preset_and_none_when_custom() {
        for p in QualityPreset::ALL {
            assert_eq!(
                QualityPreset::matching(p.resolution(), p.fps(), p.codec(), p.audio()),
                Some(p)
            );
        }
        assert_eq!(
            QualityPreset::matching(
                VideoResolution::Original,
                60,
                VideoCodec::H264,
                AudioQuality::High
            ),
            None
        );
    }

    #[test]
    fn output_size_without_cap_keeps_size() {
        assert_eq!(output_size(2560, 1440, None), (2560, 1440));
    }

    #[test]
    fn output_size_scales_down_keeping_aspect() {
        assert_eq!(output_size(2560, 1440, Some(1080)), (1920, 1080));
        assert_eq!(output_size(3840, 2160, Some(720)), (1280, 720));
    }

    #[test]
    fn output_size_never_upscales() {
        assert_eq!(output_size(1280, 720, Some(1080)), (1280, 720));
        assert_eq!(output_size(1920, 1080, Some(1080)), (1920, 1080));
    }

    #[test]
    fn output_size_is_even_with_minimum_two() {
        assert_eq!(output_size(1281, 721, None), (1280, 720));
        assert_eq!(output_size(1, 1, None), (2, 2));
        assert_eq!(output_size(10, 4000, Some(720)), (2, 720));
    }
}
