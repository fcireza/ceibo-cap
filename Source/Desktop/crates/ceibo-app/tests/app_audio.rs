//! Audio por app en Linux X11 (experimental, `ceibo_core::app_audio`) visto desde `ceibo-app
//! record` y `requirements --json`, con `ffmpeg`, `xprop`, `xwininfo`, `pactl` y `parec` falsos.
//! Las salidas de `pactl` están escritas a partir de la documentación, no capturadas.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output, Stdio};

fn err(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// Sin ETXTBSY: el cuerpo va a un archivo auxiliar y `cp` (otro proceso) crea el ejecutable.
fn write_exe(dir: &Path, name: &str, body: &str) {
    let src = dir.join(format!(".{name}.src"));
    {
        let mut w = std::fs::File::create(&src).expect("script");
        std::io::Write::write_all(&mut w, body.as_bytes()).expect("script");
        w.sync_all().expect("sync");
    }
    let f = dir.join(name);
    let st = Command::new("/bin/cp")
        .arg(&src)
        .arg(&f)
        .status()
        .expect("cp");
    assert!(st.success(), "cp {st}");
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).expect("chmod");
}

const FFMPEG: &str = "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$0.args\"\nSTOP=\"$0.stop\"\nexec 3<&0\n( read l <&3; : > \"$STOP\" ) &\nwhile [ ! -e \"$STOP\" ]; do sleep 0.1; done\nexit 0\n";
const XPROP: &str = r#"#!/bin/sh
if [ "$1" = "-root" ]; then
  echo '_NET_CLIENT_LIST(WINDOW): window id # 0x1a00003'
  exit 0
fi
printf '%s\n' 'WM_CLASS(STRING) = "mpv", "mpv"' '_NET_WM_NAME(UTF8_STRING) = "video.mkv - mpv"' '_NET_WM_PID(CARDINAL) = 999'
"#;
const XWININFO: &str = "#!/bin/sh\nprintf '%s\\n' '  Absolute upper-left X:  0' '  Absolute upper-left Y:  0' '  Width: 640' '  Height: 480' '  Map State: IsViewable'\n";
const PACTL: &str = "#!/bin/sh\n: > \"$0.called\"\nprintf 'Sink Input #51\\n\\tCorked: no\\n\\tProperties:\\n\\t\\tapplication.name = \"mpv\"\\n\\t\\tapplication.process.id = \"999\"\\n'\n";
const PAREC: &str = "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$0.args\"\nexec sleep 30\n";

/// `record --window 0x1a00003` con audio del sistema y el flag dado; `pactl` puede reemplazarse.
fn record(experimental: bool, pactl: &str) -> (Output, Vec<String>, tempfile::TempDir) {
    // Los fakes tienen que responder: plazo muy generoso para que la carga no lo venza.
    record_with_deadline(experimental, pactl, 30_000)
}

/// Como `record`, con el plazo de `pactl` (solo pruebas: `CEIBO_TEST_APP_AUDIO_PACTL_DEADLINE_MS`;
/// el del listado de ventanas sigue siendo generoso).
fn record_with_deadline(
    experimental: bool,
    pactl: &str,
    pactl_deadline_ms: u64,
) -> (Output, Vec<String>, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("tmp");
    let bin = dir.path().join("bin");
    std::fs::create_dir(&bin).expect("bin");
    for (n, b) in [
        ("ffmpeg", FFMPEG),
        ("xprop", XPROP),
        ("xwininfo", XWININFO),
        ("pactl", pactl),
        ("parec", PAREC),
    ] {
        write_exe(&bin, n, b);
    }
    let settings = dir.path().join("s.json");
    std::fs::write(
        &settings,
        format!("{{\"systemAudio\": true, \"mic\": false, \"experimental\": {experimental}}}"),
    )
    .expect("settings");
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let o = Command::new(env!("CARGO_BIN_EXE_ceibo-app"))
        .env("CEIBO_SETTINGS_PATH", &settings)
        .env("CEIBO_TEST_OS", "linux")
        .env("CEIBO_TEST_APP_AUDIO_DEADLINE_MS", "30000")
        .env(
            "CEIBO_TEST_APP_AUDIO_PACTL_DEADLINE_MS",
            pactl_deadline_ms.to_string(),
        )
        .env("DISPLAY", ":0")
        .env_remove("XDG_SESSION_TYPE")
        .env_remove("WAYLAND_DISPLAY")
        .env("PATH", path)
        .stdin(Stdio::null())
        .args(["record", "--seconds", "1", "--output"])
        .arg(dir.path().join("out").join("a.mp4"))
        .args(["--window", "0x1a00003"])
        .output()
        .expect("run ceibo-app");
    let args = std::fs::read_to_string(bin.join("ffmpeg.args"))
        .map(|t| t.lines().map(String::from).collect())
        .unwrap_or_default();
    (o, args, dir)
}

#[test]
fn with_the_flag_the_window_apps_stream_replaces_the_monitor() {
    let (o, args, dir) = record(true, PACTL);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(
        args.iter().any(|a| a.starts_with("unix://")
            && a.contains("/ceibo-audio-")
            && a.ends_with("/a.sock")),
        "{args:?}"
    );
    assert!(!args.iter().any(|a| a.starts_with("tcp://")), "{args:?}");
    assert!(!args.iter().any(|a| a == "@DEFAULT_MONITOR@"), "{args:?}");
    assert!(err(&o).contains("flujo 51"), "{}", err(&o));
    let parec = std::fs::read_to_string(dir.path().join("bin/parec.args")).expect("parec args");
    assert_eq!(parec.lines().next(), Some("--monitor-stream=51"));
}

#[test]
fn without_the_flag_it_is_the_whole_monitor_and_pactl_is_never_run() {
    let (o, args, dir) = record(false, PACTL);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    let at = args
        .iter()
        .position(|a| a == "@DEFAULT_MONITOR@")
        .expect("monitor");
    assert_eq!(
        args[at - 3..=at],
        ["-f", "pulse", "-i", "@DEFAULT_MONITOR@"]
    );
    assert!(!args.iter().any(|a| a.starts_with("tcp://")), "{args:?}");
    assert!(!err(&o).contains("Audio por app"), "{}", err(&o));
    assert!(!dir.path().join("bin/pactl.called").exists());
}

#[test]
fn a_failing_pactl_falls_back_to_the_monitor_with_a_log_line() {
    let (o, args, _dir) = record(true, "#!/bin/sh\nexit 1\n");
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(args.iter().any(|a| a == "@DEFAULT_MONITOR@"), "{args:?}");
    assert!(
        err(&o).contains("pactl falló") && err(&o).contains("se graba todo el audio del sistema"),
        "{}",
        err(&o)
    );
}

#[test]
fn no_matching_stream_falls_back_to_the_monitor() {
    let other = "#!/bin/sh\nprintf 'Sink Input #7\\n\\tCorked: no\\n\\tProperties:\\n\\t\\tapplication.process.id = \"4242\"\\n'\n";
    let (o, args, _dir) = record(true, other);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(args.iter().any(|a| a == "@DEFAULT_MONITOR@"), "{args:?}");
    assert!(err(&o).contains("no está reproduciendo"), "{}", err(&o));
}

#[test]
fn a_hung_pactl_never_prevents_recording() {
    let started = std::time::Instant::now();
    let (o, args, _dir) = record_with_deadline(true, "#!/bin/sh\nexec sleep 1000\n", 300);
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
    assert!(args.iter().any(|a| a == "@DEFAULT_MONITOR@"), "{args:?}");
    assert!(
        err(&o).contains(
            "Audio por app (experimental): pactl no respondió; se graba todo el audio del sistema."
        ),
        "{}",
        err(&o)
    );
}

fn requirements(experimental: bool) -> serde_json::Value {
    let dir = tempfile::tempdir().expect("tmp");
    let bin = dir.path().join("bin");
    std::fs::create_dir(&bin).expect("bin");
    for n in ["ffmpeg", "xprop", "xwininfo"] {
        write_exe(&bin, n, "#!/bin/sh\nexit 0\n");
    }
    let settings = dir.path().join("s.json");
    std::fs::write(&settings, format!("{{\"experimental\": {experimental}}}")).expect("s");
    let o = Command::new(env!("CARGO_BIN_EXE_ceibo-app"))
        .env("CEIBO_SETTINGS_PATH", &settings)
        .env("CEIBO_TEST_OS", "linux")
        .env_remove("XDG_SESSION_TYPE")
        .env_remove("WAYLAND_DISPLAY")
        .env("PATH", &bin)
        .args(["requirements", "--json"])
        .output()
        .expect("run");
    assert_eq!(o.status.code(), Some(0), "{}", err(&o));
    serde_json::from_slice(&o.stdout).expect("json")
}

#[test]
fn requirements_list_pulseaudio_utils_as_optional_only_with_the_flag() {
    assert_eq!(requirements(false)["missing"], serde_json::json!([]));
    let v = requirements(true);
    assert_eq!(v["missing"][0]["id"], "pulseaudio-utils");
    assert_eq!(v["missing"][0]["title"], "pulseaudio-utils (opcional)");
}
