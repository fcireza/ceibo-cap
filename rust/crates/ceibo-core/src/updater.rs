//! Instalar una versión nueva en Windows y Linux: descarga el paquete del release con `gh`, verifica
//! su SHA-256 contra `SHA256SUMS` y deja un script auxiliar que espera a que el programa termine,
//! reemplaza `ceibo` y `ceibo-app` y, si se pide, vuelve a abrir la app.
//!
//! Lo puro (nombres, sumas, scripts) se prueba aparte; descargar y lanzar el script hacen E/S.

use crate::update::REPO;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Linux,
    Windows,
}

/// Nombre del paquete del release para este sistema (mismo patrón que `linux/build.sh` y `windows/build.ps1`).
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

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Script auxiliar para Linux: espera al proceso, reemplaza los binarios y reabre si corresponde.
pub fn linux_script(asset: &Path, install_dir: &Path, pid: u32, relaunch: Option<&Path>) -> String {
    let asset = sh_quote(&asset.display().to_string());
    let dir = sh_quote(&install_dir.display().to_string());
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
         T=$(mktemp -d) || exit 1\n\
         tar -xzf {asset} -C \"$T\" || exit 1\n\
         DIR={dir}\n\
         for f in ceibo ceibo-app; do\n\
         \x20 SRC=$(find \"$T\" -type f -name \"$f\" | head -n 1)\n\
         \x20 [ -n \"$SRC\" ] || continue\n\
         \x20 cp \"$SRC\" \"$DIR/$f.new\" && chmod 755 \"$DIR/$f.new\" && mv -f \"$DIR/$f.new\" \"$DIR/$f\"\n\
         done\n\
         rm -rf \"$T\" {asset}\n\
         {relaunch}"
    )
}

/// Script auxiliar para Windows (PowerShell).
pub fn windows_script(
    asset: &Path,
    install_dir: &Path,
    pid: u32,
    relaunch: Option<&Path>,
) -> String {
    let asset = ps_quote(&asset.display().to_string());
    let dir = ps_quote(&install_dir.display().to_string());
    let relaunch = relaunch
        .map(|p| {
            format!(
                "Start-Process -FilePath {}\r\n",
                ps_quote(&p.display().to_string())
            )
        })
        .unwrap_or_default();
    format!(
        "$ErrorActionPreference = 'Stop'\r\n\
         Wait-Process -Id {pid} -ErrorAction SilentlyContinue\r\n\
         $t = Join-Path $env:TEMP ('ceibo-update-' + [guid]::NewGuid())\r\n\
         Expand-Archive -LiteralPath {asset} -DestinationPath $t\r\n\
         foreach ($f in 'ceibo.exe', 'ceibo-app.exe') {{\r\n\
         \x20 $src = Get-ChildItem -Path $t -Recurse -Filter $f | Select-Object -First 1\r\n\
         \x20 if ($src) {{ Copy-Item -LiteralPath $src.FullName -Destination {dir} -Force }}\r\n\
         }}\r\n\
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

/// Descarga el paquete de `version` y verifica su SHA-256. Devuelve la ruta del paquete.
pub fn download_and_verify(version: &str) -> Result<PathBuf, String> {
    let os = host_os().ok_or("este sistema se actualiza desde la app de macOS")?;
    let name = asset_name(version, os, package_arch());
    let dir = std::env::temp_dir().join(format!("ceibo-update-{version}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("no se pudo crear la carpeta temporal: {e}"))?;
    let status = Command::new("gh")
        .args([
            "release",
            "download",
            &format!("v{version}"),
            "--repo",
            REPO,
            "--pattern",
            &name,
            "--pattern",
            "SHA256SUMS",
            "--dir",
        ])
        .arg(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| "hace falta la CLI `gh` con sesión para descargar".to_string())?;
    if !status.success() {
        return Err(format!("no se pudo descargar {name}"));
    }
    let sums = std::fs::read_to_string(dir.join("SHA256SUMS"))
        .map_err(|_| "el release no trae SHA256SUMS".to_string())?;
    let want = expected_hash(&sums, &name).ok_or_else(|| format!("SHA256SUMS no lista {name}"))?;
    let asset = dir.join(&name);
    let got = sha256_hex(&asset).map_err(|e| format!("no se pudo leer {name}: {e}"))?;
    if got != want {
        let _ = std::fs::remove_dir_all(&dir);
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
    let (file, body) = match os {
        Os::Linux => ("apply.sh", linux_script(asset, &dir, pid, relaunch)),
        Os::Windows => ("apply.ps1", windows_script(asset, &dir, pid, relaunch)),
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
            42,
            Some(Path::new("/opt/ceibo app/ceibo-app")),
        );
        assert!(sh.contains("kill -0 42"));
        assert!(sh.contains(r"'/tmp/it'\''s/a.tar.gz'"));
        assert!(sh.contains("DIR='/opt/ceibo app'"));
        assert!(sh.contains("nohup '/opt/ceibo app/ceibo-app'"));
        let ps = windows_script(Path::new(r"C:\t\a.zip"), Path::new(r"C:\Ceibo's"), 7, None);
        assert!(ps.contains("Wait-Process -Id 7"));
        assert!(ps.contains(r"'C:\Ceibo''s'"));
        assert!(!ps.contains("Start-Process"));
    }

    /// Corre el script de Linux de verdad con un paquete falso: reemplaza los binarios y no deja basura.
    #[cfg(unix)]
    #[test]
    fn linux_script_replaces_the_binaries() {
        let d = tempfile::tempdir().expect("tmp");
        let pkg = d.path().join("pkg/ceibo-9.9.9-linux-x86_64");
        std::fs::create_dir_all(&pkg).expect("pkg");
        std::fs::write(pkg.join("ceibo"), "new-cli").expect("w");
        std::fs::write(pkg.join("ceibo-app"), "new-app").expect("w");
        let asset = d.path().join("ceibo-9.9.9-linux-x86_64.tar.gz");
        let ok = Command::new("tar")
            .arg("-czf")
            .arg(&asset)
            .arg("-C")
            .arg(d.path().join("pkg"))
            .arg("ceibo-9.9.9-linux-x86_64")
            .status()
            .expect("tar");
        assert!(ok.success());
        let install = d.path().join("bin");
        std::fs::create_dir_all(&install).expect("bin");
        std::fs::write(install.join("ceibo"), "old-cli").expect("w");
        std::fs::write(install.join("ceibo-app"), "old-app").expect("w");
        let script = d.path().join("apply.sh");
        // pid 1 + 1 millón: un proceso que no existe, así que no espera.
        std::fs::write(&script, linux_script(&asset, &install, 4_000_000, None)).expect("script");
        let st = Command::new("sh").arg(&script).status().expect("sh");
        assert!(st.success());
        assert_eq!(
            std::fs::read_to_string(install.join("ceibo")).expect("r"),
            "new-cli"
        );
        assert_eq!(
            std::fs::read_to_string(install.join("ceibo-app")).expect("r"),
            "new-app"
        );
        assert!(!install.join("ceibo.new").exists());
        assert!(!asset.exists(), "el paquete descargado se borra");
    }
}
