//! Subcomandos sin ventana de `ceibo-app` (los que lanza la extensión de GNOME).
//! Son el contrato de stdout que interpreta `Extensions/GNOME/lib.js`.

use std::path::Path;
#[cfg(unix)]
use std::process::Stdio;
use std::process::{Command, Output};

fn app() -> Command {
    Command::new(env!("CARGO_BIN_EXE_ceibo-app"))
}

fn run(settings: &Path, args: &[&str]) -> Output {
    app()
        .env("CEIBO_SETTINGS_PATH", settings)
        .args(args)
        .output()
        .expect("run ceibo-app")
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn settings_default_then_set_persists() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("sub").join("s.json");
    let o = run(&s, &["settings"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(out(&o).contains("\"fps\": 30"));
    assert!(!s.exists());
    let o = run(&s, &["settings", "set", "quality", "small"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(out(&o), "Ajuste guardado: quality = small\n");
    let o = run(&s, &["settings"]);
    assert!(out(&o).contains("\"fps\": 15"));
    assert!(out(&o).contains("\"codec\": \"hevc\""));
}

#[test]
fn contract_settings_default_matches_fixture() {
    // Sin normalizar nada: la extensión lee este JSON tal cual (Extensions/GNOME/fixtures/settings.json).
    let dir = tempfile::tempdir().expect("tmp");
    let o = run(&dir.path().join("s.json"), &["settings"]);
    assert_eq!(o.status.code(), Some(0));
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../Extensions/GNOME/fixtures/settings.json");
    assert_eq!(
        out(&o),
        std::fs::read_to_string(p).expect("fixture settings.json")
    );
}

#[test]
fn invalid_input_exits_2_and_does_not_write() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("s.json");
    let o = run(&s, &["settings", "set", "fps", "24"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).starts_with("Error: Valor inválido"));
    assert!(out(&o).is_empty());
    assert!(!s.exists());
    for args in [
        &["settings", "otra"][..],
        &["update"],
        &["requirements"],
        &["requirements", "--xml"],
        &["record", "--nada"],
    ] {
        let o = run(&s, args);
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        assert!(out(&o).is_empty());
    }
}

#[cfg(unix)]
mod stubs {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Stdio;

    /// Crea el ejecutable falso `f` sin carrera ETXTBSY ("Text file busy") en Linux:
    /// si este proceso lo abriera para escribir, un `fork` concurrente de otro hilo
    /// heredaría el descriptor hasta su `exec` y ejecutar el script fallaría. El cuerpo
    /// va a un archivo auxiliar y `cp` (otro proceso) crea el ejecutable.
    fn write_exe(f: &std::path::Path, body: &str) {
        let src = f.with_file_name(format!(
            ".{}.src",
            f.file_name().expect("name").to_string_lossy()
        ));
        {
            let mut w = std::fs::File::create(&src).expect("script");
            std::io::Write::write_all(&mut w, body.as_bytes()).expect("script");
            w.sync_all().expect("sync");
        }
        let st = std::process::Command::new("/bin/cp")
            .arg(&src)
            .arg(f)
            .status()
            .expect("cp");
        assert!(st.success(), "cp {st}");
        std::fs::set_permissions(f, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }

    /// Directorio con un ejecutable falso `name` y el PATH que lo antepone.
    fn with_stub(name: &str, script: &str) -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().expect("tmp");
        let bin = dir.path().join("bin");
        std::fs::create_dir(&bin).expect("bin");
        let f = bin.join(name);
        write_exe(&f, script);
        let path = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        (dir, path)
    }

    /// Como `with_stub`, pero deja el ejecutable en el `bin` ya creado de `dir`.
    fn with_stub_in(dir: &tempfile::TempDir, name: &str, script: &str, path: &str) -> ((), String) {
        let f = dir.path().join("bin").join(name);
        write_exe(&f, script);
        ((), path.to_string())
    }

    fn record_with_fake(script: &str, existing_output: bool) -> (Output, usize) {
        let (o, ticks, _) = record_with_fake_target(script, existing_output);
        (o, ticks)
    }

    /// Como `record_with_fake`, y devuelve también la ruta de salida pedida (para normalizarla).
    fn record_with_fake_target(script: &str, existing_output: bool) -> (Output, usize, String) {
        record_with_fake_args(script, existing_output, &["--seconds", "1"])
    }

    /// `record` con stdin cerrado, el ffmpeg falso `script` y las opciones `extra` antes de `--output`.
    fn record_with_fake_args(
        script: &str,
        existing_output: bool,
        extra: &[&str],
    ) -> (Output, usize, String) {
        let (dir, path) = with_stub("ffmpeg", script);
        let target = dir.path().join("out").join("a.mp4");
        if existing_output {
            std::fs::create_dir_all(target.parent().expect("parent")).expect("dir");
            std::fs::write(&target, "x").expect("write");
        }
        let o = app()
            .env("CEIBO_SETTINGS_PATH", dir.path().join("s.json"))
            .env("CEIBO_TEST_OS", "linux")
            .env_remove("XDG_SESSION_TYPE")
            .env_remove("WAYLAND_DISPLAY")
            .env("PATH", path)
            .stdin(Stdio::null())
            .arg("record")
            .args(extra)
            .arg("--output")
            .arg(&target)
            .output()
            .expect("run ceibo-app");
        // Latidos que el ffmpeg falso escribe mientras sigue vivo (ver `eof_on_stdin_does_not_stop_early`).
        let ticks = std::fs::read_to_string(dir.path().join("bin/ffmpeg.ticks"))
            .map(|t| t.lines().count())
            .unwrap_or(0);
        (o, ticks, target.display().to_string())
    }

    #[test]
    fn failing_ffmpeg_exits_1_without_saved_message() {
        let (o, _) = record_with_fake("#!/bin/sh\nexit 1\n", false);
        assert_eq!(o.status.code(), Some(1), "{}", err(&o));
        assert!(out(&o).starts_with("Archivo: "));
        assert!(!out(&o).contains("Grabación guardada"));
        assert!(err(&o).contains("ffmpeg terminó con error"));
    }

    #[test]
    fn eof_on_stdin_does_not_stop_early() {
        // Sin `--seconds` y con stdin cerrado, solo ffmpeg puede terminar la grabación: el falso
        // late 5 veces y sale solo, salvo que antes le llegue `q` por stdin (eso sería cortar en el
        // EOF). Los latidos se cuentan desde que el falso arranca, no desde que arranca la app: en
        // macOS el primer `exec` de un script recién creado puede tardar ~1 s, y con `--seconds 1`
        // el plazo vencía antes de que el falso latiera 3 veces (falla intermitente en paralelo).
        // El lector queda bloqueado en `read` (READY) antes del primer latido, así un `q` ya
        // enviado se ve en el siguiente. `exec 3<&0`: un proceso en segundo plano de `sh` pierde su stdin.
        let script = "#!/bin/sh\nLOG=\"$0.ticks\"\nSTOP=\"$0.stop\"\nREADY=\"$0.ready\"\nexec 3<&0\n( : > \"$READY\"; read l <&3 && : > \"$STOP\" ) &\nwhile [ ! -e \"$READY\" ]; do sleep 0.01; done\nsleep 0.05\nfor i in 1 2 3 4 5; do [ -e \"$STOP\" ] && exit 0; echo t >> \"$LOG\"; sleep 0.1; done\nexit 0\n";
        let (o, ticks, _) = record_with_fake_args(script, false, &[]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let text = out(&o);
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("Archivo: ") && lines[0].ends_with("a.mp4"));
        assert_eq!(lines[1], "Grabando… presiona Enter para detener.");
        assert!(lines[2].starts_with("Grabación guardada: ") && lines[2].ends_with("a.mp4"));
        assert_eq!(ticks, 5, "el ffmpeg falso recibió `q` tras {ticks} latidos");
    }

    #[test]
    fn existing_output_exits_2_and_is_left_alone() {
        let (o, ticks) = record_with_fake("#!/bin/sh\nexit 0\n", true);
        assert_eq!(o.status.code(), Some(2), "{}", err(&o));
        assert!(err(&o).contains("ya existe"));
        assert!(out(&o).is_empty());
        assert_eq!(ticks, 0);
    }

    /// `record` con un ffmpeg falso que guarda sus argumentos; devuelve la salida y esos argumentos.
    fn record_args(extra: &[&str]) -> (Output, Vec<String>) {
        let script = "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$0.args\"\nSTOP=\"$0.stop\"\nexec 3<&0\n( read l <&3; : > \"$STOP\" ) &\nwhile [ ! -e \"$STOP\" ]; do sleep 0.1; done\nexit 0\n";
        let (dir, path) = with_stub("ffmpeg", script);
        let target = dir.path().join("out").join("a.mp4");
        let o = app()
            .env("CEIBO_SETTINGS_PATH", dir.path().join("s.json"))
            .env("CEIBO_TEST_OS", "linux")
            .env_remove("XDG_SESSION_TYPE")
            .env_remove("WAYLAND_DISPLAY")
            .env("PATH", path)
            .stdin(Stdio::null())
            .args(["record", "--seconds", "1", "--output"])
            .arg(&target)
            .args(extra)
            .output()
            .expect("run ceibo-app");
        let args = std::fs::read_to_string(dir.path().join("bin/ffmpeg.args"))
            .map(|t| t.lines().map(String::from).collect())
            .unwrap_or_default();
        (o, args)
    }

    #[test]
    fn record_window_passes_the_window_id_to_x11grab() {
        let (o, args) = record_args(&["--window", "0x1a00003"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let at = args
            .iter()
            .position(|a| a == "-window_id")
            .expect("-window_id");
        assert_eq!(args[at + 1], "0x1a00003");
        assert_eq!(args[at + 2], "-i");
    }

    #[test]
    fn record_app_area_grabs_the_rectangle_with_x11grab() {
        let (o, args) = record_args(&["--app-area", "100,50,800,600"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let at = args
            .iter()
            .position(|a| a == "-video_size")
            .expect("-video_size");
        assert_eq!(args[at + 1], "800x600");
        assert_eq!(args[at + 2], "-i");
        assert_eq!(args[at + 3], ":0.0+100,50");
        assert!(!args.iter().any(|a| a == "-window_id"));
    }

    /// `record --app` con `xprop`/`xwininfo` falsos (ver `FAKE_XPROP`); devuelve salida y args de ffmpeg.
    fn record_app(name: &str, root: &str) -> (Output, Vec<String>) {
        let script = "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$0.args\"\nSTOP=\"$0.stop\"\nexec 3<&0\n( read l <&3; : > \"$STOP\" ) &\nwhile [ ! -e \"$STOP\" ]; do sleep 0.1; done\nexit 0\n";
        let (dir, path) = with_stub("ffmpeg", script);
        let xwininfo = format!(
            "#!/bin/sh\nif [ \"$1\" = \"-root\" ]; then\n{root}\nexit 0\nfi\n{}",
            FAKE_XWININFO.trim_start_matches("#!/bin/sh\n")
        );
        let (_k1, path) = with_stub_in(&dir, "xwininfo", &xwininfo, &path);
        let (_k2, path) = with_stub_in(&dir, "xprop", FAKE_XPROP, &path);
        let target = dir.path().join("out").join("a.mp4");
        let o = app()
            .env("CEIBO_SETTINGS_PATH", dir.path().join("s.json"))
            .env("CEIBO_TEST_OS", "linux")
            .env("DISPLAY", ":0")
            .env_remove("XDG_SESSION_TYPE")
            .env_remove("WAYLAND_DISPLAY")
            .env("PATH", path)
            .stdin(Stdio::null())
            .args(["record", "--seconds", "1", "--output"])
            .arg(&target)
            .args(["--app", name])
            .output()
            .expect("run ceibo-app");
        let args = std::fs::read_to_string(dir.path().join("bin/ffmpeg.args"))
            .map(|t| t.lines().map(String::from).collect())
            .unwrap_or_default();
        (o, args)
    }

    const ROOT_1920: &str = "printf '%s\\n' '  Absolute upper-left X:  0' '  Absolute upper-left Y:  0' '  Width: 1920' '  Height: 1080' '  Map State: IsViewable'";

    #[test]
    fn record_app_resolves_the_area_of_the_apps_windows() {
        // Firefox: (100,50,800,600) y (-20,200,801,600) → recortada a x≥0: 0,50 → 900x750
        let (o, args) = record_app("firefox", ROOT_1920);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let at = args
            .iter()
            .position(|a| a == "-video_size")
            .expect("-video_size");
        assert_eq!(args[at + 1], "900x750");
        assert_eq!(args[at + 3], ":0.0+0,50");
    }

    #[test]
    fn record_app_without_visible_windows_exits_1_and_records_nothing() {
        // XTerm está sin mapear: no tiene geometría.
        let (o, args) = record_app("XTerm", ROOT_1920);
        assert_eq!(o.status.code(), Some(1));
        assert!(
            err(&o).contains("«XTerm» no tiene ventanas visibles"),
            "{}",
            err(&o)
        );
        assert!(args.is_empty(), "ffmpeg no debía arrancar");
        let (o, _) = record_app("Nada", ROOT_1920);
        assert_eq!(o.status.code(), Some(1));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn record_app_area_is_rejected_on_macos() {
        let dir = tempfile::tempdir().expect("tmp");
        for flags in [
            &["--app-area", "0,0,100,100"][..],
            &["--app", "Firefox"][..],
        ] {
            let mut a = vec!["record"];
            a.extend_from_slice(flags);
            let o = run(&dir.path().join("s.json"), &a);
            assert_eq!(o.status.code(), Some(2));
            assert!(
                err(&o).contains("solo está disponible en Windows y Linux (X11)"),
                "{}",
                err(&o)
            );
            assert!(out(&o).is_empty());
        }
    }

    #[test]
    fn record_without_window_still_captures_the_screen() {
        let (o, args) = record_args(&[]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert!(!args.iter().any(|a| a == "-window_id"));
        assert!(args.iter().any(|a| a == "x11grab"));
    }

    /// `record` sin `--output`, con `saveDir` = `save_dir` (`None`: archivo de ajustes viejo, sin la
    /// clave) y la carpeta personal en un temporal (la carpeta por defecto queda adentro).
    /// Devuelve la salida y el temporal (que se borra al soltarlo).
    fn record_to_save_dir(save_dir: Option<&str>) -> (Output, tempfile::TempDir) {
        let (dir, path) = with_stub("ffmpeg", "#!/bin/sh\nexit 0\n");
        let home = dir.path().join("home");
        std::fs::create_dir(&home).expect("home");
        let s = dir.path().join("s.json");
        let json = match save_dir {
            Some(d) => serde_json::json!({ "saveDir": d }).to_string(),
            None => r#"{"mic":false}"#.to_string(),
        };
        std::fs::write(&s, json).expect("settings");
        let o = app()
            .env("CEIBO_SETTINGS_PATH", &s)
            .env("CEIBO_TEST_OS", "linux")
            .env("HOME", &home)
            .env_remove("XDG_CONFIG_HOME")
            .env_remove("XDG_VIDEOS_DIR")
            .env_remove("XDG_SESSION_TYPE")
            .env_remove("WAYLAND_DISPLAY")
            .env("PATH", path)
            .stdin(Stdio::null())
            .args(["record", "--seconds", "1"])
            .output()
            .expect("run ceibo-app");
        (o, dir)
    }

    /// La carpeta del archivo que anuncia `Archivo: …` en stdout.
    fn announced_dir(o: &Output) -> std::path::PathBuf {
        let text = out(o);
        let line = text.lines().next().unwrap_or_default();
        let file = line.strip_prefix("Archivo: ").expect("línea Archivo");
        Path::new(file).parent().expect("carpeta").to_path_buf()
    }

    #[test]
    fn record_uses_the_chosen_save_dir() {
        let chosen = tempfile::tempdir().expect("tmp");
        let (o, _d) = record_to_save_dir(Some(&chosen.path().display().to_string()));
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert_eq!(announced_dir(&o), chosen.path());
        assert!(!err(&o).contains("no está disponible"), "{}", err(&o));
    }

    #[test]
    fn record_falls_back_to_the_default_folder_with_a_notice() {
        let gone = tempfile::tempdir().expect("tmp");
        let missing = gone.path().join("usb-desconectado");
        let (o, d) = record_to_save_dir(Some(&missing.display().to_string()));
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let used = announced_dir(&o);
        assert!(
            used.starts_with(d.path().join("home")),
            "{}",
            used.display()
        );
        assert!(used.ends_with("Grabaciones"));
        assert_eq!(
            err(&o),
            format!(
                "Aviso: La carpeta elegida no está disponible; se usa {}.\n",
                used.display()
            )
        );
        assert!(!missing.exists(), "no crea la carpeta elegida");
    }

    #[test]
    fn record_with_an_old_settings_file_uses_the_default_folder_silently() {
        let (o, d) = record_to_save_dir(None);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        let used = announced_dir(&o);
        assert!(used.starts_with(d.path().join("home")) && used.ends_with("Grabaciones"));
        assert_eq!(err(&o), "");
    }

    #[test]
    fn record_window_without_id_exits_2() {
        let dir = tempfile::tempdir().expect("tmp");
        let o = run(&dir.path().join("s.json"), &["record", "--window"]);
        assert_eq!(o.status.code(), Some(2));
        assert!(err(&o).starts_with("Error: Falta el valor de --window"));
        assert!(out(&o).is_empty());
    }

    /// `curl` falso: responde el JSON de `releases/latest` solo si le piden esa URL de la API.
    const FAKE_CURL_LATEST: &str = "#!/bin/sh\nfor a in \"$@\"; do last=\"$a\"; done\n\
        [ \"$last\" = https://api.github.com/repos/fcireza/ceibo-cap/releases/latest ] || exit 22\n\
        echo '{\"tag_name\":\"v99.0.0\",\"html_url\":\"https://x/y\",\"prerelease\":false,\"draft\":false}'\n";

    fn update_json(path: &str) -> Output {
        let dir = tempfile::tempdir().expect("tmp");
        app()
            .env("CEIBO_SETTINGS_PATH", dir.path().join("s.json"))
            .env("PATH", path)
            .args(["update", "--json"])
            .output()
            .expect("run ceibo-app")
    }

    #[test]
    fn update_json_reports_a_newer_release() {
        let (_keep, path) = with_stub("curl", FAKE_CURL_LATEST);
        let o = update_json(&path);
        assert_eq!(o.status.code(), Some(0));
        let v: serde_json::Value = serde_json::from_str(&out(&o)).expect("json");
        assert_eq!(v["available"], true);
        assert_eq!(v["latest"], "99.0.0");
        assert_eq!(v["url"], "https://x/y");
        assert!(v["current"].is_string());
    }

    #[test]
    fn update_json_without_curl_says_nothing_is_available() {
        let empty = tempfile::tempdir().expect("tmp");
        let o = update_json(&empty.path().display().to_string());
        assert_eq!(o.status.code(), Some(0));
        let v: serde_json::Value = serde_json::from_str(&out(&o)).expect("json");
        assert_eq!(v["available"], false);
        assert!(v["latest"].is_null() && v["url"].is_null());
    }

    #[test]
    fn update_json_treats_rate_limits_and_http_errors_as_no_info() {
        // `curl --fail` sale con 22 ante 403/429/404: sin aviso y sin error visible.
        let (_keep, path) = with_stub("curl", "#!/bin/sh\necho 'HTTP 403' >&2\nexit 22\n");
        let o = update_json(&path);
        assert_eq!(o.status.code(), Some(0));
        let v: serde_json::Value = serde_json::from_str(&out(&o)).expect("json");
        assert_eq!(v["available"], false);
        assert!(v["latest"].is_null() && v["url"].is_null());
    }

    // --- Contrato con la extensión de GNOME: stdout/stderr igual, byte a byte, a
    // `Extensions/GNOME/fixtures/*`, que `Extensions/GNOME/lib.test.mjs` pasa por `lib.js`.
    // Única normalización: la ruta de salida real -> `{OUTPUT}` (y, en `update`, la versión
    // del paquete entre comillas -> `{CURRENT}`). Nada más se toca.

    fn fixture(name: &str) -> String {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../Extensions/GNOME/fixtures");
        std::fs::read_to_string(p.join(name)).unwrap_or_else(|e| panic!("fixture {name}: {e}"))
    }

    fn normalize(text: &str, output: &str) -> String {
        text.replace(output, "{OUTPUT}").replace(
            &format!("\"{}\"", env!("CARGO_PKG_VERSION")),
            "\"{CURRENT}\"",
        )
    }

    #[test]
    fn contract_record_success_matches_fixture() {
        let script = "#!/bin/sh\nSTOP=\"$0.stop\"\nexec 3<&0\n( read l <&3; : > \"$STOP\" ) &\nwhile [ ! -e \"$STOP\" ]; do sleep 0.1; done\nexit 0\n";
        let (o, _, target) = record_with_fake_target(script, false);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert_eq!(
            normalize(&out(&o), &target),
            fixture("record-success.stdout")
        );
    }

    #[test]
    fn contract_record_ffmpeg_failure_matches_fixtures() {
        let (o, _, target) = record_with_fake_target("#!/bin/sh\nexit 1\n", false);
        assert_eq!(o.status.code(), Some(1));
        assert_eq!(
            normalize(&out(&o), &target),
            fixture("record-ffmpeg-failed.stdout")
        );
        assert_eq!(
            normalize(&err(&o), &target),
            fixture("record-ffmpeg-failed.stderr")
        );
    }

    #[test]
    fn contract_record_existing_output_matches_fixture() {
        let (o, _, target) = record_with_fake_target("#!/bin/sh\nexit 0\n", true);
        assert_eq!(o.status.code(), Some(2));
        assert!(out(&o).is_empty());
        assert_eq!(
            normalize(&err(&o), &target),
            fixture("record-exists.stderr")
        );
    }

    /// `windows --json` en una sesión X11 falsa: un `xprop` falso con cinco ventanas.
    fn windows_json(session: Option<&str>, path: &str) -> Output {
        let dir = tempfile::tempdir().expect("tmp");
        let mut cmd = app();
        cmd.env("CEIBO_SETTINGS_PATH", dir.path().join("s.json"))
            .env("CEIBO_TEST_OS", "linux")
            .env("DISPLAY", ":0")
            .env_remove("XDG_SESSION_TYPE")
            .env_remove("WAYLAND_DISPLAY")
            .env("PATH", path)
            .args(["windows", "--json"]);
        if let Some(s) = session {
            cmd.env("XDG_SESSION_TYPE", s);
        }
        cmd.output().expect("run ceibo-app")
    }

    const FAKE_XPROP: &str = r#"#!/bin/sh
if [ "$1" = "-root" ]; then
  echo '_NET_CLIENT_LIST(WINDOW): window id # 0x2200007, 0x1a00003, 0x4400001, 0x1a00004, 0x5500001'
  exit 0
fi
case "$2" in
  0x1a00003) printf '%s\n' 'WM_CLASS(STRING) = "navigator", "Firefox"' '_NET_WM_NAME(UTF8_STRING) = "Inicio — Mozilla Firefox"' ;;
  0x1a00004) printf '%s\n' 'WM_CLASS(STRING) = "navigator", "firefox"' '_NET_WM_NAME(UTF8_STRING) = "Wikipedia \"la enciclopedia\""' ;;
  0x2200007) printf '%s\n' 'WM_CLASS(STRING) = "xterm", "XTerm"' '_NET_WM_NAME:  not found.' 'WM_NAME(STRING) = "xterm"' ;;
  0x4400001) printf '%s\n' 'WM_CLASS(STRING) = "panel", "Panel"' 'WM_NAME(STRING) = "Panel"' '_NET_WM_WINDOW_TYPE(ATOM) = _NET_WM_WINDOW_TYPE_DOCK' ;;
  0x5500001) printf '%s\n' 'WM_CLASS(STRING) = "ghost", "Ghost"' 'WM_NAME(STRING) = ""' ;;
esac
"#;

    /// `xwininfo` falso: dos ventanas visibles y una sin mapear (esa no lleva geometría).
    const FAKE_XWININFO: &str = r#"#!/bin/sh
case "$2" in
  0x1a00003) printf '%s\n' '  Absolute upper-left X:  100' '  Absolute upper-left Y:  50' '  Width: 800' '  Height: 600' '  Map State: IsViewable' ;;
  0x1a00004) printf '%s\n' '  Absolute upper-left X:  -20' '  Absolute upper-left Y:  200' '  Width: 801' '  Height: 600' '  Map State: IsViewable' ;;
  *) printf '%s\n' '  Absolute upper-left X:  0' '  Absolute upper-left Y:  0' '  Width: 80' '  Height: 24' '  Map State: IsUnMapped' ;;
esac
"#;

    #[test]
    fn contract_windows_json_matches_fixture() {
        let (_keep, path) = with_stub("xprop", FAKE_XPROP);
        let (_keep2, path2) = with_stub("xwininfo", FAKE_XWININFO);
        let path = format!("{path2}:{path}");
        let o = windows_json(None, &path);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert_eq!(out(&o), fixture("windows.json"));
    }

    #[test]
    fn windows_json_is_an_empty_list_on_wayland_or_without_xprop() {
        let (_keep, path) = with_stub("xprop", FAKE_XPROP);
        let o = windows_json(Some("wayland"), &path);
        assert_eq!((o.status.code(), out(&o).as_str()), (Some(0), "[]\n"));
        let empty = tempfile::tempdir().expect("tmp");
        let o = windows_json(None, &empty.path().display().to_string());
        assert_eq!((o.status.code(), out(&o).as_str()), (Some(0), "[]\n"));
    }

    /// `requirements --json` con un PATH falso: solo los ejecutables de `present` (nada del sistema).
    fn requirements_json(session: Option<&str>, present: &[&str]) -> Output {
        let dir = tempfile::tempdir().expect("tmp");
        let bin = dir.path().join("bin");
        std::fs::create_dir(&bin).expect("bin");
        for name in present {
            let f = bin.join(name);
            write_exe(&f, "#!/bin/sh\nexit 0\n");
        }
        let mut cmd = app();
        cmd.env("CEIBO_SETTINGS_PATH", dir.path().join("s.json"))
            .env("CEIBO_TEST_OS", "linux")
            .env_remove("XDG_SESSION_TYPE")
            .env_remove("WAYLAND_DISPLAY")
            .env("PATH", &bin)
            .args(["requirements", "--json"]);
        if let Some(s) = session {
            cmd.env("XDG_SESSION_TYPE", s);
        }
        cmd.output().expect("run ceibo-app")
    }

    #[test]
    fn contract_requirements_json_matches_fixture() {
        // Linux X11 sin ffmpeg y con xprop pero sin xwininfo: filas ffmpeg y x11-utils.
        let o = requirements_json(None, &["xprop"]);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert!(err(&o).is_empty());
        assert_eq!(out(&o), fixture("requirements.json"));
    }

    #[test]
    fn requirements_json_is_empty_when_nothing_is_missing_and_asks_for_x11_on_wayland() {
        let o = requirements_json(None, &["ffmpeg", "xprop", "xwininfo"]);
        assert_eq!(
            (o.status.code(), out(&o).as_str()),
            (Some(0), "{\n  \"missing\": []\n}\n")
        );
        let o = requirements_json(Some("wayland"), &["ffmpeg", "xprop", "xwininfo"]);
        assert_eq!(o.status.code(), Some(0));
        let v: serde_json::Value = serde_json::from_str(&out(&o)).expect("json");
        assert_eq!(v["missing"][0]["id"], "x11");
        assert_eq!(v["missing"][0]["title"], "Sesión X11");
        assert_eq!(v["missing"].as_array().map(Vec::len), Some(1));
    }

    #[test]
    fn contract_update_json_matches_fixtures() {
        let (_keep, path) = with_stub("curl", FAKE_CURL_LATEST);
        let o = update_json(&path);
        assert_eq!(o.status.code(), Some(0));
        assert_eq!(normalize(&out(&o), "\0"), fixture("update-available.json"));
        let empty = tempfile::tempdir().expect("tmp");
        let o = update_json(&empty.path().display().to_string());
        assert_eq!(o.status.code(), Some(0));
        assert_eq!(normalize(&out(&o), "\0"), fixture("update-none.json"));
    }
}

#[test]
fn settings_set_shortcut_stores_the_canonical_form_or_exits_2() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("s.json");
    let o = run(&s, &["settings", "set", "shortcut", "shift+ctrl+k"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(out(&run(&s, &["settings"])).contains("\"shortcut\": \"Ctrl+Shift+K\""));
    let before = std::fs::read_to_string(&s).expect("read");
    let o = run(&s, &["settings", "set", "shortcut", "K"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).starts_with("Error: Valor inválido «K» para shortcut"));
    assert!(out(&o).is_empty());
    assert_eq!(std::fs::read_to_string(&s).expect("read"), before);
}

#[cfg(unix)]
#[test]
fn record_refuses_on_wayland_with_the_gnome_message() {
    let dir = tempfile::tempdir().expect("tmp");
    let target = dir.path().join("out").join("a.mp4");
    let o = app()
        .env("CEIBO_SETTINGS_PATH", dir.path().join("s.json"))
        .env("CEIBO_TEST_OS", "linux")
        .env("XDG_SESSION_TYPE", "wayland")
        .env("PATH", dir.path())
        .stdin(Stdio::null())
        .args(["record", "--seconds", "1", "--output"])
        .arg(&target)
        .output()
        .expect("run ceibo-app");
    assert_eq!(o.status.code(), Some(1));
    assert!(err(&o)
        .contains("En Wayland la captura es experimental: activala en Ajustes → Experimental, o iniciá sesión con X11 si tu sistema lo ofrece."));
    assert_eq!(out(&o), "");
    assert!(!target.exists());
}

#[test]
fn settings_set_save_dir_stores_resets_and_rejects_relative_paths() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("s.json");
    // Ruta absoluta del sistema que corre la prueba (en Windows `C:\…`, en Unix `/…`).
    let chosen = dir.path().join("Grabar aquí");
    let chosen_text = chosen.display().to_string();
    let o = run(&s, &["settings", "set", "save-dir", &chosen_text]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert_eq!(
        out(&o),
        format!("Ajuste guardado: save-dir = {chosen_text}\n")
    );
    let shown: serde_json::Value =
        serde_json::from_str(&out(&run(&s, &["settings"]))).expect("json");
    assert_eq!(shown["saveDir"], chosen_text.as_str());
    assert!(!chosen.exists(), "no crea la carpeta");

    // Relativa: código 2, mensaje en español y el archivo queda igual.
    let before = std::fs::read_to_string(&s).expect("read");
    for bad in ["Videos", "./Videos"] {
        let o = run(&s, &["settings", "set", "save-dir", bad]);
        assert_eq!(o.status.code(), Some(2), "{bad}");
        assert_eq!(
            err(&o),
            format!(
                "Error: «Guardar en» necesita una ruta completa (por ejemplo /home/vos/Videos o D:\\Videos), no «{bad}».\n"
            )
        );
        assert!(out(&o).is_empty());
        assert_eq!(std::fs::read_to_string(&s).expect("read"), before);
    }

    // Vacío: vuelve a la carpeta por defecto.
    let o = run(&s, &["settings", "set", "save-dir", ""]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(out(&o), "Ajuste guardado: save-dir = \n");
    let shown: serde_json::Value =
        serde_json::from_str(&out(&run(&s, &["settings"]))).expect("json");
    assert_eq!(shown["saveDir"], "");
}

#[test]
fn settings_set_save_dir_rejected_without_a_file_writes_nothing() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("s.json");
    let o = run(&s, &["settings", "set", "save-dir", "C:Videos"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(!s.exists());
}

#[test]
fn settings_set_experimental_persists_and_rejects_invalid() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("s.json");
    let o = run(&s, &["settings"]);
    assert!(out(&o).contains("\"experimental\": false"));
    let o = run(&s, &["settings", "set", "experimental", "quizás"]);
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(err(&o), "Error: Valor inválido «quizás»: usa on u off\n");
    assert!(out(&o).is_empty());
    assert!(!s.exists());
    for (v, want) in [("true", true), ("off", false), ("sí", true), ("0", false)] {
        let o = run(&s, &["settings", "set", "experimental", v]);
        assert_eq!(o.status.code(), Some(0), "{v}");
        assert_eq!(out(&o), format!("Ajuste guardado: experimental = {v}\n"));
        let o = run(&s, &["settings"]);
        assert!(
            out(&o).contains(&format!("\"experimental\": {want}")),
            "{v}"
        );
    }
    let before = std::fs::read_to_string(&s).expect("read");
    let o = run(&s, &["settings", "set", "experimental", "x"]);
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(std::fs::read_to_string(&s).expect("read"), before);
}

#[test]
fn settings_usage_lists_the_keys_including_save_dir() {
    let dir = tempfile::tempdir().expect("tmp");
    let o = run(&dir.path().join("s.json"), &["settings", "otra"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).starts_with("Error: Uso: ceibo-app settings [set <clave> <valor>]."));
    assert!(err(&o).contains("save-dir (ruta completa;"));
    assert!(err(&o).contains("reveal-on-stop, experimental, shortcut,"));
}
