//! Instalar una versión nueva en Windows y Linux: descarga el paquete del release desde
//! `https://github.com/<repo>/releases/download/v<versión>/` con `curl` (o PowerShell en Windows, ver
//! [`crate::update::SystemHttp`]), sin sesión ni `gh`, verifica la firma de `SHA256SUMS` y el
//! SHA-256 del paquete, y deja un script auxiliar que espera a que el programa termine, reemplaza
//! `ceibo-app` y, si se pide, vuelve a abrir la app.
//!
//! Lo puro (nombres, sumas, scripts) se prueba aparte; descargar y lanzar el script hacen E/S.

use crate::update::{parse_version, Http, HttpError, SystemHttp, REPO};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Linux,
    Windows,
}

/// Nombre del paquete del release para este sistema (mismo patrón que `Builds/linux/build.sh` y `Builds/windows/build.ps1`).
pub fn asset_name(version: &str, os: Os, arch: &str) -> String {
    match os {
        Os::Linux => format!("ceibo-{version}-linux-{arch}.tar.gz"),
        Os::Windows => format!("ceibo-{version}-windows-{arch}.zip"),
    }
}

/// Arquitectura con el nombre que usan los scripts de empaquetado.
pub fn package_arch() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => {
            if cfg!(windows) {
                "arm64"
            } else {
                "aarch64"
            }
        }
        other => other,
    }
}

/// Hash esperado de `name` en un `SHA256SUMS` (`<hash>  <archivo>` por línea).
pub fn expected_hash(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut it = line.split_whitespace();
        let hash = it.next()?;
        let file = it.next()?.trim_start_matches('*');
        (file == name && hash.len() == 64).then(|| hash.to_ascii_lowercase())
    })
}

/// Clave pública de los releases: la misma que `SUPublicEDKey` de macOS (`Source/macOS/Info.plist`).
/// La privada solo existe como secreto del repositorio.
const RELEASE_PUBLIC_KEY: &str = "pOyzM8mH76ZX0ErkK2CaM8yewNNasf/E+693cqHUF7M=";

/// `true` si `signature` (base64) es la firma Ed25519 de `data` con `public_key` (base64).
fn signature_is_valid(data: &[u8], signature: &str, public_key: &str) -> bool {
    use base64::{prelude::BASE64_STANDARD, Engine};
    let decode = |s: &str| BASE64_STANDARD.decode(s.trim()).ok();
    let key = decode(public_key)
        .and_then(|k| k.try_into().ok())
        .and_then(|k| ed25519_dalek::VerifyingKey::from_bytes(&k).ok());
    let signature = decode(signature).and_then(|s| ed25519_dalek::Signature::from_slice(&s).ok());
    match (key, signature) {
        (Some(key), Some(signature)) => key.verify_strict(data, &signature).is_ok(),
        _ => false,
    }
}

pub fn sha256_hex(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)?;
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// PowerShell también cierra la cadena con los apóstrofos tipográficos (U+2018 a U+201B).
fn ps_quote(s: &str) -> String {
    let mut quoted = String::from("'");
    for c in s.chars() {
        if matches!(c, '\'' | '\u{2018}'..='\u{201b}') {
            quoted.push(c);
        }
        quoted.push(c);
    }
    quoted + "'"
}

/// Carpeta propia del usuario (nunca `/tmp`, que es compartida) para descargas y la marca de falla.
fn cache_dir() -> Result<PathBuf, String> {
    dirs::cache_dir()
        .map(|d| d.join("ceibo"))
        .ok_or_else(|| "no se encontró la carpeta de caché".to_string())
}

/// Una sola carpeta para todas las versiones: cada descarga la vacía y no se acumulan restos.
fn download_dir() -> Result<PathBuf, String> {
    Ok(cache_dir()?.join("update"))
}

/// Marca que deja el script auxiliar cuando no pudo instalar.
fn failed_marker_path() -> Result<PathBuf, String> {
    Ok(cache_dir()?.join("update-failed"))
}

/// Si la última instalación falló. Borra la marca: el aviso sale una sola vez.
pub fn take_failed_update() -> bool {
    failed_marker_path().is_ok_and(|p| take_marker(&p))
}

fn take_marker(path: &Path) -> bool {
    std::fs::remove_file(path).is_ok()
}

/// Script auxiliar para Linux: espera al proceso, reemplaza los binarios y reabre si corresponde.
pub fn linux_script(
    asset: &Path,
    install_dir: &Path,
    marker: &Path,
    pid: u32,
    relaunch: Option<&Path>,
) -> String {
    let asset = sh_quote(&asset.display().to_string());
    let dir = sh_quote(&install_dir.display().to_string());
    let marker = sh_quote(&marker.display().to_string());
    let relaunch = relaunch
        .map(|p| {
            format!(
                "nohup {} >/dev/null 2>&1 &\n",
                sh_quote(&p.display().to_string())
            )
        })
        .unwrap_or_default();
    format!(
        "#!/bin/sh\nwhile kill -0 {pid} 2>/dev/null; do sleep 0.5; done\n\
         DIR={dir}\n\
         OK=\n\
         T=$(mktemp -d) && tar -xzf {asset} -C \"$T\" \\\n\
         \x20 && SRC=$(find \"$T\" -type f -name ceibo-app | head -n 1) && [ -n \"$SRC\" ] \\\n\
         \x20 && cp \"$SRC\" \"$DIR/ceibo-app.new\" && chmod 755 \"$DIR/ceibo-app.new\" \\\n\
         \x20 && mv -f \"$DIR/ceibo-app.new\" \"$DIR/ceibo-app\" && OK=1\n\
         [ -n \"$OK\" ] || {{ rm -f \"$DIR/ceibo-app.new\"; echo failed > {marker}; }}\n\
         [ -z \"$T\" ] || rm -rf \"$T\"\n\
         rm -f {asset}\n\
         {relaunch}"
    )
}

/// Script auxiliar para Windows (PowerShell). Un `.exe` en uso no se puede pisar ni borrar, pero sí
/// renombrar: el viejo se aparta con un nombre único y se borra cuando se pueda. La marca guarda el
/// error. Empieza con BOM: sin él PowerShell 5.1 lo lee como ANSI y rompe las rutas con acentos.
/// Usa solo los módulos propios: abierta desde PowerShell 7, la app hereda los de esa versión y
/// `Expand-Archive` fallaría.
pub fn windows_script(
    asset: &Path,
    install_dir: &Path,
    marker: &Path,
    pid: u32,
    relaunch: Option<&Path>,
) -> String {
    let asset = ps_quote(&asset.display().to_string());
    let dir = ps_quote(&install_dir.display().to_string());
    let marker = ps_quote(&marker.display().to_string());
    let relaunch = relaunch
        .map(|p| {
            format!(
                "Start-Process -FilePath {}\r\n",
                ps_quote(&p.display().to_string())
            )
        })
        .unwrap_or_default();
    format!(
        "\u{feff}$ErrorActionPreference = 'Stop'\r\n\
         $env:PSModulePath = Join-Path $PSHOME 'Modules'\r\n\
         Wait-Process -Id {pid} -ErrorAction SilentlyContinue\r\n\
         $t = Join-Path $env:TEMP ('ceibo-update-' + [guid]::NewGuid())\r\n\
         $exe = Join-Path {dir} 'ceibo-app.exe'\r\n\
         $new = \"$exe.new\"\r\n\
         $old = \"$exe.$([guid]::NewGuid()).old\"\r\n\
         try {{\r\n\
         \x20 Expand-Archive -LiteralPath {asset} -DestinationPath $t\r\n\
         \x20 $src = Get-ChildItem -Path $t -Recurse -Filter 'ceibo-app.exe' | Select-Object -First 1\r\n\
         \x20 if (-not $src) {{ throw 'el paquete no trae ceibo-app.exe' }}\r\n\
         \x20 Copy-Item -LiteralPath $src.FullName -Destination $new -Force\r\n\
         \x20 if (Test-Path -LiteralPath $exe) {{ Move-Item -LiteralPath $exe -Destination $old }}\r\n\
         \x20 Move-Item -LiteralPath $new -Destination $exe\r\n\
         }} catch {{\r\n\
         \x20 if (-not (Test-Path -LiteralPath $exe)) {{ Move-Item -LiteralPath $old -Destination $exe -ErrorAction SilentlyContinue }}\r\n\
         \x20 Remove-Item -LiteralPath $new -Force -ErrorAction SilentlyContinue\r\n\
         \x20 Set-Content -LiteralPath {marker} -Value \"$_\" -ErrorAction SilentlyContinue\r\n\
         }}\r\n\
         if (Test-Path -LiteralPath $exe) {{ Get-ChildItem -LiteralPath {dir} -Filter 'ceibo-app.exe*.old' | Remove-Item -Force -ErrorAction SilentlyContinue }}\r\n\
         Remove-Item -Recurse -Force $t, {asset} -ErrorAction SilentlyContinue\r\n\
         {relaunch}"
    )
}

fn host_os() -> Option<Os> {
    if cfg!(windows) {
        Some(Os::Windows)
    } else if cfg!(target_os = "linux") {
        Some(Os::Linux)
    } else {
        None
    }
}

/// Carpeta donde viven los binarios actuales; error si no se puede escribir en ella.
pub fn install_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("no se encontró el programa: {e}"))?;
    install_dir_for(&exe)
}

/// Copia instalada con Homebrew (el programa está bajo una carpeta `Cellar`).
pub fn is_homebrew_copy(exe: &Path) -> bool {
    exe.components().any(|c| c.as_os_str() == "Cellar")
}

fn install_dir_for(exe: &Path) -> Result<PathBuf, String> {
    if is_homebrew_copy(exe) {
        return Err(
            "Ceibo Cap está instalada con Homebrew: actualizala con `brew upgrade ceibo-cap`"
                .to_string(),
        );
    }
    let dir = exe
        .parent()
        .ok_or("no se encontró la carpeta del programa")?
        .to_path_buf();
    let probe = dir.join(".ceibo-update-test");
    std::fs::File::create(&probe)
        .and_then(|_| std::fs::remove_file(&probe))
        .map_err(|_| {
            format!(
                "no se puede escribir en {} (instalá la versión nueva a mano)",
                dir.display()
            )
        })?;
    Ok(dir)
}

/// Tope de `SHA256SUMS` y de su firma.
const MAX_SUMS_BYTES: u64 = 64 * 1024;
/// Tope de un paquete del release.
const MAX_ASSET_BYTES: u64 = 512 * 1024 * 1024;

/// URL directa de un archivo del release `v<version>`.
pub fn release_asset_url(version: &str, name: &str) -> String {
    format!("https://github.com/{REPO}/releases/download/v{version}/{name}")
}

fn http_error(e: HttpError, failed: String) -> String {
    match e {
        HttpError::NoTool => e.to_string(),
        _ => failed,
    }
}

/// Descarga el paquete de `version` y verifica la firma del release y su SHA-256. Devuelve la ruta
/// del paquete.
pub fn download_and_verify(version: &str) -> Result<PathBuf, String> {
    let os = host_os().ok_or("este sistema se actualiza desde la app de macOS")?;
    let dir = download_dir()?;
    download_and_verify_with(
        &SystemHttp::default(),
        version,
        os,
        package_arch(),
        &dir,
        RELEASE_PUBLIC_KEY,
    )
}

/// Como [`download_and_verify`], con la red, la carpeta y la clave pública inyectables. Solo escribe dentro de `dir`
/// (que vacía antes); ante cualquier falla de verificación borra `dir` y no devuelve nada que instalar.
pub fn download_and_verify_with(
    http: &dyn Http,
    version: &str,
    os: Os,
    arch: &str,
    dir: &Path,
    public_key: &str,
) -> Result<PathBuf, String> {
    if version.starts_with('v') || parse_version(version).is_none() {
        return Err(format!("versión inválida: {version}"));
    }
    let name = asset_name(version, os, arch);
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("no se pudo vaciar la carpeta de descarga: {e}"));
        }
        _ => {}
    }
    std::fs::create_dir_all(dir)
        .map_err(|e| format!("no se pudo crear la carpeta de descarga: {e}"))?;
    let result = fetch_and_check(http, version, &name, dir, public_key);
    if result.is_err() {
        let _ = std::fs::remove_dir_all(dir);
    }
    result
}

fn fetch_and_check(
    http: &dyn Http,
    version: &str,
    name: &str,
    dir: &Path,
    public_key: &str,
) -> Result<PathBuf, String> {
    let sums_path = dir.join("SHA256SUMS");
    http.get(
        &release_asset_url(version, "SHA256SUMS"),
        Some(&sums_path),
        MAX_SUMS_BYTES,
    )
    .map_err(|e| http_error(e, "el release no trae SHA256SUMS".to_string()))?;
    let sums = std::fs::read_to_string(&sums_path)
        .map_err(|_| "el release no trae SHA256SUMS".to_string())?;
    // Las sumas solo valen si las firmó el release: vienen del mismo lugar que el paquete.
    let sig_path = dir.join("SHA256SUMS.sig");
    http.get(
        &release_asset_url(version, "SHA256SUMS.sig"),
        Some(&sig_path),
        MAX_SUMS_BYTES,
    )
    .map_err(|e| http_error(e, "el release no trae la firma SHA256SUMS.sig".to_string()))?;
    let signature = std::fs::read_to_string(&sig_path).unwrap_or_default();
    if !signature_is_valid(sums.as_bytes(), &signature, public_key) {
        return Err("la firma de SHA256SUMS no es válida: se descartó la descarga".to_string());
    }
    let want = expected_hash(&sums, name).ok_or_else(|| format!("SHA256SUMS no lista {name}"))?;
    let asset = dir.join(name);
    http.get(
        &release_asset_url(version, name),
        Some(&asset),
        MAX_ASSET_BYTES,
    )
    .map_err(|e| http_error(e, format!("no se pudo descargar {name}")))?;
    let got = sha256_hex(&asset).map_err(|e| format!("no se pudo leer {name}: {e}"))?;
    if got != want {
        return Err(format!(
            "la suma de {name} no coincide: se descartó la descarga"
        ));
    }
    Ok(asset)
}

/// Lanza el script auxiliar, separado de este proceso. Reemplaza los binarios cuando `pid` termine.
pub fn spawn_apply(asset: &Path, pid: u32, relaunch: Option<&Path>) -> Result<(), String> {
    let os = host_os().ok_or("este sistema se actualiza desde la app de macOS")?;
    let dir = install_dir()?;
    let marker = failed_marker_path()?;
    let (file, body) = match os {
        Os::Linux => (
            "apply.sh",
            linux_script(asset, &dir, &marker, pid, relaunch),
        ),
        Os::Windows => (
            "apply.ps1",
            windows_script(asset, &dir, &marker, pid, relaunch),
        ),
    };
    let script = asset
        .parent()
        .ok_or("ruta de descarga inválida")?
        .join(file);
    std::fs::write(&script, body).map_err(|e| format!("no se pudo escribir el instalador: {e}"))?;
    let mut cmd = match os {
        Os::Linux => {
            let mut c = Command::new("nohup");
            c.arg("sh").arg(&script);
            c
        }
        Os::Windows => {
            let mut c = Command::new("powershell");
            c.args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-File",
            ])
            .arg(&script);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                // CREATE_NO_WINDOW | DETACHED_PROCESS: sigue vivo cuando esta app termina.
                c.creation_flags(0x0800_0000 | 0x0000_0008);
            }
            c
        }
    };
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("no se pudo lanzar el instalador: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_names_match_the_packaging_scripts() {
        assert_eq!(
            asset_name("0.2.0", Os::Linux, "x86_64"),
            "ceibo-0.2.0-linux-x86_64.tar.gz"
        );
        assert_eq!(
            asset_name("0.2.0", Os::Windows, "arm64"),
            "ceibo-0.2.0-windows-arm64.zip"
        );
    }

    #[test]
    fn expected_hash_reads_the_matching_line_only() {
        let h = "a".repeat(64);
        let sums = format!(
            "{h}  ceibo-0.2.0-linux-x86_64.tar.gz\n{}  other.zip\n",
            "b".repeat(64)
        );
        assert_eq!(
            expected_hash(&sums, "ceibo-0.2.0-linux-x86_64.tar.gz"),
            Some(h)
        );
        assert_eq!(expected_hash(&sums, "missing.zip"), None);
        assert_eq!(expected_hash("short  x.zip", "x.zip"), None);
    }

    #[test]
    fn sha256_of_a_known_file() {
        let d = tempfile::tempdir().expect("tmp");
        let p = d.path().join("f");
        std::fs::write(&p, "abc").expect("write");
        assert_eq!(
            sha256_hex(&p).expect("hash"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn scripts_quote_paths_and_wait_for_the_process() {
        let sh = linux_script(
            Path::new("/tmp/it's/a.tar.gz"),
            Path::new("/opt/ceibo app"),
            Path::new("/home/it's/update-failed"),
            42,
            Some(Path::new("/opt/ceibo app/ceibo-app")),
        );
        assert!(sh.contains("kill -0 42"));
        assert!(sh.contains(r"'/tmp/it'\''s/a.tar.gz'"));
        assert!(sh.contains("DIR='/opt/ceibo app'"));
        assert!(sh.contains("nohup '/opt/ceibo app/ceibo-app'"));
        assert!(sh.contains(r"'/home/it'\''s/update-failed'"));
        let ps = windows_script(
            Path::new(r"C:\t\a.zip"),
            Path::new(r"C:\Ceibo's"),
            Path::new(r"C:\u's\update-failed"),
            7,
            None,
        );
        assert!(ps.contains(r"'C:\u''s\update-failed'"));
        assert_eq!(ps_quote("d’Or"), "'d’’Or'");
        assert!(ps.contains("Wait-Process -Id 7"));
        assert!(ps.contains(r"'C:\Ceibo''s'"));
        assert!(!ps.contains("Start-Process"));
    }

    /// `Http` falso: sirve archivos por URL (escribe en `dest`) y anota lo pedido.
    struct Fake {
        files: Vec<(String, Result<Vec<u8>, HttpError>)>,
        asked: std::cell::RefCell<Vec<String>>,
    }
    impl Http for Fake {
        fn get(&self, url: &str, dest: Option<&Path>, _: u64) -> Result<Vec<u8>, HttpError> {
            self.asked.borrow_mut().push(url.to_string());
            let body = self
                .files
                .iter()
                .find(|(u, _)| u == url)
                .map(|(_, b)| b.clone())
                .unwrap_or_else(|| Err(HttpError::Failed(url.into())))?;
            match dest {
                Some(d) => {
                    std::fs::write(d, &body).expect("w");
                    Ok(Vec::new())
                }
                None => Ok(body),
            }
        }
    }

    const NAME: &str = "ceibo-1.2.3-linux-x86_64.tar.gz";
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    /// Firma con una clave de prueba; devuelve (firma, clave pública), las dos en base64.
    fn sign(data: &str) -> (String, String) {
        use base64::{prelude::BASE64_STANDARD, Engine};
        use ed25519_dalek::{Signer, SigningKey};
        let key = SigningKey::from_bytes(&[7; 32]);
        (
            BASE64_STANDARD.encode(key.sign(data.as_bytes()).to_bytes()),
            BASE64_STANDARD.encode(key.verifying_key().to_bytes()),
        )
    }

    fn fake(sums: Result<String, HttpError>, asset: Result<&str, HttpError>) -> Fake {
        let signature = sign(sums.as_deref().unwrap_or_default()).0;
        Fake {
            files: vec![
                (
                    release_asset_url("1.2.3", "SHA256SUMS.sig"),
                    Ok(signature.into_bytes()),
                ),
                (
                    release_asset_url("1.2.3", "SHA256SUMS"),
                    sums.map(String::into_bytes),
                ),
                (
                    release_asset_url("1.2.3", NAME),
                    asset.map(|a| a.as_bytes().to_vec()),
                ),
            ],
            asked: Default::default(),
        }
    }

    fn download(http: &Fake, version: &str, dir: &Path) -> Result<PathBuf, String> {
        download_and_verify_with(http, version, Os::Linux, "x86_64", dir, &sign("").1)
    }

    #[test]
    fn asset_urls_point_at_the_github_release() {
        let u = release_asset_url("1.2.3", NAME);
        assert_eq!(
            u,
            format!("https://github.com/fcireza/ceibo-cap/releases/download/v1.2.3/{NAME}")
        );
        assert!(crate::update::allowed_url(&u));
    }

    #[test]
    fn a_matching_download_is_returned_inside_the_temp_dir() {
        let d = tempfile::tempdir().expect("tmp");
        let dir = d.path().join("ceibo-update-1.2.3");
        let http = fake(Ok(format!("{ABC}  {NAME}\n")), Ok("abc"));
        let asset = download(&http, "1.2.3", &dir).expect("ok");
        assert_eq!(asset, dir.join(NAME));
        assert_eq!(std::fs::read_to_string(&asset).expect("r"), "abc");
        assert_eq!(
            *http.asked.borrow(),
            vec![
                release_asset_url("1.2.3", "SHA256SUMS"),
                release_asset_url("1.2.3", "SHA256SUMS.sig"),
                release_asset_url("1.2.3", NAME)
            ]
        );
    }

    #[test]
    fn a_checksum_mismatch_fails_closed_and_discards_everything() {
        let d = tempfile::tempdir().expect("tmp");
        let dir = d.path().join("u");
        let http = fake(Ok(format!("{ABC}  {NAME}\n")), Ok("tampered"));
        assert_eq!(
            download(&http, "1.2.3", &dir),
            Err(format!(
                "la suma de {NAME} no coincide: se descartó la descarga"
            ))
        );
        assert!(!dir.exists(), "no queda nada para instalar");
    }

    #[test]
    fn an_unsigned_or_badly_signed_release_is_never_installed() {
        let sums = format!("{ABC}  {NAME}\n");
        let (good, _) = sign(&sums);
        let missing = Err(HttpError::Failed("404".into()));
        let invalid = "la firma de SHA256SUMS no es válida: se descartó la descarga";
        for (signature, error) in [
            (missing, "el release no trae la firma SHA256SUMS.sig"),
            (Ok(sign("otras sumas").0.into_bytes()), invalid),
            (Ok(good.as_bytes()[..40].to_vec()), invalid),
            (Ok(b"no es base64".to_vec()), invalid),
            (Ok(Vec::new()), invalid),
        ] {
            let d = tempfile::tempdir().expect("tmp");
            let dir = d.path().join("u");
            let mut http = fake(Ok(sums.clone()), Ok("abc"));
            http.files[0].1 = signature;
            assert_eq!(download(&http, "1.2.3", &dir), Err(error.to_string()));
            assert!(!dir.exists(), "no queda nada para instalar");
            let package = release_asset_url("1.2.3", NAME);
            assert!(!http.asked.borrow().contains(&package), "no se descarga");
        }
        // Firmado, pero con otra clave que la de los releases.
        assert!(!signature_is_valid(
            sums.as_bytes(),
            &good,
            RELEASE_PUBLIC_KEY
        ));
    }

    #[test]
    fn signed_checksums_of_an_older_release_do_not_serve_a_newer_one() {
        let d = tempfile::tempdir().expect("tmp");
        let dir = d.path().join("u");
        let mut http = fake(Ok(format!("{ABC}  {NAME}\n")), Ok("abc"));
        for file in &mut http.files {
            file.0 = file.0.replace("1.2.3", "1.2.4");
        }
        assert_eq!(
            download(&http, "1.2.4", &dir),
            Err("SHA256SUMS no lista ceibo-1.2.4-linux-x86_64.tar.gz".to_string())
        );
        assert!(!dir.exists());
    }

    #[test]
    fn the_release_key_is_the_one_sparkle_uses_on_macos() {
        let plist = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../macOS/Info.plist");
        let plist = std::fs::read_to_string(plist).expect("Info.plist");
        let key = format!("<key>SUPublicEDKey</key><string>{RELEASE_PUBLIC_KEY}</string>");
        assert!(plist.contains(&key));
    }

    #[test]
    fn a_missing_hash_line_fails_closed_without_downloading_the_package() {
        let d = tempfile::tempdir().expect("tmp");
        let dir = d.path().join("u");
        let http = fake(Ok(format!("{ABC}  other.zip\n")), Ok("abc"));
        assert_eq!(
            download(&http, "1.2.3", &dir),
            Err(format!("SHA256SUMS no lista {NAME}"))
        );
        assert!(!dir.exists());
        assert_eq!(http.asked.borrow().len(), 2);
    }

    #[test]
    fn http_errors_and_missing_tools_are_reported() {
        let d = tempfile::tempdir().expect("tmp");
        let dir = d.path().join("u");
        let http = fake(Err(HttpError::Failed("403".into())), Ok("abc"));
        assert_eq!(
            download(&http, "1.2.3", &dir),
            Err("el release no trae SHA256SUMS".to_string())
        );
        let http = fake(
            Ok(format!("{ABC}  {NAME}\n")),
            Err(HttpError::Failed("429".into())),
        );
        assert_eq!(
            download(&http, "1.2.3", &dir),
            Err(format!("no se pudo descargar {NAME}"))
        );
        assert!(!dir.exists());
        let http = fake(Err(HttpError::NoTool), Err(HttpError::NoTool));
        assert_eq!(
            download(&http, "1.2.3", &dir),
            Err("hace falta `curl` (o PowerShell en Windows) para descargar".to_string())
        );
    }

    #[test]
    fn versions_outside_the_strict_pattern_are_never_requested() {
        let d = tempfile::tempdir().expect("tmp");
        for bad in [
            "v1.2.3",
            "1.2.3-rc1",
            "1.2",
            "../1.2.3",
            "1.2.3/x",
            "+1.2.3",
        ] {
            let http = fake(Ok(String::new()), Ok("abc"));
            assert_eq!(
                download(&http, bad, &d.path().join("u")),
                Err(format!("versión inválida: {bad}")),
                "{bad}"
            );
            assert!(http.asked.borrow().is_empty(), "{bad}");
        }
    }

    /// De punta a punta con un `curl` falso: escribe solo dentro de la carpeta temporal.
    #[cfg(unix)]
    #[test]
    fn system_download_uses_curl_with_output_inside_the_temp_dir() {
        let d = tempfile::tempdir().expect("tmp");
        let log = d.path().join("log");
        let (signature, public_key) = sign(&format!("{ABC}  {NAME}\n"));
        // Toma `--output <ruta>` y la URL final; sirve SHA256SUMS o el paquete.
        let body = format!(
            "#!/bin/sh\nout=\nt=\nwhile [ $# -gt 0 ]; do case \"$1\" in --output) out=\"$2\"; shift;; --max-time|--speed-limit|--speed-time) t=\"$t $1 $2\"; shift;; esac; last=\"$1\"; shift; done\n\
             echo \"$out $last |$t\" >> '{log}'\n\
             case \"$last\" in */SHA256SUMS) printf '{ABC}  {NAME}\\n' > \"$out\";; */SHA256SUMS.sig) printf '{signature}' > \"$out\";; */{NAME}) printf abc > \"$out\";; *) exit 22;; esac\n",
            log = log.display()
        );
        let curl = crate::update::tests::script(d.path(), "curl", &body);
        let http = crate::update::SystemHttp {
            curl,
            powershell: None,
        };
        let dir = d.path().join("ceibo-update-1.2.3");
        let asset =
            download_and_verify_with(&http, "1.2.3", Os::Linux, "x86_64", &dir, &public_key)
                .expect("ok");
        assert_eq!(asset, dir.join(NAME));
        let log = std::fs::read_to_string(&log).expect("log");
        for line in log.lines() {
            assert!(line.starts_with(&dir.display().to_string()), "{line}");
        }
        assert_eq!(log.lines().count(), 3);
        // SHA256SUMS y su firma: tope total corto; el paquete: corte por estancamiento y tope total amplio.
        let lines: Vec<&str> = log.lines().collect();
        assert!(
            lines[0].ends_with("/SHA256SUMS | --max-time 30"),
            "{}",
            lines[0]
        );
        assert!(
            lines[1].ends_with("/SHA256SUMS.sig | --max-time 30"),
            "{}",
            lines[1]
        );
        assert!(
            lines[2].ends_with(&format!(
                "/{NAME} | --max-time 3600 --speed-limit 10240 --speed-time 60"
            )),
            "{}",
            lines[2]
        );
    }

    /// Corre el script de Linux de verdad. `binary` es el nombre del archivo dentro del paquete;
    /// `None` deja un paquete dañado. Devuelve el contenido instalado y si dejó la marca.
    #[cfg(unix)]
    fn run_linux_script(binary: Option<&str>) -> (String, bool) {
        let d = tempfile::tempdir().expect("tmp");
        let asset = d.path().join("ceibo-9.9.9-linux-x86_64.tar.gz");
        match binary {
            Some(name) => {
                let pkg = d.path().join("pkg/ceibo-9.9.9-linux-x86_64");
                std::fs::create_dir_all(&pkg).expect("pkg");
                std::fs::write(pkg.join(name), "new-app").expect("w");
                let ok = Command::new("tar")
                    .arg("-czf")
                    .arg(&asset)
                    .arg("-C")
                    .arg(d.path().join("pkg"))
                    .arg("ceibo-9.9.9-linux-x86_64")
                    .status()
                    .expect("tar");
                assert!(ok.success());
            }
            None => std::fs::write(&asset, "no es un tar").expect("w"),
        }
        let install = d.path().join("bin");
        std::fs::create_dir_all(&install).expect("bin");
        std::fs::write(install.join("ceibo-app"), "old-app").expect("w");
        let reopened = d.path().join("reopened");
        let relaunch = crate::update::tests::script(
            d.path(),
            "relaunch",
            &format!("#!/bin/sh\n: > '{}'\n", reopened.display()),
        );
        let marker = d.path().join("update-failed");
        let tmp = d.path().join("tmp");
        std::fs::create_dir_all(&tmp).expect("tmp");
        let script = d.path().join("apply.sh");
        // Un pid que no existe, así que no espera.
        let body = linux_script(
            &asset,
            &install,
            &marker,
            4_000_000,
            Some(Path::new(&relaunch)),
        );
        std::fs::write(&script, body).expect("script");
        let st = Command::new("sh")
            .arg(&script)
            .env("TMPDIR", &tmp)
            .status()
            .expect("sh");
        assert!(st.success());
        for _ in 0..100 {
            if reopened.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(reopened.exists(), "se reabre la app");
        assert!(!install.join("ceibo-app.new").exists());
        assert!(!asset.exists(), "el paquete descargado se borra");
        assert_eq!(std::fs::read_dir(&tmp).expect("tmp").count(), 0);
        let installed = std::fs::read_to_string(install.join("ceibo-app")).expect("r");
        (installed, marker.exists())
    }

    #[cfg(unix)]
    #[test]
    fn linux_script_replaces_the_binaries() {
        assert_eq!(
            run_linux_script(Some("ceibo-app")),
            ("new-app".to_string(), false)
        );
    }

    #[cfg(unix)]
    #[test]
    fn linux_script_keeps_the_old_binary_and_marks_a_corrupt_package() {
        assert_eq!(run_linux_script(None), ("old-app".to_string(), true));
    }

    #[cfg(unix)]
    #[test]
    fn linux_script_marks_a_package_without_the_binary() {
        assert_eq!(
            run_linux_script(Some("otro")),
            ("old-app".to_string(), true)
        );
    }

    #[test]
    fn windows_script_replaces_atomically_and_marks_failures() {
        let ps = windows_script(
            Path::new("a.zip"),
            Path::new("dir"),
            Path::new("marca"),
            7,
            Some(Path::new("app.exe")),
        );
        let at = |s: &str| ps.find(s).unwrap_or_else(|| panic!("falta {s}: {ps}"));
        assert!(at("try {") < at("Expand-Archive"));
        assert!(at("throw") < at("Copy-Item"));
        assert!(ps.contains("Join-Path 'dir' 'ceibo-app.exe'"));
        assert!(
            ps.starts_with('\u{feff}'),
            "PowerShell 5.1 lee como ANSI lo que no trae BOM"
        );
        // El .exe viejo se aparta antes de poner el nuevo y vuelve si algo falla.
        assert!(at("Copy-Item") < at("Move-Item -LiteralPath $exe -Destination $old"));
        assert!(at("-Destination $old") < at("Move-Item -LiteralPath $new -Destination $exe"));
        assert!(at("-Destination $exe\r\n}") < at("catch {"));
        assert!(at("catch {") < at("Move-Item -LiteralPath $old -Destination $exe"));
        assert!(at("catch {") < at("Set-Content -LiteralPath 'marca'"));
        assert!(at("Set-Content") < at("Remove-Item -Recurse"));
        assert!(at("Remove-Item -Recurse") < at("Start-Process"));
    }

    /// Corre el script de Windows de verdad con el PowerShell del sistema, en una carpeta con acentos
    /// y apóstrofo. `before` se antepone para simular fallas. Devuelve lo instalado y si dejó la marca.
    #[cfg(windows)]
    fn run_windows_script(binary: Option<&str>, before: &str, running: bool) -> (String, bool) {
        let powershell = |script: &Path| {
            let ok = Command::new("powershell")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(script)
                .status()
                .expect("powershell");
            assert!(ok.success());
        };
        let d = tempfile::tempdir().expect("tmp");
        let root = d.path().join("José's d’Or");
        let install = root.join("bin");
        std::fs::create_dir_all(&install).expect("bin");
        let exe = install.join("ceibo-app.exe");
        std::fs::write(&exe, "old-app").expect("w");
        // Con `running`, el programa y un resto de otra actualización están en ejecución de verdad.
        let mut children = Vec::new();
        if running {
            let cmd = std::env::var_os("ComSpec").expect("ComSpec");
            for name in ["ceibo-app.exe", "ceibo-app.exe.old"] {
                std::fs::copy(&cmd, install.join(name)).expect("copy");
                children.push(
                    Command::new(install.join(name))
                        .stdin(Stdio::piped())
                        .stdout(Stdio::null())
                        .spawn()
                        .expect("spawn"),
                );
            }
        }
        let asset = root.join("a.zip");
        match binary {
            Some(name) => {
                let pkg = root.join("pkg").join("ceibo-9.9.9");
                std::fs::create_dir_all(&pkg).expect("pkg");
                std::fs::write(pkg.join(name), "new-app").expect("w");
                let zip = root.join("zip.ps1");
                let body = format!(
                    "\u{feff}$ErrorActionPreference = 'Stop'\r\n$env:PSModulePath = Join-Path $PSHOME 'Modules'\r\nCompress-Archive -LiteralPath {} -DestinationPath {}\r\n",
                    ps_quote(&pkg.display().to_string()),
                    ps_quote(&asset.display().to_string())
                );
                std::fs::write(&zip, body).expect("w");
                powershell(&zip);
            }
            None => std::fs::write(&asset, "no es un zip").expect("w"),
        }
        let reopened = root.join("reopened");
        let relaunch = root.join("relaunch.cmd");
        std::fs::write(&relaunch, "@echo x> \"%~dp0reopened\"\r\n").expect("w");
        let marker = root.join("update-failed");
        let body = windows_script(&asset, &install, &marker, 4_000_000, Some(&relaunch));
        let script = root.join("apply.ps1");
        let body = body.trim_start_matches('\u{feff}');
        std::fs::write(&script, format!("\u{feff}{before}\r\n{body}")).expect("w");
        powershell(&script);
        for _ in 0..200 {
            if reopened.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(reopened.exists(), "se reabre la app");
        assert!(!asset.exists(), "el paquete descargado se borra");
        for child in &mut children {
            assert!(child.try_wait().expect("wait").is_none(), "seguía en uso");
            child.kill().expect("kill");
            child.wait().expect("wait");
        }
        // Lo que estaba en uso queda como `.old` hasta la próxima actualización; nada más.
        let left = std::fs::read_dir(&install).expect("bin").count();
        assert_eq!(left, 1 + children.len());
        assert!(!install.join("ceibo-app.exe.new").exists());
        if let Ok(why) = std::fs::read(&marker) {
            eprintln!("marca: {}", String::from_utf8_lossy(&why));
        }
        let installed = std::fs::read(&exe).expect("r");
        let installed = String::from_utf8_lossy(&installed).into_owned();
        (installed, marker.exists())
    }

    #[cfg(windows)]
    #[test]
    fn windows_script_installs_or_keeps_the_old_binary() {
        let new = ("new-app".to_string(), false);
        let old = ("old-app".to_string(), true);
        assert_eq!(run_windows_script(Some("ceibo-app.exe"), "", false), new);
        assert_eq!(run_windows_script(None, "", false), old, "paquete dañado");
        assert_eq!(
            run_windows_script(Some("otro.exe"), "", false),
            old,
            "sin la app"
        );
        // Falla justo al poner el nuevo, con el viejo ya apartado.
        let broken_move = "function Move-Item { [CmdletBinding()] param($LiteralPath, $Destination, [switch]$Force) \
             if ($LiteralPath -like '*.new') { throw 'falla' } \
             Microsoft.PowerShell.Management\\Move-Item -LiteralPath $LiteralPath -Destination $Destination }";
        assert_eq!(
            run_windows_script(Some("ceibo-app.exe"), broken_move, false),
            old,
            "el viejo vuelve a su lugar"
        );
        let result = run_windows_script(Some("ceibo-app.exe"), "", true);
        assert_eq!(result.0.len(), 7, "no se reemplazó el programa en uso");
        assert_eq!(result, new, "programa en uso");
    }

    #[test]
    fn the_failure_marker_is_reported_once() {
        let d = tempfile::tempdir().expect("tmp");
        let marker = d.path().join("update-failed");
        assert!(!take_marker(&marker));
        std::fs::write(&marker, "x").expect("w");
        assert!(take_marker(&marker));
        assert!(!marker.exists());
        assert!(!take_marker(&marker));
    }

    #[test]
    fn the_package_is_downloaded_to_the_user_cache() {
        let cache = dirs::cache_dir().expect("cache");
        assert_eq!(download_dir(), Ok(cache.join("ceibo").join("update")));
    }

    #[cfg(unix)]
    #[test]
    fn an_old_folder_that_cannot_be_removed_stops_the_download() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().expect("tmp");
        let parent = d.path().join("p");
        let dir = parent.join("u");
        std::fs::create_dir_all(&dir).expect("dir");
        let mode = |m| std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(m));
        mode(0o500).expect("ro");
        let http = fake(Ok(format!("{ABC}  {NAME}\n")), Ok("abc"));
        let result = download(&http, "1.2.3", &dir);
        mode(0o700).expect("rw");
        let err = result.expect_err("no se reutiliza");
        assert!(
            err.starts_with("no se pudo vaciar la carpeta de descarga: "),
            "{err}"
        );
        assert!(http.asked.borrow().is_empty());
    }

    #[test]
    fn a_homebrew_copy_is_never_overwritten() {
        let d = tempfile::tempdir().expect("tmp");
        let dir = d.path().join("Cellar/ceibo-cap/1.0/bin");
        std::fs::create_dir_all(&dir).expect("dir");
        let exe = dir.join("ceibo-app");
        assert!(is_homebrew_copy(&exe));
        assert_eq!(
            install_dir_for(&exe),
            Err(
                "Ceibo Cap está instalada con Homebrew: actualizala con `brew upgrade ceibo-cap`"
                    .to_string()
            )
        );
        let other = d.path().join("Cellarium");
        std::fs::create_dir_all(&other).expect("dir");
        assert!(!is_homebrew_copy(&other.join("ceibo-app")));
        assert_eq!(install_dir_for(&other.join("ceibo-app")), Ok(other));
    }
}
