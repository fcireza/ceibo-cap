//! Modo de arranque según los argumentos de la línea de comandos.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchMode {
    /// App de bandeja con atajo global (comportamiento normal).
    Tray,
    /// Solo la ventana de Ajustes: sin bandeja ni atajo; termina al cerrarla.
    SettingsOnly,
}

/// Interpreta los argumentos (sin el nombre del programa).
/// Los argumentos desconocidos se ignoran para no romper el arranque normal.
pub fn parse(args: &[String]) -> LaunchMode {
    if args.iter().any(|a| a == "--settings") {
        LaunchMode::SettingsOnly
    } else {
        LaunchMode::Tray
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
        assert_eq!(parse(&[]), LaunchMode::Tray);
    }

    #[test]
    fn settings_flag_is_settings_only() {
        assert_eq!(parse(&a(&["--settings"])), LaunchMode::SettingsOnly);
        assert_eq!(parse(&a(&["--x", "--settings"])), LaunchMode::SettingsOnly);
    }

    #[test]
    fn other_args_stay_tray() {
        assert_eq!(parse(&a(&["--setting", "settings"])), LaunchMode::Tray);
    }
}
