mod cli;
mod process;

use ceibo_core::paths::{recording_file_name, recordings_dir, Timestamp};
use ceibo_core::record::{build_ffmpeg_args, RecordRequest, Target, TargetOs};
use ceibo_core::settings::{default_settings_path, Settings};
use cli::{Command, RecordOpts};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const EXIT_RUNTIME: u8 = 1;
const EXIT_INVALID: u8 = 2;

fn settings_path() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("CEIBO_SETTINGS_PATH") {
        return Ok(PathBuf::from(p));
    }
    default_settings_path().ok_or_else(|| "No se encontró la carpeta de configuración.".to_string())
}

fn host_os() -> Result<TargetOs, String> {
    if cfg!(target_os = "linux") {
        Ok(TargetOs::Linux)
    } else if cfg!(target_os = "windows") {
        Ok(TargetOs::Windows)
    } else {
        Err("Este sistema no está soportado: en macOS usa la app de barra de menú.".into())
    }
}

/// El nombre usa la hora UTC (sin dependencias de zona horaria).
fn default_output() -> PathBuf {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    recordings_dir().join(recording_file_name(Timestamp::from_unix_utc(secs)))
}

struct Plan {
    args: Vec<String>,
    output: PathBuf,
}

/// Errores de entrada (código 2) o de ejecución (código 1).
enum Failure {
    Invalid(String),
    Runtime(String),
}

fn plan(opts: &RecordOpts) -> Result<Plan, Failure> {
    let os = match opts.os {
        Some(os) => os,
        None => host_os().map_err(Failure::Runtime)?,
    };
    let path = settings_path().map_err(Failure::Runtime)?;
    let settings = Settings::load(&path);
    let output = opts.output.clone().unwrap_or_else(default_output);
    let target = opts.window.clone().map_or(Target::Screen, Target::Window);
    let mut req = RecordRequest::new(target, settings, output.clone());
    req.display = opts.display.clone();
    req.mic_device = opts.mic_device.clone();
    let args = build_ffmpeg_args(&req, os).map_err(|e| Failure::Invalid(e.to_string()))?;
    Ok(Plan { args, output })
}

fn quote(arg: &str) -> String {
    if arg.is_empty() || arg.contains(|c: char| c.is_whitespace() || "\"'$\\".contains(c)) {
        format!("\"{}\"", arg.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        arg.to_string()
    }
}

fn dry_run(opts: &RecordOpts) -> Result<(), Failure> {
    let p = plan(opts)?;
    let line: Vec<String> = p.args.iter().map(|a| quote(a)).collect();
    println!("ffmpeg {}", line.join(" "));
    Ok(())
}

fn record(opts: &RecordOpts) -> Result<(), Failure> {
    let p = plan(opts)?;
    if let Some(dir) = p.output.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| Failure::Runtime(format!("No se pudo crear la carpeta: {e}")))?;
    }
    println!("Archivo: {}", p.output.display());
    let mut child = process::spawn_ffmpeg(&p.args, opts.verbose).map_err(|e| {
        Failure::Runtime(format!("No se pudo iniciar ffmpeg (¿está instalado?): {e}"))
    })?;
    println!("Grabando… presiona Enter para detener.");
    let waited = process::wait_for_stop(&mut child, opts.seconds);
    let stopped = waited.and_then(|()| process::stop_gracefully(&mut child));
    match stopped {
        Ok(true) => {
            println!("Grabación guardada: {}", p.output.display());
            Ok(())
        }
        Ok(false) => Err(Failure::Runtime(
            "ffmpeg no terminó bien; el archivo puede estar incompleto.".into(),
        )),
        Err(e) => Err(Failure::Runtime(format!("Error al detener ffmpeg: {e}"))),
    }
}

fn set_setting(key: &str, value: &str) -> Result<(), Failure> {
    let path = settings_path().map_err(Failure::Runtime)?;
    let mut settings = Settings::load(&path);
    cli::apply_setting(&mut settings, key, value).map_err(Failure::Invalid)?;
    settings
        .save(&path)
        .map_err(|e| Failure::Runtime(format!("No se pudieron guardar los ajustes: {e}")))?;
    println!("Ajuste guardado: {key} = {value}");
    Ok(())
}

fn run(args: &[String]) -> Result<(), Failure> {
    match cli::parse(args).map_err(Failure::Invalid)? {
        Command::Help => print!("{}", cli::HELP),
        Command::Version => println!("ceibo {}", env!("CARGO_PKG_VERSION")),
        Command::ShowSettings => {
            let path = settings_path().map_err(Failure::Runtime)?;
            let json = serde_json::to_string_pretty(&Settings::load(&path))
                .map_err(|e| Failure::Runtime(e.to_string()))?;
            println!("{json}");
        }
        Command::SetSetting { key, value } => set_setting(&key, &value)?,
        Command::DryRun(o) => dry_run(&o)?,
        Command::Record(o) => record(&o)?,
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Invalid(m)) => {
            eprintln!("Error: {m}");
            ExitCode::from(EXIT_INVALID)
        }
        Err(Failure::Runtime(m)) => {
            eprintln!("Error: {m}");
            ExitCode::from(EXIT_RUNTIME)
        }
    }
}
