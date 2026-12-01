//! Atajo global editable en palabras («Ctrl+Alt+R»): validación y forma canónica.
//! Windows y Linux guardan este texto; macOS usa símbolos en su propia app.

use std::fmt;

/// Atajo ya validado: modificadores y una tecla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_mod: bool,
    /// La tecla: una letra mayúscula, un dígito o `F1`–`F12`.
    pub main: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShortcutError {
    Empty,
    /// Falta Ctrl, Alt o Super.
    NeedsModifier,
    MissingKey,
    /// Más de una tecla.
    ManyKeys,
    DuplicateModifier(String),
    UnknownKey(String),
}

impl fmt::Display for ShortcutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "el atajo está vacío"),
            Self::NeedsModifier => write!(f, "el atajo necesita Ctrl, Alt o Super"),
            Self::MissingKey => write!(f, "falta la tecla (una letra, un dígito o F1–F12)"),
            Self::ManyKeys => write!(f, "el atajo lleva una sola tecla"),
            Self::DuplicateModifier(m) => write!(f, "modificador repetido: {m}"),
            Self::UnknownKey(k) => write!(f, "tecla no admitida: {k}"),
        }
    }
}

impl std::error::Error for ShortcutError {}

impl fmt::Display for Shortcut {
    /// Forma canónica: Ctrl, Alt, Shift, Super y la tecla.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (on, name) in [
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
            (self.super_mod, "Super"),
        ] {
            if on {
                write!(f, "{name}+")?;
            }
        }
        write!(f, "{}", self.main)
    }
}

/// Letra, dígito o F1–F12 (ya en mayúsculas), o `None`.
fn valid_main(k: &str) -> Option<String> {
    let up = k.to_uppercase();
    let mut chars = up.chars();
    let first = chars.next()?;
    if chars.as_str().is_empty() && (first.is_ascii_uppercase() || first.is_ascii_digit()) {
        return Some(up);
    }
    let digits = up.strip_prefix('F')?;
    let ok = !digits.is_empty()
        && digits.bytes().all(|b| b.is_ascii_digit())
        && !digits.starts_with('0')
        && digits.parse::<u32>().is_ok_and(|n| n <= 12);
    ok.then_some(up)
}

/// Valida «Ctrl+Alt+R» (sin distinguir mayúsculas, modificadores en cualquier orden).
pub fn parse_shortcut(input: &str) -> Result<Shortcut, ShortcutError> {
    if input.trim().is_empty() {
        return Err(ShortcutError::Empty);
    }
    let mut s = Shortcut {
        ctrl: false,
        alt: false,
        shift: false,
        super_mod: false,
        main: String::new(),
    };
    for part in input.split('+').map(str::trim) {
        let flag = match part.to_lowercase().as_str() {
            "ctrl" => Some(&mut s.ctrl),
            "alt" => Some(&mut s.alt),
            "shift" => Some(&mut s.shift),
            "super" => Some(&mut s.super_mod),
            _ => None,
        };
        if let Some(flag) = flag {
            if *flag {
                return Err(ShortcutError::DuplicateModifier(part.to_string()));
            }
            *flag = true;
        } else if !s.main.is_empty() {
            return Err(ShortcutError::ManyKeys);
        } else if part.is_empty() {
            return Err(ShortcutError::MissingKey);
        } else {
            s.main = valid_main(part).ok_or_else(|| ShortcutError::UnknownKey(part.to_string()))?;
        }
    }
    if s.main.is_empty() {
        return Err(ShortcutError::MissingKey);
    }
    if !(s.ctrl || s.alt || s.super_mod) {
        return Err(ShortcutError::NeedsModifier);
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canon(s: &str) -> String {
        parse_shortcut(s).expect(s).to_string()
    }

    #[test]
    fn canonical_order_and_case() {
        assert_eq!(canon("Ctrl+Alt+R"), "Ctrl+Alt+R");
        assert_eq!(canon("alt+ctrl+r"), "Ctrl+Alt+R");
        assert_eq!(canon("SUPER+SHIFT+ctrl+k"), "Ctrl+Shift+Super+K");
        assert_eq!(canon("ctrl+shift+K"), "Ctrl+Shift+K");
        assert_eq!(canon(" Ctrl + 5 "), "Ctrl+5");
        assert_eq!(canon("super+f12"), "Super+F12");
        assert_eq!(canon("Alt+F1"), "Alt+F1");
    }

    #[test]
    fn fields_are_exposed() {
        let s = parse_shortcut("shift+alt+Q").expect("ok");
        assert!(!s.ctrl && s.alt && s.shift && !s.super_mod);
        assert_eq!(s.main, "Q");
    }

    #[test]
    fn rejects_invalid() {
        use ShortcutError::*;
        assert_eq!(parse_shortcut(""), Err(Empty));
        assert_eq!(parse_shortcut("  "), Err(Empty));
        assert_eq!(parse_shortcut("R"), Err(NeedsModifier));
        assert_eq!(parse_shortcut("Shift+R"), Err(NeedsModifier));
        assert_eq!(parse_shortcut("Ctrl+Alt"), Err(MissingKey));
        assert_eq!(parse_shortcut("Ctrl+"), Err(MissingKey));
        assert_eq!(parse_shortcut("Ctrl+A+B"), Err(ManyKeys));
        assert_eq!(
            parse_shortcut("Ctrl+Ctrl+R"),
            Err(DuplicateModifier("Ctrl".into()))
        );
        for bad in [
            "Ctrl+F13",
            "Ctrl+F0",
            "Ctrl+F01",
            "Ctrl+Space",
            "Ctrl+RR",
            "Ctrl+ñ",
        ] {
            assert!(
                matches!(parse_shortcut(bad), Err(UnknownKey(_))),
                "{bad}: {:?}",
                parse_shortcut(bad)
            );
        }
    }

    #[test]
    fn errors_have_spanish_messages() {
        let e = parse_shortcut("R").expect_err("err");
        assert_eq!(e.to_string(), "el atajo necesita Ctrl, Alt o Super");
    }
}
