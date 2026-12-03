//! Claves de `ceibo-app settings set <clave> <valor>`: validan la entrada y la aplican a los ajustes.

use crate::folder_picker::validate_save_dir;
use ceibo_core::quality::{AudioQuality, QualityPreset, VideoCodec, VideoResolution, FPS_VALUES};
use ceibo_core::settings::{Appearance, Settings, BIG_GB_VALUES};
use ceibo_core::shortcut::parse_shortcut;

fn parse_bool(value: &str) -> Result<bool, String> {
    match value.to_lowercase().as_str() {
        "on" | "true" | "yes" | "si" | "sí" | "1" => Ok(true),
        "off" | "false" | "no" | "0" => Ok(false),
        _ => Err(format!("Valor inválido «{value}»: usa on u off")),
    }
}

fn parse_choice(value: &str, allowed: &[u32], key: &str) -> Result<u32, String> {
    value
        .parse::<u32>()
        .ok()
        .filter(|n| allowed.contains(n))
        .ok_or_else(|| {
            let list: Vec<String> = allowed.iter().map(u32::to_string).collect();
            format!(
                "Valor inválido «{value}» para {key}: usa {}",
                list.join(", ")
            )
        })
}

fn invalid(value: &str, key: &str, options: &str) -> String {
    format!("Valor inválido «{value}» para {key}: usa {options}")
}

/// Aplica `clave valor` a los ajustes validando la entrada.
pub fn apply_setting(settings: &mut Settings, key: &str, value: &str) -> Result<(), String> {
    match key {
        "quality" => {
            let preset = match value {
                "small" => QualityPreset::Small,
                "normal" => QualityPreset::Normal,
                "high" => QualityPreset::High,
                _ => return Err(invalid(value, key, "small, normal, high")),
            };
            settings.apply_preset(preset);
        }
        "resolution" => {
            settings.resolution = match value {
                "original" => VideoResolution::Original,
                "1080" => VideoResolution::P1080,
                "720" => VideoResolution::P720,
                _ => return Err(invalid(value, key, "original, 1080, 720")),
            }
        }
        "fps" => settings.fps = parse_choice(value, &FPS_VALUES, key)?,
        "codec" => {
            settings.codec = match value {
                "h264" => VideoCodec::H264,
                "hevc" => VideoCodec::Hevc,
                _ => return Err(invalid(value, key, "h264, hevc")),
            }
        }
        "audio" => {
            settings.audio = match value {
                "high" => AudioQuality::High,
                "medium" => AudioQuality::Medium,
                "low" => AudioQuality::Low,
                _ => return Err(invalid(value, key, "high, medium, low")),
            }
        }
        "system-audio" => settings.system_audio = parse_bool(value)?,
        "mic" => settings.mic = parse_bool(value)?,
        "notify-saved" => settings.notify_saved = parse_bool(value)?,
        "notify-start" => settings.notify_start = parse_bool(value)?,
        "notify-disk" => settings.notify_disk = parse_bool(value)?,
        "notify-big" => settings.notify_big = parse_bool(value)?,
        "notify-big-gb" => settings.notify_big_gb = parse_choice(value, &BIG_GB_VALUES, key)?,
        "launch-at-login" => settings.launch_at_login = parse_bool(value)?,
        "auto-update" => settings.auto_update = parse_bool(value)?,
        "reveal-on-stop" => settings.reveal_on_stop = parse_bool(value)?,
        "experimental" => settings.experimental = parse_bool(value)?,
        "shortcut" => {
            settings.shortcut = parse_shortcut(value)
                .map_err(|e| format!("Valor inválido «{value}» para {key}: {e}"))?
                .to_string();
        }
        // «Guardar en»: la misma regla que la ventana de Ajustes (`validate_save_dir`): ruta completa
        // o vacío (vuelve a la carpeta por defecto). No se prueba la carpeta ni se crea.
        "save-dir" => settings.save_dir = validate_save_dir(value)?,
        "appearance" => {
            settings.appearance = match value {
                "light" => Appearance::Light,
                "auto" => Appearance::Auto,
                "dark" => Appearance::Dark,
                _ => return Err(invalid(value, key, "light, auto, dark")),
            }
        }
        _ => return Err(format!("Clave desconocida: {key}.")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_setting_valid_values() {
        let mut s = Settings::default();
        apply_setting(&mut s, "quality", "small").expect("quality");
        assert_eq!(s.preset(), Some(QualityPreset::Small));
        apply_setting(&mut s, "resolution", "1080").expect("res");
        apply_setting(&mut s, "fps", "60").expect("fps");
        apply_setting(&mut s, "codec", "hevc").expect("codec");
        apply_setting(&mut s, "audio", "low").expect("audio");
        assert_eq!(
            (s.resolution, s.fps, s.codec, s.audio),
            (
                VideoResolution::P1080,
                60,
                VideoCodec::Hevc,
                AudioQuality::Low
            )
        );
        apply_setting(&mut s, "system-audio", "off").expect("sa");
        apply_setting(&mut s, "mic", "on").expect("mic");
        apply_setting(&mut s, "notify-saved", "no").expect("n");
        apply_setting(&mut s, "notify-start", "sí").expect("n");
        apply_setting(&mut s, "notify-disk", "off").expect("n");
        apply_setting(&mut s, "notify-big", "off").expect("n");
        apply_setting(&mut s, "notify-big-gb", "10").expect("gb");
        apply_setting(&mut s, "launch-at-login", "on").expect("l");
        assert!(s.reveal_on_stop);
        apply_setting(&mut s, "reveal-on-stop", "off").expect("r");
        assert!(!s.reveal_on_stop);
        apply_setting(&mut s, "appearance", "dark").expect("a");
        assert_eq!(s.appearance, Appearance::Dark);
        assert!(apply_setting(&mut s, "appearance", "neon").is_err());
        assert!(!s.system_audio && s.mic && !s.notify_saved && s.notify_start);
        assert!(!s.notify_disk && !s.notify_big && s.launch_at_login);
        assert_eq!(s.notify_big_gb, 10);
        apply_setting(&mut s, "shortcut", "shift+ctrl+k").expect("shortcut");
        assert_eq!(s.shortcut, "Ctrl+Shift+K");
        apply_setting(&mut s, "save-dir", " /media/a/Videos ").expect("save-dir");
        assert_eq!(s.save_dir, "/media/a/Videos");
        apply_setting(&mut s, "save-dir", "D:\\Videos").expect("save-dir windows");
        assert_eq!(s.save_dir, "D:\\Videos");
        apply_setting(&mut s, "save-dir", "").expect("reset");
        assert_eq!(s.save_dir, "");
        assert!(!s.experimental);
        apply_setting(&mut s, "experimental", "on").expect("exp");
        assert!(s.experimental);
        apply_setting(&mut s, "experimental", "false").expect("exp");
        assert!(!s.experimental);
    }

    #[test]
    fn apply_setting_rejects_invalid_and_leaves_settings_unchanged() {
        for (k, v) in [
            ("quality", "ultra"),
            ("resolution", "4k"),
            ("fps", "24"),
            ("codec", "vp9"),
            ("audio", "ultra"),
            ("mic", "quizás"),
            ("reveal-on-stop", "quizás"),
            ("experimental", "quizás"),
            ("notify-big-gb", "3"),
            ("shortcut", "R"),
            ("shortcut", "Shift+R"),
            ("shortcut", "Ctrl+F13"),
            ("save-dir", "Videos"),
            ("save-dir", "./Videos"),
            ("save-dir", "C:Videos"),
            ("nada", "on"),
        ] {
            let mut s = Settings::default();
            assert!(apply_setting(&mut s, k, v).is_err(), "{k}={v}");
            assert_eq!(s, Settings::default());
        }
    }
}
