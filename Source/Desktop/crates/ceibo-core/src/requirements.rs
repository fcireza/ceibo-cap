//! «Faltan requisitos» (Windows y Linux): las herramientas del sistema que la app necesita y no
//! puede instalar sola (diseño `design/ceibo-cap/02-una-pagina.html`). Es el análogo de «Faltan
//! permisos» de macOS: una fila por requisito que falta, sin botones, y no oculta ningún ajuste.
//! En macOS no hay filas (allí manda el bloque de permisos de la app de Swift).
//!
//! - `missing` es puro: recibe el sistema, la sesión y un `finder` («¿este programa está en el
//!   PATH?») para probarlo con uno falso.
//! - La app lanza `ffmpeg`, `xprop` y `xwininfo` por nombre (`Command::new`, ver
//!   `process::spawn_ffmpeg` y `windows.rs`), así que se buscan donde los busca `Command::new`
//!   (`is_installed`): en Linux, el `PATH`; en Windows, además y antes, la carpeta de
//!   `ceibo-app.exe`, `%SystemRoot%\System32` y `%SystemRoot%` (Rust no busca en la carpeta actual).
//!
//! Forma del JSON de `ceibo-app requirements --json` (ver `missing_json`; lo lee la extensión de
//! GNOME, `Extensions/GNOME/lib.js`, y lo fija `Extensions/GNOME/fixtures/requirements.json`):
//! `{"missing": [{"id": "ffmpeg", "title": "ffmpeg", "hint": "…"}]}` — `missing` vacío si no falta nada.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// Sistema para el que se calculan los requisitos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    MacOs,
    Windows,
    Linux,
}

/// Sesión gráfica de Linux (en otros sistemas no importa).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Session {
    X11,
    Wayland,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Requirement {
    pub id: &'static str,
    pub title: &'static str,
    pub hint: &'static str,
}

pub const ID_FFMPEG: &str = "ffmpeg";
pub const ID_X11_UTILS: &str = "x11-utils";
pub const ID_X11: &str = "x11";
pub const ID_PULSE_UTILS: &str = "pulseaudio-utils";
pub const ID_GSTREAMER: &str = "gstreamer";

const FFMPEG: Requirement = Requirement {
    id: ID_FFMPEG,
    title: "ffmpeg",
    hint: "Instalalo con winget install ffmpeg (Windows) o con tu gestor de paquetes (Linux)",
};
const X11_UTILS: Requirement = Requirement {
    id: ID_X11_UTILS,
    title: "x11-utils",
    hint: "Trae xprop y xwininfo; la lista de ventanas la necesita. sudo apt install x11-utils",
};
const X11: Requirement = Requirement {
    id: ID_X11,
    title: "Sesión X11",
    hint: "Wayland no está soportado todavía: ceibo-app no puede grabar ahí",
};

/// Opcional (flag `experimental`, ver `app_audio`): sin él se graba igual, con todo el audio.
const PULSE_UTILS: Requirement = Requirement {
    id: ID_PULSE_UTILS,
    title: "pulseaudio-utils (opcional)",
    hint: "Experimental: trae pactl y parec para grabar solo el audio de la app; sin él se graba todo el audio del sistema. sudo apt install pulseaudio-utils",
};

/// Wayland con el flag `experimental`: la captura pasa por `gst-launch-1.0` con el elemento
/// `pipewiresrc` (`ceibo-app/src/wayland.rs`). Aquí solo se buscan los programas; el elemento lo
/// comprueba `wayland::preflight` al grabar.
const GSTREAMER: Requirement = Requirement {
    id: ID_GSTREAMER,
    title: "GStreamer con PipeWire",
    hint: "Experimental: la captura de Wayland necesita gst-launch-1.0 y el elemento pipewiresrc. sudo apt install gstreamer1.0-tools gstreamer1.0-pipewire",
};

/// Línea deshabilitada de «Grabar una app» cuando la lista está vacía (diseño 04).
pub const NO_WINDOWS_TEXT: &str = "No hay ventanas disponibles";
pub const MISSING_XPROP_TEXT: &str = "Falta xprop (paquete x11-utils)";
pub const WINDOWS_LIST_FAILED_TEXT: &str = "No se pudo listar ventanas";

/// Requisitos que faltan, en el orden del diseño: ffmpeg, x11-utils (Linux X11: `xprop` o
/// `xwininfo` ausentes) y Sesión X11 (Linux en Wayland; ahí no se mira x11-utils porque la
/// captura no funciona de todos modos). macOS devuelve siempre una lista vacía.
pub fn missing(os: Os, session: Session, finder: impl Fn(&str) -> bool) -> Vec<Requirement> {
    missing_for(os, session, false, finder)
}

/// Como `missing`; con `experimental`: en Linux X11 suma al final la fila OPCIONAL
/// pulseaudio-utils si faltan `pactl` o `parec` (audio por app, `app_audio`); en Linux Wayland la
/// fila «Sesión X11» se cambia por la REQUERIDA «GStreamer con PipeWire» si faltan
/// `gst-launch-1.0` o `gst-inspect-1.0` (la captura de Wayland no necesita X11). Sin el flag, la
/// salida es la de siempre.
pub fn missing_for(
    os: Os,
    session: Session,
    experimental: bool,
    finder: impl Fn(&str) -> bool,
) -> Vec<Requirement> {
    if os == Os::MacOs {
        return Vec::new();
    }
    let mut out = Vec::new();
    if !finder("ffmpeg") {
        out.push(FFMPEG);
    }
    if os == Os::Linux {
        match session {
            Session::X11 if !(finder("xprop") && finder("xwininfo")) => out.push(X11_UTILS),
            Session::Wayland if experimental => {
                if !(finder("gst-launch-1.0") && finder("gst-inspect-1.0")) {
                    out.push(GSTREAMER);
                }
            }
            Session::Wayland => out.push(X11),
            Session::X11 => {}
        }
        if experimental && session == Session::X11 && !(finder("pactl") && finder("parec")) {
            out.push(PULSE_UTILS);
        }
    }
    out
}

/// Texto de la única línea de «Grabar una app» cuando la lista de ventanas está vacía: en Linux
/// sin x11-utils, qué falta; en Windows la lista vacía solo puede ser un fallo del listado
/// (PowerShell); si no, «No hay ventanas disponibles».
pub fn empty_window_list_text(os: Os, missing: &[Requirement]) -> &'static str {
    match os {
        Os::Linux if missing.iter().any(|r| r.id == ID_X11_UTILS) => MISSING_XPROP_TEXT,
        Os::Windows => WINDOWS_LIST_FAILED_TEXT,
        _ => NO_WINDOWS_TEXT,
    }
}

/// JSON de `ceibo-app requirements --json`: `{"missing": [{"id","title","hint"}]}`, con sangría de
/// 2 espacios y salto de línea final.
pub fn missing_json(missing: &[Requirement]) -> String {
    #[derive(Serialize)]
    struct Out<'a> {
        missing: &'a [Requirement],
    }
    let mut s = serde_json::to_string_pretty(&Out { missing })
        .unwrap_or_else(|_| "{\"missing\": []}".into());
    s.push('\n');
    s
}

/// El sistema de esta compilación. En compilaciones de depuración `CEIBO_TEST_OS=linux` lo
/// fuerza (el mismo gancho de pruebas que `record` y `windows --json`).
pub fn host_os() -> Os {
    #[cfg(debug_assertions)]
    if std::env::var("CEIBO_TEST_OS").as_deref() == Ok("linux") {
        return Os::Linux;
    }
    if cfg!(target_os = "windows") {
        Os::Windows
    } else if cfg!(target_os = "linux") {
        Os::Linux
    } else {
        Os::MacOs
    }
}

/// La sesión según `XDG_SESSION_TYPE` y `WAYLAND_DISPLAY` (la misma regla que `windows::is_wayland`).
pub fn session_from_env() -> Session {
    let wayland = crate::windows::is_wayland(
        std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
        std::env::var("WAYLAND_DISPLAY").ok().as_deref(),
    );
    if wayland {
        Session::Wayland
    } else {
        Session::X11
    }
}

/// Carpetas donde `Command::new(name)` busca un programa, en orden. Pura: todo viene de afuera.
/// Windows (como `std::process::Command`): la carpeta del ejecutable que corre (`exe_dir`), la del
/// sistema (`%SystemRoot%\System32`), la de Windows (`%SystemRoot%`) y después el `PATH`. Los
/// demás sistemas: solo el `PATH`.
pub fn search_dirs(
    os: Os,
    exe_dir: Option<&Path>,
    system_root: Option<&Path>,
    path: &[PathBuf],
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if os == Os::Windows {
        out.extend(exe_dir.map(Path::to_path_buf));
        if let Some(root) = system_root {
            out.push(root.join("System32"));
            out.push(root.to_path_buf());
        }
    }
    out.extend(path.iter().cloned());
    out
}

/// ¿Hay un `name` ejecutable en alguna de `dirs`? Con `exts` (Windows: `PATHEXT`) también prueba
/// `name` + extensión, como `ffmpeg.exe`. `is_exec` decide qué cuenta como ejecutable.
pub fn find_in_dirs(
    name: &str,
    dirs: &[PathBuf],
    exts: &[String],
    is_exec: impl Fn(&Path) -> bool,
) -> bool {
    dirs.iter().any(|dir| {
        is_exec(&dir.join(name))
            || exts
                .iter()
                .any(|e| is_exec(&dir.join(format!("{name}{e}"))))
    })
}

/// Las carpetas reales de este proceso (lee el entorno y `current_exe`).
fn host_search_dirs() -> Vec<PathBuf> {
    let path: Vec<PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if cfg!(windows) {
        let exe = std::env::current_exe().ok();
        let exe_dir = exe.as_deref().and_then(Path::parent);
        let root = std::env::var_os("SystemRoot").map(PathBuf::from);
        search_dirs(Os::Windows, exe_dir, root.as_deref(), &path)
    } else {
        path
    }
}

/// Extensiones de `PATHEXT` en Windows (como `.EXE`); ninguna en los demás sistemas.
fn host_exts() -> Vec<String> {
    if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT;.COM".into())
            .split(';')
            .filter(|e| !e.is_empty())
            .map(str::to_string)
            .collect()
    } else {
        Vec::new()
    }
}

/// ¿`Command::new(name)` encontraría `name`? En Linux, en el `PATH`; en Windows también junto a
/// `ceibo-app.exe` y en las carpetas del sistema, con las extensiones de `PATHEXT`.
pub fn is_installed(name: &str) -> bool {
    find_in_dirs(name, &host_search_dirs(), &host_exts(), is_executable)
}

#[cfg(unix)]
fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(p: &Path) -> bool {
    p.is_file()
}

/// Lo que falta ahora en este sistema (lee el entorno y el disco: llamarlo fuera del hilo de la
/// interfaz).
pub fn current() -> Vec<Requirement> {
    current_with(false)
}

/// `current` con el flag `experimental` de los ajustes (suma las filas opcionales).
pub fn current_with(experimental: bool) -> Vec<Requirement> {
    missing_for(host_os(), session_from_env(), experimental, is_installed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(os: Os, session: Session, present: &[&str]) -> Vec<&'static str> {
        missing(os, session, |n| present.contains(&n))
            .iter()
            .map(|r| r.id)
            .collect()
    }

    /// Audio por app (experimental, Linux X11): pulseaudio-utils es OPCIONAL y solo aparece con el
    /// flag encendido y `pactl` o `parec` ausentes; nunca en Wayland, Windows ni macOS.
    #[test]
    fn pulseaudio_utils_is_optional_and_only_with_the_flag() {
        let base = ["ffmpeg", "xprop", "xwininfo"];
        let ids_exp = |os, session, present: &[&str], exp| -> Vec<&'static str> {
            missing_for(os, session, exp, |n| present.contains(&n))
                .iter()
                .map(|r| r.id)
                .collect()
        };
        assert!(ids_exp(Os::Linux, Session::X11, &base, false).is_empty());
        assert_eq!(
            ids_exp(Os::Linux, Session::X11, &base, true),
            [ID_PULSE_UTILS]
        );
        let with_pactl = ["ffmpeg", "xprop", "xwininfo", "pactl"];
        assert_eq!(
            ids_exp(Os::Linux, Session::X11, &with_pactl, true),
            [ID_PULSE_UTILS]
        );
        let all = ["ffmpeg", "xprop", "xwininfo", "pactl", "parec"];
        assert!(ids_exp(Os::Linux, Session::X11, &all, true).is_empty());
        // Wayland con el flag pide GStreamer (no X11); sin él, «Sesión X11».
        assert_eq!(
            ids_exp(Os::Linux, Session::Wayland, &base, true),
            [ID_GSTREAMER]
        );
        assert_eq!(ids_exp(Os::Linux, Session::Wayland, &base, false), [ID_X11]);
        assert!(ids_exp(Os::Windows, Session::X11, &["ffmpeg"], true).is_empty());
        assert!(ids_exp(Os::MacOs, Session::X11, &[], true).is_empty());
        let r = &missing_for(Os::Linux, Session::X11, true, |n| base.contains(&n))[0];
        assert!(r.title.contains("opcional"), "{}", r.title);
        // `missing` (sin flag) no cambia.
        assert_eq!(
            missing(Os::Linux, Session::X11, |n| base.contains(&n)),
            Vec::new()
        );
    }

    /// Wayland con `experimental`: el requisito real es GStreamer (`gst-launch-1.0` y `gst-inspect-1.0`,
    /// con el plugin `pipewiresrc`) y ffmpeg, NO una sesión X11. Sin el flag, la lista no cambia.
    #[test]
    fn wayland_with_the_flag_asks_for_gstreamer_instead_of_x11() {
        let ids_exp = |present: &[&str], exp| -> Vec<&'static str> {
            missing_for(Os::Linux, Session::Wayland, exp, |n| present.contains(&n))
                .iter()
                .map(|r| r.id)
                .collect()
        };
        let all = ["ffmpeg", "gst-launch-1.0", "gst-inspect-1.0"];
        assert!(ids_exp(&all, true).is_empty());
        assert_eq!(ids_exp(&[], true), ["ffmpeg", ID_GSTREAMER]);
        assert_eq!(ids_exp(&["ffmpeg", "gst-launch-1.0"], true), [ID_GSTREAMER]);
        assert_eq!(
            ids_exp(&["ffmpeg", "gst-inspect-1.0"], true),
            [ID_GSTREAMER]
        );
        // xprop/xwininfo no cuentan en Wayland con el flag.
        assert!(ids_exp(
            &["ffmpeg", "gst-launch-1.0", "gst-inspect-1.0", "xprop"],
            true
        )
        .is_empty());
        // Sin el flag: byte a byte lo de siempre (fila «Sesión X11»).
        assert_eq!(ids_exp(&all, false), [ID_X11]);
        assert_eq!(ids_exp(&[], false), ["ffmpeg", ID_X11]);
        let r = &missing_for(Os::Linux, Session::Wayland, true, |n| n == "ffmpeg")[0];
        assert!(r.hint.contains("pipewiresrc"), "{}", r.hint);
        // Otros sistemas y X11 no cambian con el flag (Windows/X11 no piden GStreamer).
        assert!(missing_for(Os::Windows, Session::Wayland, true, |n| n == "ffmpeg").is_empty());
        assert!(missing_for(Os::MacOs, Session::Wayland, true, |_| false).is_empty());
        assert_eq!(
            missing_for(Os::Linux, Session::X11, true, |n| n != "gst-launch-1.0"
                && n != "pactl")
            .iter()
            .map(|r| r.id)
            .collect::<Vec<_>>(),
            [ID_PULSE_UTILS]
        );
    }

    #[test]
    fn windows_only_needs_ffmpeg() {
        assert!(ids(Os::Windows, Session::X11, &["ffmpeg"]).is_empty());
        assert_eq!(ids(Os::Windows, Session::X11, &[]), ["ffmpeg"]);
        // la sesión no cuenta fuera de Linux
        assert_eq!(ids(Os::Windows, Session::Wayland, &[]), ["ffmpeg"]);
    }

    #[test]
    fn linux_x11_needs_both_xprop_and_xwininfo() {
        let all = ["ffmpeg", "xprop", "xwininfo"];
        assert!(ids(Os::Linux, Session::X11, &all).is_empty());
        assert_eq!(ids(Os::Linux, Session::X11, &[]), ["ffmpeg", "x11-utils"]);
        assert_eq!(
            ids(Os::Linux, Session::X11, &["ffmpeg", "xprop"]),
            ["x11-utils"]
        );
        assert_eq!(
            ids(Os::Linux, Session::X11, &["ffmpeg", "xwininfo"]),
            ["x11-utils"]
        );
    }

    #[test]
    fn linux_wayland_asks_for_an_x11_session() {
        assert_eq!(
            ids(
                Os::Linux,
                Session::Wayland,
                &["ffmpeg", "xprop", "xwininfo"]
            ),
            ["x11"]
        );
        assert_eq!(ids(Os::Linux, Session::Wayland, &[]), ["ffmpeg", "x11"]);
    }

    #[test]
    fn macos_has_its_own_permission_block() {
        assert!(ids(Os::MacOs, Session::X11, &[]).is_empty());
        assert!(ids(Os::MacOs, Session::Wayland, &[]).is_empty());
    }

    #[test]
    fn titles_and_hints_follow_design_02() {
        let all = missing(Os::Linux, Session::X11, |_| false);
        let x11 = missing(Os::Linux, Session::Wayland, |_| true);
        let rows: Vec<_> = all.iter().chain(&x11).map(|r| (r.title, r.hint)).collect();
        assert_eq!(
            rows,
            [
                (
                    "ffmpeg",
                    "Instalalo con winget install ffmpeg (Windows) o con tu gestor de paquetes (Linux)"
                ),
                (
                    "x11-utils",
                    "Trae xprop y xwininfo; la lista de ventanas la necesita. sudo apt install x11-utils"
                ),
                (
                    "Sesión X11",
                    "Wayland no está soportado todavía: ceibo-app no puede grabar ahí"
                ),
            ]
        );
    }

    #[test]
    fn empty_window_list_text_per_system() {
        let none = missing(Os::Linux, Session::X11, |_| true);
        let no_utils = missing(Os::Linux, Session::X11, |n| n != "xprop");
        assert_eq!(
            empty_window_list_text(Os::Linux, &no_utils),
            "Falta xprop (paquete x11-utils)"
        );
        assert_eq!(
            empty_window_list_text(Os::Linux, &none),
            "No hay ventanas disponibles"
        );
        assert_eq!(
            empty_window_list_text(Os::Windows, &[]),
            "No se pudo listar ventanas"
        );
        assert_eq!(
            empty_window_list_text(Os::MacOs, &[]),
            "No hay ventanas disponibles"
        );
    }

    #[test]
    fn json_shape() {
        assert_eq!(missing_json(&[]), "{\n  \"missing\": []\n}\n");
        let v: serde_json::Value =
            serde_json::from_str(&missing_json(&missing(Os::Windows, Session::X11, |_| {
                false
            })))
            .expect("json");
        assert_eq!(v["missing"][0]["id"], "ffmpeg");
        assert_eq!(v["missing"][0]["title"], "ffmpeg");
        assert!(v["missing"][0]["hint"].is_string());
    }

    #[cfg(unix)]
    #[test]
    fn is_installed_finds_only_executables() {
        // Lee el PATH real: solo comprueba algo que existe en todo Unix.
        assert!(is_installed("sh"));
        assert!(!is_installed("ceibo-no-existe-este-programa"));
    }

    #[test]
    fn windows_searches_next_to_the_app_and_the_system_folders_before_path() {
        let exe_dir = Path::new("C:\\Program Files\\Ceibo");
        let root = Path::new("C:\\Windows");
        let path = [PathBuf::from("C:\\tools")];
        // Esperados armados con `join`, como el código (en Unix `\\` no separa, pero da igual).
        assert_eq!(
            search_dirs(Os::Windows, Some(exe_dir), Some(root), &path),
            [
                exe_dir.to_path_buf(),
                root.join("System32"),
                root.to_path_buf(),
                PathBuf::from("C:\\tools"),
            ]
        );
        assert_eq!(
            search_dirs(Os::Windows, None, None, &path),
            [PathBuf::from("C:\\tools")]
        );
    }

    #[test]
    fn linux_and_macos_search_only_path() {
        let path = [PathBuf::from("/usr/bin")];
        for os in [Os::Linux, Os::MacOs] {
            assert_eq!(
                search_dirs(
                    os,
                    Some(Path::new("/opt/ceibo")),
                    Some(Path::new("/")),
                    &path
                ),
                [PathBuf::from("/usr/bin")]
            );
        }
    }

    #[test]
    fn an_ffmpeg_next_to_the_app_counts_as_installed_on_windows() {
        let exe_dir = Path::new("/apps/ceibo");
        let shipped = exe_dir.join("ffmpeg.exe");
        let exts = [".EXE".to_string(), ".exe".to_string()];
        let exec = |p: &Path| p == shipped.as_path();
        let finder = |name: &str| {
            let dirs = search_dirs(Os::Windows, Some(exe_dir), None, &[]);
            find_in_dirs(name, &dirs, &exts, exec)
        };
        assert!(missing(Os::Windows, Session::X11, finder).is_empty());
        // Solo en el PATH (sin la carpeta de la app) faltaría.
        let path_only = |name: &str| {
            let dirs = search_dirs(Os::Linux, Some(exe_dir), None, &[]);
            find_in_dirs(name, &dirs, &exts, exec)
        };
        assert_eq!(
            missing(Os::Windows, Session::X11, path_only)
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            ["ffmpeg"]
        );
    }

    #[test]
    fn an_ffmpeg_in_system32_counts_as_installed_on_windows() {
        let root = Path::new("/win");
        let shipped = root.join("System32").join("ffmpeg.exe");
        let exts = [".exe".to_string()];
        let dirs = search_dirs(Os::Windows, None, Some(root), &[]);
        assert!(find_in_dirs("ffmpeg", &dirs, &exts, |p: &Path| p == shipped.as_path()));
        assert!(!find_in_dirs("xprop", &dirs, &exts, |p: &Path| p == shipped.as_path()));
    }
}
