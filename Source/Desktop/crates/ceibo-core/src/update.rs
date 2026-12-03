//! Aviso de versión nueva: compara la versión instalada con el último release publicado.
//!
//! La consulta usa la API REST pública de GitHub (`releases/latest`, sin sesión) por medio de
//! `curl` (en Windows `curl.exe`, y si no está, PowerShell). No se agrega ningún crate de red/TLS.
//! Si no hay herramienta, la API responde un error (403/429 por límite de consultas) o la respuesta
//! no sirve, no hay chequeo (nunca un error visible al grabar). Toda la E/S de red pasa por [`Http`].

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

pub const REPO: &str = "fcireza/ceibo-cap";

/// Último release estable (la API ya excluye borradores y prereleases).
pub const LATEST_URL: &str = "https://api.github.com/repos/fcireza/ceibo-cap/releases/latest";

/// Tope de la respuesta de la API.
const MAX_API_BYTES: u64 = 1024 * 1024;
const USER_AGENT: &str = "ceibo-cap-updater";
const ACCEPT: &str = "application/vnd.github+json";
/// Tiempo total máximo de un pedido chico (la API de releases, `SHA256SUMS`): el chequeo no debe
/// quedar colgado.
const SMALL_SECONDS: u64 = 30;
/// Un pedido con tope mayor que este es la descarga de un paquete (ver `MAX_ASSET_BYTES` en
/// `updater.rs`, 512 MiB); hasta acá es un pedido chico (API 1 MiB, `SHA256SUMS` 64 KiB).
const SMALL_TRANSFER_BYTES: u64 = MAX_API_BYTES;
/// Paquetes con curl: se cortan solo si se estancan, más lentos que `STALL_BYTES_PER_SEC` durante
/// `STALL_SECONDS` seguidos; una conexión lenta pero viva sigue.
const STALL_BYTES_PER_SEC: u64 = 10 * 1024;
const STALL_SECONDS: u64 = 60;
/// Tope total de un paquete, solo de respaldo: 1 h alcanza el tope de 512 MiB a ~146 KiB/s, y los
/// paquetes reales son mucho más chicos. PowerShell no tiene corte por estancamiento
/// (`Invoke-WebRequest -TimeoutSec` es el único límite), así que ahí este tope es el único.
const PACKAGE_MAX_SECONDS: u64 = 3600;

fn is_package(max_bytes: u64) -> bool {
    max_bytes > SMALL_TRANSFER_BYTES
}

/// Argumentos de tiempo de curl según el tamaño del pedido.
fn curl_timing(max_bytes: u64) -> Vec<String> {
    if is_package(max_bytes) {
        vec![
            "--max-time".into(),
            PACKAGE_MAX_SECONDS.to_string(),
            "--speed-limit".into(),
            STALL_BYTES_PER_SEC.to_string(),
            "--speed-time".into(),
            STALL_SECONDS.to_string(),
        ]
    } else {
        vec!["--max-time".into(), SMALL_SECONDS.to_string()]
    }
}

/// `-TimeoutSec` de PowerShell (sin corte por estancamiento: el tope total es el único límite).
fn powershell_timeout(max_bytes: u64) -> u64 {
    if is_package(max_bytes) {
        PACKAGE_MAX_SECONDS
    } else {
        SMALL_SECONDS
    }
}

/// Por qué falló un pedido HTTP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpError {
    /// Ni `curl` ni (en Windows) PowerShell.
    NoTool,
    /// La URL no es HTTPS en `github.com`/`api.github.com`: no se pide.
    Refused(String),
    /// Respuesta no exitosa (403, 404, 429…), red caída, tiempo o tamaño excedido.
    Failed(String),
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HttpError::NoTool => {
                f.write_str("hace falta `curl` (o PowerShell en Windows) para descargar")
            }
            HttpError::Refused(u) => write!(f, "dirección rechazada: {u}"),
            HttpError::Failed(u) => write!(f, "no se pudo descargar {u}"),
        }
    }
}

/// `true` solo para `https://github.com/…` o `https://api.github.com/…` (sin usuario ni puerto).
pub fn allowed_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    (host == "github.com" || host == "api.github.com")
        && rest.len() > host.len()
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Pedido GET. Con `dest` escribe el cuerpo ahí y devuelve vacío; sin `dest` devuelve el cuerpo.
/// Las implementaciones cortan en `max_bytes`.
pub trait Http {
    fn get(&self, url: &str, dest: Option<&Path>, max_bytes: u64) -> Result<Vec<u8>, HttpError>;
}

/// `curl` del sistema y, si no está, PowerShell (solo Windows). Los programas se pueden cambiar en
/// pruebas. Nunca pasa por un shell: argumentos como lista, y a PowerShell los valores van por
/// variables de entorno, no dentro del texto del script.
pub struct SystemHttp {
    pub curl: std::ffi::OsString,
    pub powershell: Option<std::ffi::OsString>,
}

impl Default for SystemHttp {
    fn default() -> Self {
        SystemHttp {
            curl: if cfg!(windows) { "curl.exe" } else { "curl" }.into(),
            powershell: cfg!(windows).then(|| "powershell".into()),
        }
    }
}

/// Script fijo de PowerShell: lee URL, destino y tope de variables de entorno.
const PS_SCRIPT: &str = "$ErrorActionPreference = 'Stop'; \
$ProgressPreference = 'SilentlyContinue'; \
$u = $env:CEIBO_HTTP_URL; $o = $env:CEIBO_HTTP_OUT; $m = [int64]$env:CEIBO_HTTP_MAX; \
if (-not $u.StartsWith('https://')) { exit 3 }; \
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
$h = @{ 'Accept' = $env:CEIBO_HTTP_ACCEPT }; \
try { Invoke-WebRequest -UseBasicParsing -Uri $u -OutFile $o -UserAgent $env:CEIBO_HTTP_UA -Headers $h -TimeoutSec ([int]$env:CEIBO_HTTP_SECS) -MaximumRedirection 5 } catch { exit 22 }; \
if ((Get-Item -LiteralPath $o).Length -gt $m) { Remove-Item -LiteralPath $o -Force; exit 63 }";

impl SystemHttp {
    fn curl(
        &self,
        url: &str,
        dest: Option<&Path>,
        max: u64,
    ) -> std::io::Result<std::process::Output> {
        let mut c = Command::new(&self.curl);
        c.args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "5",
            "--max-filesize",
            &max.to_string(),
            "-H",
            &format!("User-Agent: {USER_AGENT}"),
            "-H",
            &format!("Accept: {ACCEPT}"),
        ]);
        c.args(curl_timing(max));
        if let Some(d) = dest {
            c.arg("--output").arg(d);
        }
        c.arg("--").arg(url);
        c.stdin(Stdio::null()).stderr(Stdio::null()).output()
    }

    fn powershell(
        &self,
        ps: &std::ffi::OsStr,
        url: &str,
        dest: &Path,
        max: u64,
        secs: u64,
    ) -> std::io::Result<std::process::ExitStatus> {
        Command::new(ps)
            .args(["-NoProfile", "-NonInteractive", "-Command", PS_SCRIPT])
            .env("CEIBO_HTTP_URL", url)
            .env("CEIBO_HTTP_OUT", dest)
            .env("CEIBO_HTTP_MAX", max.to_string())
            .env("CEIBO_HTTP_UA", USER_AGENT)
            .env("CEIBO_HTTP_ACCEPT", ACCEPT)
            .env("CEIBO_HTTP_SECS", secs.to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
    }
}

impl Http for SystemHttp {
    fn get(&self, url: &str, dest: Option<&Path>, max_bytes: u64) -> Result<Vec<u8>, HttpError> {
        if !allowed_url(url) {
            return Err(HttpError::Refused(url.to_string()));
        }
        let failed = || HttpError::Failed(url.to_string());
        match self.curl(url, dest, max_bytes) {
            Ok(out) if out.status.success() => {
                // `--max-filesize` no corta si el servidor no manda el tamaño en curl viejos.
                let written = dest.map_or(0, |d| std::fs::metadata(d).map_or(0, |m| m.len()));
                if out.stdout.len() as u64 > max_bytes || written > max_bytes {
                    return Err(failed());
                }
                return Ok(out.stdout);
            }
            Ok(_) => return Err(failed()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err(failed()),
        }
        let Some(ps) = &self.powershell else {
            return Err(HttpError::NoTool);
        };
        // PowerShell siempre escribe a un archivo; sin destino usa uno temporal propio.
        let scratch;
        let file = match dest {
            Some(d) => d,
            None => {
                scratch = std::env::temp_dir().join(format!(
                    "ceibo-http-{}-{}.json",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or(Duration::ZERO)
                        .as_nanos()
                ));
                &scratch
            }
        };
        let status = match self.powershell(ps, url, file, max_bytes, powershell_timeout(max_bytes))
        {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(HttpError::NoTool),
            Err(_) => return Err(failed()),
        };
        if dest.is_some() {
            return if status.success() {
                Ok(Vec::new())
            } else {
                Err(failed())
            };
        }
        let body = std::fs::read(file);
        let _ = std::fs::remove_file(file);
        match body {
            Ok(b) if status.success() && b.len() as u64 <= max_bytes => Ok(b),
            _ => Err(failed()),
        }
    }
}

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
/// Estricto, como el workflow de release: `^v?[0-9]+\.[0-9]+\.[0-9]+$` (sin signos ni sufijos).
pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.strip_prefix('v').unwrap_or(v);
    let mut it = v.split('.');
    let mut num = || -> Option<u64> {
        let p = it.next()?;
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        p.parse().ok()
    };
    let parsed = (num()?, num()?, num()?);
    if it.next().is_some() {
        return None;
    }
    Some(parsed)
}

/// `true` solo si `latest` es una versión estable mayor que `current`.
/// Una versión de desarrollo o ilegible nunca avisa.
pub fn is_newer(current: &str, latest: &str) -> bool {
    match (parse_version(current), parse_version(latest)) {
        (Some(c), Some(l)) => l > c,
        _ => false,
    }
}

/// Lee la respuesta de `GET /repos/{REPO}/releases/latest`
/// (`{"tag_name":"v0.2.0","html_url":"https://…","prerelease":false,"draft":false}`).
/// La etiqueta tiene que ser `vX.Y.Z` estricta y la página una URL `https://`.
pub fn parse_release(json: &str) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if v.get("prerelease").and_then(|x| x.as_bool()) == Some(true)
        || v.get("draft").and_then(|x| x.as_bool()) == Some(true)
    {
        return None;
    }
    let tag = v.get("tag_name")?.as_str()?;
    parse_version(tag)?;
    let url = v.get("html_url")?.as_str()?;
    if !url.starts_with("https://") || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    Some(Release {
        version: tag.trim_start_matches('v').to_string(),
        url: url.to_string(),
    })
}

/// Último release publicado con `http`, o `None` si no se pudo consultar.
pub fn fetch_latest_with(http: &dyn Http) -> Option<Release> {
    let body = http.get(LATEST_URL, None, MAX_API_BYTES).ok()?;
    parse_release(&String::from_utf8_lossy(&body))
}

/// Último release publicado, o `None` si no se pudo consultar.
pub fn fetch_latest() -> Option<Release> {
    fetch_latest_with(&SystemHttp::default())
}

/// El release más nuevo que `current`, si lo hay.
pub fn available_update(current: &str) -> Option<Release> {
    fetch_latest().filter(|r| is_newer(current, &r.version))
}

#[cfg(test)]
pub(crate) mod tests {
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
        let ok =
            r#"{"tag_name":"v0.2.0","html_url":"https://x/y","prerelease":false,"draft":false}"#;
        assert_eq!(
            parse_release(ok),
            Some(Release {
                version: "0.2.0".into(),
                url: "https://x/y".into()
            })
        );
        assert_eq!(
            parse_release(r#"{"tag_name":"v0.2.0","html_url":"https://u","prerelease":true}"#),
            None
        );
        assert_eq!(
            parse_release(r#"{"tag_name":"v0.2.0","html_url":"https://u","draft":true}"#),
            None
        );
        assert_eq!(
            parse_release(r#"{"tag_name":"latest","html_url":"https://u"}"#),
            None
        );
        assert_eq!(parse_release("not json"), None);
        assert_eq!(parse_release(r#"{"tag_name":"v0.2.0"}"#), None);
        assert_eq!(
            parse_release(r#"{"tag_name":"v0.2.0","html_url":"http://github.com/x"}"#),
            None
        );
        // La salida vieja de `gh release view --json` ya no se acepta.
        assert_eq!(
            parse_release(r#"{"tagName":"v0.2.0","url":"https://x/y"}"#),
            None
        );
    }

    #[test]
    fn tags_follow_the_strict_workflow_pattern() {
        assert_eq!(parse_version("v1.2.3"), Some((1, 2, 3)));
        for bad in [
            "v+1.2.3",
            "1.2.3-rc.1",
            "1.2",
            "1.2.3.4",
            "1..3",
            " 1.2.3",
            "1.2.3\n",
            "v1.2.x",
        ] {
            assert_eq!(parse_version(bad), None, "{bad:?}");
        }
        assert_eq!(
            parse_release(r#"{"tag_name":"v+1.2.3","html_url":"https://u"}"#),
            None
        );
    }

    #[test]
    fn powershell_uses_a_generous_total_timeout_only_for_packages() {
        assert_eq!(powershell_timeout(512 * 1024 * 1024), 3600);
        assert_eq!(powershell_timeout(64 * 1024), 30);
        assert_eq!(powershell_timeout(MAX_API_BYTES), 30);
    }

    #[test]
    fn only_https_github_hosts_are_allowed() {
        assert!(allowed_url(LATEST_URL));
        assert!(allowed_url(
            "https://github.com/fcireza/ceibo-cap/releases/download/v1.2.3/SHA256SUMS"
        ));
        for bad in [
            "http://github.com/x",
            "https://evil.com/x",
            "https://github.com.evil.com/x",
            "https://evil.com@github.com/x",
            "https://github.com:8443/x",
            "https://github.com",
            "file:///etc/passwd",
            "https://github.com/x y",
        ] {
            assert!(!allowed_url(bad), "{bad}");
        }
    }

    /// `Http` falso que devuelve una respuesta fija y anota las URL pedidas.
    struct Fake(Result<Vec<u8>, HttpError>, std::cell::RefCell<Vec<String>>);
    impl Http for Fake {
        fn get(&self, url: &str, _: Option<&Path>, _: u64) -> Result<Vec<u8>, HttpError> {
            self.1.borrow_mut().push(url.to_string());
            self.0.clone()
        }
    }

    #[test]
    fn fetch_latest_asks_the_rest_api_and_ignores_failures() {
        let ok = Fake(
            Ok(br#"{"tag_name":"v9.9.9","html_url":"https://github.com/r"}"#.to_vec()),
            Default::default(),
        );
        assert_eq!(
            fetch_latest_with(&ok).map(|r| r.version),
            Some("9.9.9".into())
        );
        assert_eq!(*ok.1.borrow(), vec![LATEST_URL.to_string()]);
        for e in [HttpError::NoTool, HttpError::Failed("429".into())] {
            assert_eq!(fetch_latest_with(&Fake(Err(e), Default::default())), None);
        }
    }

    /// Crea un ejecutable falso sin carrera ETXTBSY ("Text file busy") en Linux.
    ///
    /// Si este proceso abre el ejecutable para escribir, otro hilo de test que hace
    /// `fork` en ese instante hereda el descriptor hasta su `exec` (O_CLOEXEC no cierra
    /// antes), y un `exec` del script en esa ventana falla con ETXTBSY. Por eso el
    /// cuerpo va a un archivo auxiliar (que nunca se ejecuta) y el ejecutable lo crea
    /// `cp` en un proceso hijo: este proceso nunca tiene abierto para escritura el
    /// archivo que luego se ejecuta.
    #[cfg(unix)]
    pub(crate) fn script(dir: &Path, name: &str, body: &str) -> std::ffi::OsString {
        use std::os::unix::fs::PermissionsExt;
        let f = dir.join(name);
        let src = dir.join(format!(".{name}.src"));
        {
            let mut w = std::fs::File::create(&src).expect("w");
            std::io::Write::write_all(&mut w, body.as_bytes()).expect("w");
            w.sync_all().expect("sync");
        }
        let st = std::process::Command::new("/bin/cp")
            .arg(&src)
            .arg(&f)
            .status()
            .expect("cp");
        assert!(st.success(), "cp {st}");
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        f.into_os_string()
    }

    /// `SystemHttp` con un `curl` falso: argumentos seguros, cuerpo, errores HTTP y tamaño.
    #[cfg(unix)]
    #[test]
    fn system_http_drives_curl_safely() {
        let d = tempfile::tempdir().expect("tmp");
        let log = d.path().join("args");
        let curl = script(
            d.path(),
            "curl",
            &format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\necho '{{\"ok\":1}}'\n",
                log.display()
            ),
        );
        let http = SystemHttp {
            curl,
            powershell: None,
        };
        assert_eq!(
            http.get(LATEST_URL, None, 1000).expect("ok"),
            b"{\"ok\":1}\n"
        );
        let args = std::fs::read_to_string(&log).expect("log");
        for want in [
            "--fail",
            "--location",
            "--proto\n=https",
            "--proto-redir\n=https",
            "--max-time\n30\n",
            "--max-filesize\n1000",
            "User-Agent: ceibo-cap-updater",
            "Accept: application/vnd.github+json",
        ] {
            assert!(args.contains(want), "{want} in {args}");
        }
        assert!(args.ends_with(&format!("--\n{LATEST_URL}\n")));
        assert!(
            !args.contains("--speed-limit") && !args.contains("--speed-time"),
            "{args}"
        );
        // Más grande que el tope: error.
        assert!(matches!(
            http.get(LATEST_URL, None, 3),
            Err(HttpError::Failed(_))
        ));
        // Un host ajeno no llega a ejecutar curl.
        std::fs::write(&log, "").expect("clear");
        assert!(matches!(
            http.get("https://evil.com/x", None, 1000),
            Err(HttpError::Refused(_))
        ));
        assert_eq!(std::fs::read_to_string(&log).expect("log"), "");

        let fail = SystemHttp {
            curl: script(d.path(), "curl22", "#!/bin/sh\nexit 22\n"),
            powershell: None,
        };
        assert!(matches!(
            fail.get(LATEST_URL, None, 1000),
            Err(HttpError::Failed(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn without_curl_or_powershell_there_is_a_clear_error() {
        let d = tempfile::tempdir().expect("tmp");
        let none = SystemHttp {
            curl: d.path().join("no-curl").into_os_string(),
            powershell: Some(d.path().join("no-powershell").into_os_string()),
        };
        let e = none.get(LATEST_URL, None, 10).expect_err("no tool");
        assert_eq!(e, HttpError::NoTool);
        assert_eq!(
            e.to_string(),
            "hace falta `curl` (o PowerShell en Windows) para descargar"
        );
    }

    /// Sin curl usa PowerShell, y los valores le llegan por entorno, no en el texto del script.
    #[cfg(unix)]
    #[test]
    fn powershell_fallback_gets_values_by_environment() {
        let d = tempfile::tempdir().expect("tmp");
        let ps = script(
            d.path(),
            "pwsh",
            "#!/bin/sh\ncase \"$4\" in *github.com*) exit 9;; esac\nprintf '%s' \"$CEIBO_HTTP_URL\" > \"$CEIBO_HTTP_OUT\"\n",
        );
        let http = SystemHttp {
            curl: d.path().join("no-curl").into_os_string(),
            powershell: Some(ps),
        };
        let out = d.path().join("o");
        http.get(LATEST_URL, Some(&out), 1000).expect("ps");
        assert_eq!(std::fs::read_to_string(&out).expect("r"), LATEST_URL);
        assert_eq!(
            http.get(LATEST_URL, None, 1000).expect("ps"),
            LATEST_URL.as_bytes()
        );
    }

    #[test]
    fn current_version_is_a_stable_x_y_z() {
        assert!(parse_version(current_version()).is_some() || current_version().contains('-'));
    }
}
