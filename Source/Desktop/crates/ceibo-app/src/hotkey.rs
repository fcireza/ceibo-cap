//! Atajo global de la bandeja: convierte el texto guardado («Ctrl+Alt+R») a lo que entiende
//! el plugin y lo (re)registra al guardar Ajustes.

use ceibo_core::shortcut::parse_shortcut;
use std::str::FromStr;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

/// Mensaje que muestra Ajustes cuando el sistema no deja usar el atajo.
pub const REGISTER_ERROR: &str = "No se pudo usar ese atajo: ya lo usa otra app o el sistema.";

/// Texto canónico → texto del plugin (`CONTROL+ALT+KeyR`, `SUPER+Digit5`, `ALT+F3`).
pub fn to_plugin_string(canonical: &str) -> Result<String, String> {
    let s = parse_shortcut(canonical).map_err(|e| format!("Atajo inválido: {e}"))?;
    let mut parts: Vec<String> = Vec::new();
    for (on, name) in [
        (s.ctrl, "CONTROL"),
        (s.alt, "ALT"),
        (s.shift, "SHIFT"),
        (s.super_mod, "SUPER"),
    ] {
        if on {
            parts.push(name.into());
        }
    }
    let main = &s.main;
    parts.push(match main.chars().next() {
        Some(c) if main.len() == 1 && c.is_ascii_digit() => format!("Digit{main}"),
        Some(c) if main.len() == 1 => format!("Key{c}"),
        _ => main.clone(),
    });
    Ok(parts.join("+"))
}

/// Texto canónico → atajo del plugin.
pub fn to_shortcut(canonical: &str) -> Result<Shortcut, String> {
    let text = to_plugin_string(canonical)?;
    Shortcut::from_str(&text).map_err(|e| format!("Atajo inválido: {e}"))
}

/// Cambia el atajo registrado de `old` a `new`: da de baja el anterior, registra el nuevo y,
/// si falla, vuelve a registrar el anterior y devuelve `REGISTER_ERROR`.
pub fn replace(app: &AppHandle, old: Option<&str>, new: &str) -> Result<(), String> {
    let wanted = to_shortcut(new)?;
    let gs = app.global_shortcut();
    let previous = old.and_then(|o| to_shortcut(o).ok());
    if let Some(p) = previous {
        if p == wanted && gs.is_registered(p) {
            return Ok(());
        }
        let _ = gs.unregister(p);
    }
    if let Err(e) = gs.register(wanted) {
        eprintln!("ceibo: no se pudo registrar {new}: {e}");
        if let Some(p) = previous {
            let _ = gs.register(p);
        }
        return Err(REGISTER_ERROR.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri_plugin_global_shortcut::{Code, Modifiers};

    #[test]
    fn plugin_strings() {
        assert_eq!(
            to_plugin_string("Ctrl+Alt+R").as_deref(),
            Ok("CONTROL+ALT+KeyR")
        );
        assert_eq!(
            to_plugin_string("ctrl+shift+super+k").as_deref(),
            Ok("CONTROL+SHIFT+SUPER+KeyK")
        );
        assert_eq!(to_plugin_string("Super+5").as_deref(), Ok("SUPER+Digit5"));
        assert_eq!(to_plugin_string("Alt+F12").as_deref(), Ok("ALT+F12"));
        assert!(to_plugin_string("R").is_err());
    }

    #[test]
    fn the_plugin_accepts_every_kind_of_key() {
        assert_eq!(
            to_shortcut("Ctrl+Alt+R").expect("r"),
            Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyR)
        );
        assert_eq!(
            to_shortcut("Super+5").expect("5"),
            Shortcut::new(Some(Modifiers::SUPER), Code::Digit5)
        );
        assert_eq!(
            to_shortcut("Ctrl+Shift+F9").expect("f9"),
            Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::F9)
        );
        for key in ('A'..='Z')
            .map(String::from)
            .chain((0..=9).map(|n| n.to_string()))
        {
            assert!(to_shortcut(&format!("Ctrl+{key}")).is_ok(), "{key}");
        }
        for n in 1..=12 {
            assert!(to_shortcut(&format!("Alt+F{n}")).is_ok(), "F{n}");
        }
    }

    #[test]
    fn the_error_is_in_spanish() {
        assert_eq!(
            REGISTER_ERROR,
            "No se pudo usar ese atajo: ya lo usa otra app o el sistema."
        );
    }
}
