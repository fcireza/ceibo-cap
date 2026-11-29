use std::process::{Command, Output};

fn run(settings: &std::path::Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ceibo"))
        .env("CEIBO_SETTINGS_PATH", settings)
        .args(args)
        .output()
        .expect("run ceibo")
}

fn out(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn version_and_help() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("s.json");
    let o = run(&s, &["version"]);
    assert_eq!(o.status.code(), Some(0));
    assert_eq!(out(&o), "ceibo 0.1.0\n");
    let o = run(&s, &["help"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(out(&o).contains("ceibo dry-run"));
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
    assert!(out(&o).contains("Ajuste guardado"));
    let o = run(&s, &["settings"]);
    assert!(out(&o).contains("\"fps\": 15"));
    assert!(out(&o).contains("\"codec\": \"hevc\""));
}

#[test]
fn invalid_setting_exits_2_and_does_not_write() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("s.json");
    let o = run(&s, &["settings", "set", "fps", "24"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("Valor inválido"));
    assert!(!s.exists());
    assert_eq!(run(&s, &["bailar"]).status.code(), Some(2));
}

#[test]
fn dry_run_linux_prints_command() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("s.json");
    run(&s, &["settings", "set", "quality", "normal"]);
    let o = run(
        &s,
        &[
            "dry-run",
            "--os",
            "linux",
            "--output",
            "/tmp/Mis Videos/a.mp4",
            "--window",
            "0x1a",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let text = out(&o);
    assert!(text.starts_with("ffmpeg -f x11grab -framerate 30 -window_id 0x1a -i :0.0 "));
    assert!(text.contains("-f pulse -i @DEFAULT_MONITOR@"));
    assert!(text.contains("-vf scale=-2:1080"));
    assert!(text.trim_end().ends_with("\"/tmp/Mis Videos/a.mp4\""));
}

#[test]
fn dry_run_windows_system_audio_warns_and_continues() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("s.json");
    let o = run(&s, &["dry-run", "--os", "windows", "--output", "o.mp4"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(err(&o).contains(
        "Aviso: El audio del sistema todavía no está disponible en Windows; se graba sin él."
    ));
    assert!(out(&o).starts_with("ffmpeg -f gdigrab "));
    assert!(out(&o).contains(" -an "));
}

#[test]
fn dry_run_windows_with_mic_device() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("s.json");
    run(&s, &["settings", "set", "system-audio", "off"]);
    run(&s, &["settings", "set", "mic", "on"]);
    let o = run(&s, &["dry-run", "--os", "windows", "--output", "o.mp4"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(err(&o).contains("--mic-device"));
    let o = run(
        &s,
        &[
            "dry-run",
            "--os",
            "windows",
            "--output",
            "o.mp4",
            "--mic-device",
            "Mi Mic",
        ],
    );
    assert_eq!(o.status.code(), Some(0));
    assert!(out(&o).contains("-f dshow -i \"audio=Mi Mic\""));
}

#[test]
fn bad_flags_exit_2() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("s.json");
    assert_eq!(
        run(&s, &["dry-run", "--seconds", "x"]).status.code(),
        Some(2)
    );
    assert_eq!(run(&s, &["record", "--os", "linux"]).status.code(), Some(2));
}

#[test]
fn existing_output_needs_force() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("s.json");
    let f = dir.path().join("a.mp4");
    std::fs::write(&f, "x").expect("write");
    let fs = f.to_str().expect("utf8");
    for cmd in ["dry-run", "record"] {
        let o = run(&s, &[cmd, "--output", fs]);
        assert_eq!(o.status.code(), Some(2), "{cmd}: {}", err(&o));
        assert!(err(&o).contains("ya existe; usa --force"), "{}", err(&o));
        assert!(out(&o).is_empty());
    }
    assert_eq!(std::fs::read_to_string(&f).expect("read"), "x");
    let o = run(&s, &["dry-run", "--os", "linux", "--output", fs, "--force"]);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
}

#[test]
fn ignored_platform_flags_warn() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("s.json");
    let o = run(
        &s,
        &[
            "dry-run",
            "--os",
            "windows",
            "--output",
            "o.mp4",
            "--display",
            ":1",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(err(&o).contains("Aviso: --display solo se usa en Linux; se ignora en Windows.\n"));
    let o = run(
        &s,
        &[
            "dry-run",
            "--os",
            "linux",
            "--output",
            "o.mp4",
            "--mic-device",
            "M",
        ],
    );
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(err(&o).contains("Aviso: --mic-device solo se usa en Windows; se ignora en Linux.\n"));
    let o = run(&s, &["dry-run", "--os", "linux", "--output", "o.mp4"]);
    assert!(!err(&o).contains("solo se usa"));
}

#[test]
fn path_with_spaces_stays_one_argument() {
    let dir = tempfile::tempdir().expect("tmp");
    let s = dir.path().join("s.json");
    let o = run(
        &s,
        &["dry-run", "--os", "linux", "--output", "/tmp/a b/c d.mp4"],
    );
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(out(&o).trim_end().ends_with(" \"/tmp/a b/c d.mp4\""));
}

#[cfg(unix)]
mod fake_ffmpeg {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Stdio;

    fn record_with_fake(script: &str) -> (Output, usize) {
        let dir = tempfile::tempdir().expect("tmp");
        let bin = dir.path().join("bin");
        std::fs::create_dir(&bin).expect("bin");
        let ff = bin.join("ffmpeg");
        std::fs::write(&ff, script).expect("script");
        std::fs::set_permissions(&ff, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        let path = format!(
            "{}:{}",
            bin.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let o = Command::new(env!("CARGO_BIN_EXE_ceibo"))
            .env("CEIBO_SETTINGS_PATH", dir.path().join("s.json"))
            .env("CEIBO_TEST_OS", "linux")
            .env("PATH", path)
            .stdin(Stdio::null())
            .args(["record", "--seconds", "1", "--output"])
            .arg(dir.path().join("out").join("a.mp4"))
            .output()
            .expect("run ceibo");
        // Latidos que el ffmpeg falso escribe mientras sigue vivo (ver `eof_on_stdin_does_not_stop_early`).
        let ticks = std::fs::read_to_string(ff.with_extension("ticks"))
            .map(|t| t.lines().count())
            .unwrap_or(0);
        (o, ticks)
    }

    #[test]
    fn failing_ffmpeg_exits_1_without_saved_message() {
        let (o, _) = record_with_fake("#!/bin/sh\nexit 1\n");
        assert_eq!(o.status.code(), Some(1), "{}", err(&o));
        assert!(!out(&o).contains("Grabación guardada"));
        assert!(err(&o).contains("ffmpeg terminó con error"));
    }

    #[test]
    fn eof_on_stdin_does_not_stop_early() {
        // El ffmpeg falso late cada décima de segundo hasta que le llega `q` por stdin
        // (`exec 3<&0`: un proceso en segundo plano de `sh` pierde su stdin).
        // Con stdin cerrado y `--seconds 1`, si la grabación se cortara al instante habría ~0 latidos.
        let script = "#!/bin/sh\nLOG=\"$0.ticks\"\nSTOP=\"$0.stop\"\nexec 3<&0\n( read l <&3; : > \"$STOP\" ) &\nwhile [ ! -e \"$STOP\" ]; do echo t >> \"$LOG\"; sleep 0.1; done\nexit 0\n";
        let (o, ticks) = record_with_fake(script);
        assert_eq!(o.status.code(), Some(0), "{}", err(&o));
        assert!(out(&o).contains("Grabación guardada"));
        assert!(ticks >= 5, "el ffmpeg falso solo vivió {ticks} latidos");
    }
}
