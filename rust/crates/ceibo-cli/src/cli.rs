//! Interpretación de argumentos (pura, sin efectos).

use ceibo_core::quality::{AudioQuality, QualityPreset, VideoCodec, VideoResolution, FPS_VALUES};
use ceibo_core::record::TargetOs;
use ceibo_core::settings::{Appearance, Settings, BIG_GB_VALUES};
use std::path::PathBuf;

pub const HELP: &str = "\
ceibo: grabador de pantalla (Linux y Windows)

Uso:
  ceibo settings                      Muestra los ajustes actuales en JSON
  ceibo settings set <clave> <valor>  Cambia un ajuste
  ceibo record [opciones]             Graba (termina con Enter o con --seconds)
  ceibo dry-run [opciones]            Muestra el comando ffmpeg sin ejecutarlo
  ceibo update [--json|--install]     Busca una versión nueva (usa la CLI `gh`); --install la instala
  ceibo version                       Muestra la versión
  ceibo help                          Muestra esta ayuda

Claves de `settings set`:
  quality          small | normal | high
  resolution       original | 1080 | 720
  fps              15 | 30 | 60
  codec            h264 | hevc
  audio            high | medium | low
  system-audio     on | off
  mic              on | off
  notify-saved     on | off
  notify-start     on | off
  notify-disk      on | off
  notify-big       on | off
  notify-big-gb    2 | 5 | 10
  launch-at-login  on | off
  appearance       light | auto | dark
  auto-update      on | off

Opciones de record y dry-run:
  --window <id-o-título>  Graba una ventana (Linux: id X11; Windows: título)
  --seconds N             Detiene la grabación tras N segundos
  --display :0.0          Pantalla X11 (solo Linux)
  --mic-device NOMBRE     Micrófono dshow (solo Windows)
  --output RUTA           Archivo de salida (por defecto, la carpeta Grabaciones)
  --force                 Permite sobrescribir un --output que ya existe
  --os linux|windows      Solo dry-run: simula otro sistema
  --verbose               Muestra el registro de ffmpeg

Variable CEIBO_SETTINGS_PATH: usa otro archivo de ajustes.
Códigos de salida: 0 ok, 2 entrada inválida, 1 error al ejecutar.
";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Update { json: bool, install: bool },
    Help,
    Version,
    ShowSettings,
    SetSetting { key: String, value: String },
    Record(RecordOpts),
    DryRun(RecordOpts),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordOpts {
    pub window: Option<String>,
    pub seconds: Option<u64>,
    pub display: String,
    pub display_given: bool,
    pub force: bool,
    pub mic_device: Option<String>,
    pub output: Option<PathBuf>,
    pub os: Option<TargetOs>,
    pub verbose: bool,
}

impl Default for RecordOpts {
    fn default() -> Self {
        Self {
            window: None,
            seconds: None,
            display: ":0.0".into(),
            display_given: false,
            force: false,
            mic_device: None,
            output: None,
            os: None,
            verbose: false,
        }
    }
}

fn parse_record_opts(args: &[String], dry_run: bool) -> Result<RecordOpts, String> {
    let mut o = RecordOpts::default();
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        if flag == "--verbose" {
            o.verbose = true;
            continue;
        }
        if flag == "--force" {
            o.force = true;
            continue;
        }
        let known = [
            "--window",
            "--seconds",
            "--display",
            "--mic-device",
            "--output",
        ];
        if !known.contains(&flag.as_str()) && !(dry_run && flag == "--os") {
            return Err(format!("Opción desconocida: {flag}"));
        }
        let value = it
            .next()
            .ok_or_else(|| format!("Falta el valor de {flag}"))?
            .clone();
        match flag.as_str() {
            "--window" => o.window = Some(value),
            "--seconds" => {
                let n: u64 = value.parse().ok().filter(|n| *n > 0).ok_or_else(|| {
                    format!("--seconds debe ser un entero positivo, no «{value}»")
                })?;
                o.seconds = Some(n);
            }
            "--display" => {
                o.display = value;
                o.display_given = true;
            }
            "--mic-device" => o.mic_device = Some(value),
            "--output" => o.output = Some(PathBuf::from(value)),
            _ => {
                o.os = Some(match value.as_str() {
                    "linux" => TargetOs::Linux,
                    "windows" => TargetOs::Windows,
                    _ => return Err(format!("--os debe ser linux o windows, no «{value}»")),
                })
            }
        }
    }
    Ok(o)
}

/// Interpreta los argumentos (sin el nombre del programa).
pub fn parse(args: &[String]) -> Result<Command, String> {
    let (cmd, rest) = match args.split_first() {
        None => return Ok(Command::Help),
        Some((c, r)) => (c.as_str(), r),
    };
    match cmd {
        "help" | "--help" | "-h" => Ok(Command::Help),
        "version" | "--version" | "-V" => Ok(Command::Version),
        "update" => match rest {
            [] => Ok(Command::Update {
                json: false,
                install: false,
            }),
            [flag] if flag == "--json" => Ok(Command::Update {
                json: true,
                install: false,
            }),
            [flag] if flag == "--install" => Ok(Command::Update {
                json: false,
                install: true,
            }),
            _ => Err("Uso: ceibo update [--json | --install]".into()),
        },
        "settings" => match rest {
            [] => Ok(Command::ShowSettings),
            [set, key, value] if set == "set" => Ok(Command::SetSetting {
                key: key.clone(),
                value: value.clone(),
            }),
            _ => Err("Uso: ceibo settings [set <clave> <valor>]".into()),
        },
        "record" => parse_record_opts(rest, false).map(Command::Record),
        "dry-run" => parse_record_opts(rest, true).map(Command::DryRun),
        other => Err(format!("Comando desconocido: {other}")),
    }
}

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
        "appearance" => {
            settings.appearance = match value {
                "light" => Appearance::Light,
                "auto" => Appearance::Auto,
                "dark" => Appearance::Dark,
                _ => return Err(invalid(value, key, "light, auto, dark")),
            }
        }
        _ => return Err(format!("Clave desconocida: {key}. Mira `ceibo help`.")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn simple_commands() {
        assert_eq!(parse(&[]), Ok(Command::Help));
        assert_eq!(parse(&args("help")), Ok(Command::Help));
        assert_eq!(parse(&args("version")), Ok(Command::Version));
        assert_eq!(
            parse(&args("update")),
            Ok(Command::Update {
                json: false,
                install: false
            })
        );
        assert_eq!(
            parse(&args("update --json")),
            Ok(Command::Update {
                json: true,
                install: false
            })
        );
        assert_eq!(
            parse(&args("update --install")),
            Ok(Command::Update {
                json: false,
                install: true
            })
        );
        assert!(parse(&args("update --x")).is_err());
        assert_eq!(parse(&args("settings")), Ok(Command::ShowSettings));
        assert_eq!(
            parse(&args("settings set fps 60")),
            Ok(Command::SetSetting {
                key: "fps".into(),
                value: "60".into()
            })
        );
    }

    #[test]
    fn unknown_command_and_bad_settings_usage_are_errors() {
        assert!(parse(&args("bailar")).is_err());
        assert!(parse(&args("settings set fps")).is_err());
        assert!(parse(&args("settings otra")).is_err());
    }

    #[test]
    fn record_flags_are_parsed() {
        let c = parse(&args(
            "record --window 0x1 --seconds 5 --display :1 --mic-device Mic --output a.mp4 --verbose --force",
        ));
        assert_eq!(
            c,
            Ok(Command::Record(RecordOpts {
                window: Some("0x1".into()),
                seconds: Some(5),
                display: ":1".into(),
                display_given: true,
                force: true,
                mic_device: Some("Mic".into()),
                output: Some(PathBuf::from("a.mp4")),
                os: None,
                verbose: true,
            }))
        );
    }

    #[test]
    fn record_flag_errors() {
        assert!(parse(&args("record --seconds 0")).is_err());
        assert!(parse(&args("record --seconds abc")).is_err());
        assert!(parse(&args("record --window")).is_err());
        assert!(parse(&args("record --nada")).is_err());
        assert!(parse(&args("record --os linux")).is_err());
        assert!(parse(&args("dry-run --os mac")).is_err());
    }

    #[test]
    fn dry_run_accepts_os() {
        match parse(&args("dry-run --os windows")) {
            Ok(Command::DryRun(o)) => assert_eq!(o.os, Some(TargetOs::Windows)),
            other => panic!("inesperado: {other:?}"),
        }
    }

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
        apply_setting(&mut s, "appearance", "dark").expect("a");
        assert_eq!(s.appearance, Appearance::Dark);
        assert!(apply_setting(&mut s, "appearance", "neon").is_err());
        assert!(!s.system_audio && s.mic && !s.notify_saved && s.notify_start);
        assert!(!s.notify_disk && !s.notify_big && s.launch_at_login);
        assert_eq!(s.notify_big_gb, 10);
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
            ("notify-big-gb", "3"),
            ("nada", "on"),
        ] {
            let mut s = Settings::default();
            assert!(apply_setting(&mut s, k, v).is_err(), "{k}={v}");
            assert_eq!(s, Settings::default());
        }
    }
}
