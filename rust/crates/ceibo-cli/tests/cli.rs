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
