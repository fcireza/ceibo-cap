//! Modo de arranque según los argumentos de la línea de comandos.

use crate::command::{self, Command};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchMode {
    /// App de bandeja con atajo global (comportamiento normal).
    Tray,
    /// Solo la ventana de Ajustes: sin bandeja ni atajo; termina al cerrarla.
    SettingsOnly,
    /// Subcomando sin ventana ni bandeja (lo usa la extensión de GNOME).
    Headless(Command),
}

/// Interpreta los argumentos (sin el nombre del programa).
/// Un subcomando (`record`, `settings`, `update`) va primero y se valida de forma estricta;
/// fuera de eso los argumentos desconocidos se ignoran para no romper el arranque normal.
pub fn parse(args: &[String]) -> Result<LaunchMode, String> {
    if command::is_subcommand(args) {
        command::parse(args).map(LaunchMode::Headless)
    } else if args.iter().any(|a| a == "--settings") {
        Ok(LaunchMode::SettingsOnly)
    } else {
        Ok(LaunchMode::Tray)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn no_args_is_tray() {
        assert_eq!(parse(&[]), Ok(LaunchMode::Tray));
    }

    #[test]
    fn settings_flag_is_settings_only() {
        assert_eq!(parse(&a(&["--settings"])), Ok(LaunchMode::SettingsOnly));
        assert_eq!(
            parse(&a(&["--x", "--settings"])),
            Ok(LaunchMode::SettingsOnly)
        );
    }

    #[test]
    fn other_args_stay_tray() {
        assert_eq!(parse(&a(&["--setting", "settings"])), Ok(LaunchMode::Tray));
    }

    #[test]
    fn subcommands_are_headless_and_validated() {
        assert_eq!(
            parse(&a(&["update", "--json"])),
            Ok(LaunchMode::Headless(Command::UpdateJson))
        );
        assert!(parse(&a(&["settings", "set"])).is_err());
    }
}
