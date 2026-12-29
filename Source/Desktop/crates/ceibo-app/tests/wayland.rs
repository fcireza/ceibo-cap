//! `ceibo-app record` en una sesión Wayland (simulada con CEIBO_TEST_OS=linux y
//! XDG_SESSION_TYPE=wayland): el rechazo de siempre sin `experimental`, y con él los mensajes
//! claros (sin colgarse) cuando falta GStreamer, su plugin de PipeWire o el portal.
//! Nada de esto toca un portal, PipeWire ni GStreamer reales.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

const REFUSAL: &str =
    "Error: En Wayland la captura es experimental: activala en Ajustes → Experimental, o iniciá sesión con X11 si tu sistema lo ofrece.\n";

/// Ejecutable falso `name` en `bin` (sin carrera ETXTBSY: lo crea `cp`, otro proceso).
fn stub(bin: &Path, name: &str, body: &str) {
    let src = bin.join(format!(".{name}.src"));
    std::fs::write(&src, body).expect("script");
    let dst = bin.join(name);
    let st = Command::new("/bin/cp")
        .arg(&src)
        .arg(&dst)
        .status()
        .expect("cp");
    assert!(st.success());
    std::fs::set_permissions(&dst, std::fs::Permissions::from_mode(0o755)).expect("chmod");
}

struct Sandbox {
    dir: tempfile::TempDir,
}

impl Sandbox {
    fn new(experimental: Option<bool>) -> Self {
        let dir = tempfile::tempdir().expect("tmp");
        std::fs::create_dir(dir.path().join("bin")).expect("bin");
        if let Some(v) = experimental {
            std::fs::write(
                dir.path().join("s.json"),
                format!("{{\"experimental\": {v}}}"),
            )
            .expect("settings");
        }
        Self { dir }
    }

    fn bin(&self) -> std::path::PathBuf {
        self.dir.path().join("bin")
    }

    /// `record` en «Wayland» con un PATH que contiene solo los falsos de `bin`.
    fn record(&self, extra: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ceibo-app"))
            .env("CEIBO_SETTINGS_PATH", self.dir.path().join("s.json"))
            .env("CEIBO_TEST_OS", "linux")
            .env("XDG_SESSION_TYPE", "wayland")
            .env_remove("WAYLAND_DISPLAY")
            .env("PATH", self.bin())
            // Un bus inexistente: la conexión falla al instante, sin portal real.
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/ceibo-no-such-bus")
            .stdin(Stdio::null())
            .arg("record")
            .args(extra)
            .arg("--output")
            .arg(self.dir.path().join("out").join("a.mp4"))
            .output()
            .expect("run ceibo-app")
    }
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn without_experimental_the_refusal_is_exactly_the_same_on_headless() {
    for experimental in [None, Some(false)] {
        let s = Sandbox::new(experimental);
        // Aunque haya herramientas, sin el ajuste no se intenta nada.
        stub(&s.bin(), "gst-launch-1.0", "#!/bin/sh\nexit 0\n");
        stub(&s.bin(), "gst-inspect-1.0", "#!/bin/sh\nexit 0\n");
        let o = s.record(&[]);
        assert_eq!(o.status.code(), Some(1), "{}", err(&o));
        assert_eq!(err(&o), REFUSAL);
        assert!(out(&o).is_empty());
        assert!(!s.dir.path().join("out").exists());
    }
}

#[test]
fn a_wayland_display_alone_also_triggers_the_refusal() {
    let s = Sandbox::new(Some(false));
    let o = Command::new(env!("CARGO_BIN_EXE_ceibo-app"))
        .env("CEIBO_SETTINGS_PATH", s.dir.path().join("s.json"))
        .env("CEIBO_TEST_OS", "linux")
        .env_remove("XDG_SESSION_TYPE")
        .env("WAYLAND_DISPLAY", "wayland-0")
        .stdin(Stdio::null())
        .args(["record", "--output"])
        .arg(s.dir.path().join("a.mp4"))
        .output()
        .expect("run");
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(err(&o), REFUSAL);
}

#[test]
fn experimental_without_gst_launch_says_so_and_exits_1() {
    let s = Sandbox::new(Some(true));
    let o = s.record(&[]);
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    assert!(
        err(&o).starts_with("Error: Falta GStreamer (gst-launch-1.0)"),
        "{}",
        err(&o)
    );
    assert!(out(&o).is_empty());
}

#[test]
fn experimental_without_the_pipewire_plugin_says_so() {
    let s = Sandbox::new(Some(true));
    stub(&s.bin(), "gst-launch-1.0", "#!/bin/sh\nexit 0\n");
    stub(&s.bin(), "gst-inspect-1.0", "#!/bin/sh\nexit 1\n");
    let o = s.record(&[]);
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    assert!(err(&o).contains("pipewiresrc"), "{}", err(&o));
    assert!(out(&o).is_empty());
}

#[test]
fn experimental_without_the_compositor_element_names_it_and_exits_1() {
    let s = Sandbox::new(Some(true));
    stub(&s.bin(), "gst-launch-1.0", "#!/bin/sh\nexit 0\n");
    // Solo `compositor` falta: `gst-inspect-1.0 <elemento>` falla para ese nombre.
    stub(
        &s.bin(),
        "gst-inspect-1.0",
        "#!/bin/sh\n[ \"$1\" = compositor ] && exit 1\nexit 0\n",
    );
    let o = s.record(&[]);
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    assert!(
        err(&o).starts_with("Error: Falta el elemento de GStreamer «compositor»"),
        "{}",
        err(&o)
    );
    assert!(out(&o).is_empty());
}

#[test]
fn experimental_without_a_portal_reports_it_and_does_not_hang() {
    let s = Sandbox::new(Some(true));
    stub(&s.bin(), "gst-launch-1.0", "#!/bin/sh\nexit 0\n");
    stub(&s.bin(), "gst-inspect-1.0", "#!/bin/sh\nexit 0\n");
    let o = s.record(&[]);
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    assert!(
        err(&o).starts_with(
            "Error: No se pudo conectar con el portal de escritorio (xdg-desktop-portal)"
        ),
        "{}",
        err(&o)
    );
    assert!(out(&o).is_empty());
    assert!(!s.dir.path().join("out").join("a.mp4").exists());
}

#[test]
fn experimental_rejects_window_selection_flags_on_wayland() {
    let s = Sandbox::new(Some(true));
    for extra in [
        &["--window", "0x1a"][..],
        &["--app", "firefox"],
        &["--app-area", "1,2,30,40"],
    ] {
        let o = s.record(extra);
        assert_eq!(o.status.code(), Some(2), "{extra:?}: {}", err(&o));
        assert!(err(&o).contains("selector del sistema"), "{}", err(&o));
    }
}

#[test]
fn an_existing_output_is_still_refused_first() {
    let s = Sandbox::new(Some(true));
    std::fs::create_dir_all(s.dir.path().join("out")).expect("dir");
    std::fs::write(s.dir.path().join("out").join("a.mp4"), "x").expect("write");
    let o = s.record(&[]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("ya existe"));
}

#[test]
fn a_portal_failure_names_the_log_and_the_log_holds_the_error() {
    use std::os::unix::fs::PermissionsExt;
    let s = Sandbox::new(Some(true));
    stub(&s.bin(), "gst-launch-1.0", "#!/bin/sh\nexit 0\n");
    stub(&s.bin(), "gst-inspect-1.0", "#!/bin/sh\nexit 0\n");
    let o = s.record(&[]);
    let log = s.dir.path().join("wayland-last.log");
    assert_eq!(o.status.code(), Some(1), "{}", err(&o));
    assert!(
        err(&o).contains(&format!("Registro: {}", log.display())),
        "{}",
        err(&o)
    );
    let text = std::fs::read_to_string(&log).expect("registro");
    assert!(
        text.contains("[ceibo] error: No se pudo conectar con el portal"),
        "{text}"
    );
    assert_eq!(
        std::fs::metadata(&log).expect("meta").permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn without_experimental_no_log_is_created() {
    let s = Sandbox::new(Some(false));
    let o = s.record(&[]);
    assert_eq!(err(&o), REFUSAL);
    assert!(!s.dir.path().join("wayland-last.log").exists());
}
