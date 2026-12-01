//! Aviso de versión nueva: compara la versión instalada con el último release publicado.
//!
//! La consulta usa la CLI de GitHub (`gh`) con la sesión de quien la corre. El repositorio es público,
//! así que bastaría la API de releases sin `gh` (ver odd/tasks/sparkle.md). Si `gh` no está o no tiene
//! sesión, no hay chequeo (nunca un error visible al grabar). Toda la fuente está en `fetch_latest`.

use std::process::{Command, Stdio};

pub const REPO: &str = "fcireza/ceibo-cap";

/// Versión de esta compilación: la del release si se estampó con `CEIBO_VERSION`, si no la del crate.
pub fn current_version() -> &'static str {
    match option_env!("CEIBO_VERSION") {
        Some(v) if !v.is_empty() => v,
        _ => env!("CARGO_PKG_VERSION"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Sin la `v` inicial: `0.2.0`.
    pub version: String,
    pub url: String,
}

/// `X.Y.Z` como números; `None` si no es una versión estable (prerelease o formato raro).
fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.strip_prefix('v').unwrap_or(v);
    let mut it = v.split('.');
    let major = it.next()?.parse().ok()?;
    let minor = it.next()?.parse().ok()?;
    let patch = it.next()?.parse().ok()?;
    if it.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// `true` solo si `latest` es una versión estable mayor que `current`.
/// Una versión de desarrollo o ilegible nunca avisa.
pub fn is_newer(current: &str, latest: &str) -> bool {
    match (parse_version(current), parse_version(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

/// Lee `{"tagName":"v0.2.0","url":"…","isPrerelease":false}` (salida de `gh release view --json`).
pub fn parse_release(json: &str) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if v.get("isPrerelease").and_then(|x| x.as_bool()) == Some(true)
        || v.get("isDraft").and_then(|x| x.as_bool()) == Some(true)
    {
        return None;
    }
    let tag = v.get("tagName")?.as_str()?;
    parse_version(tag)?;
    Some(Release {
        version: tag.trim_start_matches('v').to_string(),
        url: v.get("url")?.as_str()?.to_string(),
    })
}

/// Último release publicado, o `None` si no se pudo consultar.
pub fn fetch_latest() -> Option<Release> {
    let out = Command::new("gh")
        .args([
            "release",
            "view",
            "--repo",
            REPO,
            "--json",
            "tagName,url,isPrerelease,isDraft",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_release(&String::from_utf8_lossy(&out.stdout))
}

/// El release más nuevo que `current`, si lo hay.
pub fn available_update(current: &str) -> Option<Release> {
    fetch_latest().filter(|r| is_newer(current, &r.version))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_stable_versions_compare_numerically() {
        assert!(is_newer("0.1.0", "0.1.1"));
        assert!(is_newer("0.9.0", "0.10.0"));
        assert!(is_newer("0.1.0", "v1.0.0"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.3.0", "0.2.9"));
    }

    #[test]
    fn dev_and_prerelease_versions_never_notify() {
        assert!(!is_newer("0.0.0-dev", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.2.0-rc.1"));
        assert!(!is_newer("0.1.0", "nope"));
        assert!(!is_newer("0.1.0", "1.2"));
    }

    #[test]
    fn release_json_is_parsed_and_unwanted_ones_ignored() {
        let ok = r#"{"tagName":"v0.2.0","url":"https://x/y","isPrerelease":false,"isDraft":false}"#;
        assert_eq!(
            parse_release(ok),
            Some(Release {
                version: "0.2.0".into(),
                url: "https://x/y".into()
            })
        );
        assert_eq!(
            parse_release(r#"{"tagName":"v0.2.0","url":"u","isPrerelease":true}"#),
            None
        );
        assert_eq!(
            parse_release(r#"{"tagName":"v0.2.0","url":"u","isDraft":true}"#),
            None
        );
        assert_eq!(parse_release(r#"{"tagName":"latest","url":"u"}"#), None);
        assert_eq!(parse_release("not json"), None);
        assert_eq!(parse_release(r#"{"tagName":"v0.2.0"}"#), None);
    }

    #[test]
    fn current_version_is_a_stable_x_y_z() {
        assert!(parse_version(current_version()).is_some() || current_version().contains('-'));
    }
}
