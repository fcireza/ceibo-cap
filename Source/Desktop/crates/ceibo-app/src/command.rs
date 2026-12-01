//! Subcomandos sin ventana que usa la extensión de GNOME (parseo puro, sin efectos).

use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// `record [--seconds N] [--output RUTA] [--window ID]`
    Record(RecordOpts),
    /// `settings`: imprime los ajustes en JSON.
    ShowSettings,
    /// `settings set <clave> <valor>`
    SetSetting { key: String, value: String },
    /// `update --json`: `{"current","latest","available","url"}`.
    UpdateJson,
    /// `windows --json`: las apps y ventanas grabables agrupadas (ver `ceibo_core::windows`).
    WindowsJson,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordOpts {
    pub seconds: Option<u64>,
    pub output: Option<PathBuf>,
    /// `--window ID`: graba esa ventana (id X11 en Linux) en vez de la pantalla.
    pub window: Option<String>,
}

/// ¿El primer argumento nombra un subcomando? (`--settings` sigue siendo la ventana de Ajustes.)
pub fn is_subcommand(args: &[String]) -> bool {
    matches!(
        args.first().map(String::as_str),
        Some("record" | "settings" | "update" | "windows")
    )
}

fn parse_record(args: &[String]) -> Result<RecordOpts, String> {
    let mut o = RecordOpts::default();
    let mut it = args.iter();
    while let Some(flag) = it.next() {
        if !matches!(flag.as_str(), "--seconds" | "--output" | "--window") {
            return Err(format!("Opción desconocida: {flag}"));
        }
        let value = it
            .next()
            .ok_or_else(|| format!("Falta el valor de {flag}"))?;
        if flag == "--seconds" {
            let n: u64 =
                value.parse().ok().filter(|n| *n > 0).ok_or_else(|| {
                    format!("--seconds debe ser un entero positivo, no «{value}»")
                })?;
            o.seconds = Some(n);
        } else if flag == "--window" {
            if value.trim().is_empty() || value.starts_with('-') {
                return Err(format!("--window necesita un id de ventana, no «{value}»"));
            }
            o.window = Some(value.clone());
        } else {
            o.output = Some(PathBuf::from(value));
        }
    }
    Ok(o)
}

/// Interpreta los argumentos (sin el nombre del programa); el primero debe ser un subcomando.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let Some((cmd, rest)) = args.split_first() else {
        return Err("Falta el subcomando.".into());
    };
    match (cmd.as_str(), rest) {
        ("record", rest) => parse_record(rest).map(Command::Record),
        ("settings", []) => Ok(Command::ShowSettings),
        ("settings", [set, key, value]) if set == "set" => Ok(Command::SetSetting {
            key: key.clone(),
            value: value.clone(),
        }),
        ("settings", _) => Err("Uso: ceibo-app settings [set <clave> <valor>]".into()),
        ("update", [flag]) if flag == "--json" => Ok(Command::UpdateJson),
        ("update", _) => Err("Uso: ceibo-app update --json".into()),
        ("windows", [flag]) if flag == "--json" => Ok(Command::WindowsJson),
        ("windows", _) => Err("Uso: ceibo-app windows --json".into()),
        (other, _) => Err(format!("Comando desconocido: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn subcommands_are_recognised_by_first_argument_only() {
        assert!(is_subcommand(&args("record")));
        assert!(is_subcommand(&args("settings set fps 60")));
        assert!(is_subcommand(&args("update --json")));
        assert!(is_subcommand(&args("windows --json")));
        assert!(!is_subcommand(&[]));
        assert!(!is_subcommand(&args("--settings")));
        assert!(!is_subcommand(&args("--x record")));
    }

    #[test]
    fn simple_commands() {
        assert_eq!(parse(&args("settings")), Ok(Command::ShowSettings));
        assert_eq!(
            parse(&args("settings set fps 60")),
            Ok(Command::SetSetting {
                key: "fps".into(),
                value: "60".into()
            })
        );
        assert_eq!(parse(&args("update --json")), Ok(Command::UpdateJson));
        assert_eq!(parse(&args("windows --json")), Ok(Command::WindowsJson));
        assert_eq!(
            parse(&args("record")),
            Ok(Command::Record(RecordOpts::default()))
        );
    }

    #[test]
    fn usage_errors() {
        assert!(parse(&[]).is_err());
        assert!(parse(&args("bailar")).is_err());
        assert!(parse(&args("settings set fps")).is_err());
        assert!(parse(&args("settings otra")).is_err());
        assert!(parse(&args("update")).is_err());
        assert!(parse(&args("update --install")).is_err());
        assert!(parse(&args("windows")).is_err());
        assert!(parse(&args("windows --xml")).is_err());
    }

    #[test]
    fn record_flags_are_parsed() {
        assert_eq!(
            parse(&args("record --seconds 5 --output a.mp4")),
            Ok(Command::Record(RecordOpts {
                seconds: Some(5),
                output: Some(PathBuf::from("a.mp4")),
                window: None,
            }))
        );
        assert_eq!(
            parse(&args("record --window 0x1a00003")),
            Ok(Command::Record(RecordOpts {
                window: Some("0x1a00003".into()),
                ..RecordOpts::default()
            }))
        );
    }

    #[test]
    fn record_flag_errors() {
        assert!(parse(&args("record --seconds 0")).is_err());
        assert!(parse(&args("record --seconds abc")).is_err());
        assert!(parse(&args("record --output")).is_err());
        assert!(parse(&args("record --nada")).is_err());
        assert!(parse(&args("record --window")).is_err());
        assert!(parse(&args("record --window --seconds")).is_err());
        assert!(parse(&args("record --os linux")).is_err());
    }
}
