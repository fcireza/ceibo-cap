mod cli;
mod process_wait;

use ceibo_core::loopback;
use ceibo_core::paths::{recording_file_name, recordings_dir, Timestamp};
use ceibo_core::process;
use ceibo_core::record::{build_record_plan, RecordRequest, Target, TargetOs};
use ceibo_core::settings::{resolve_settings_path, Settings};
use cli::{Command, RecordOpts};
use std::path::PathBuf;
use std::process::ExitCode;

const EXIT_RUNTIME: u8 = 1;
const EXIT_INVALID: u8 = 2;

fn settings_path() -> Result<PathBuf, String> {
    resolve_settings_path().ok_or_else(|| "No se encontró la carpeta de configuración.".to_string())
}

fn host_os() -> Result<TargetOs, String> {
    // Gancho de pruebas: permite ejercitar `record` en otros sistemas Unix con un ffmpeg falso.
    // Solo existe en compilaciones de depuración: el binario de release no lo contiene.
    #[cfg(debug_assertions)]
    match std::env::var("CEIBO_TEST_OS").as_deref() {
        Ok("linux") => return Ok(TargetOs::Linux),
        Ok("windows") => return Ok(TargetOs::Windows),
        _ => {}
    }
    if cfg!(target_os = "linux") {
        Ok(TargetOs::Linux)
    } else if cfg!(target_os = "windows") {
        Ok(TargetOs::Windows)
    } else {
        Err("Este sistema no está soportado: en macOS usa la app de barra de menú.".into())
    }
}

/// El nombre usa la hora local (UTC si no se puede resolver la zona).
fn default_output() -> PathBuf {
    recordings_dir().join(recording_file_name(Timestamp::now_local()))
}

struct Plan {
    args: Vec<String>,
    output: PathBuf,
    /// Captura del audio del sistema (Windows); se mantiene viva mientras se graba.
    loopback: Option<loopback::Loopback>,
}

/// Errores de entrada (código 2) o de ejecución (código 1).
enum Failure {
    Invalid(String),
    Runtime(String),
}

fn plan(opts: &RecordOpts, live: bool) -> Result<Plan, Failure> {
    if let Some(out) = &opts.output {
        if out.exists() && !opts.force {
            return Err(Failure::Invalid(format!(
                "«{}» ya existe; usa --force para sobrescribirlo.",
                out.display()
            )));
        }
    }
    let os = match opts.os {
        Some(os) => os,
        None => host_os().map_err(Failure::Runtime)?,
    };
    if opts.display_given && os == TargetOs::Windows {
        eprintln!("Aviso: --display solo se usa en Linux; se ignora en Windows.");
    }
    if opts.mic_device.is_some() && os == TargetOs::Linux {
        eprintln!("Aviso: --mic-device solo se usa en Windows; se ignora en Linux.");
    }
    let path = settings_path().map_err(Failure::Runtime)?;
    let settings = Settings::load(&path);
    let output = opts.output.clone().unwrap_or_else(default_output);
    let target = opts.window.clone().map_or(Target::Screen, Target::Window);
    let mut req = RecordRequest::new(target, settings, output.clone());
    req.display = opts.display.clone();
    req.mic_device = opts.mic_device.clone();
    let mut loopback = None;
    if live && os == TargetOs::Windows && req.settings.system_audio {
        match loopback::Loopback::start() {
            Ok(l) => {
                req.system_audio_input = Some(l.input());
                loopback = Some(l);
            }
            Err(e) => eprintln!("Aviso: no se pudo capturar el audio del sistema: {e}"),
        }
    }
    let rp = build_record_plan(&req, os).map_err(|e| Failure::Invalid(e.to_string()))?;
    for w in &rp.warnings {
        eprintln!("Aviso: {w}");
    }
    Ok(Plan {
        args: rp.args,
        output,
        loopback,
    })
}

fn quote(arg: &str) -> String {
    if arg.is_empty() || arg.contains(|c: char| c.is_whitespace() || "\"'$\\".contains(c)) {
        format!("\"{}\"", arg.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        arg.to_string()
    }
}

fn dry_run(opts: &RecordOpts) -> Result<(), Failure> {
    let p = plan(opts, false)?;
    let line: Vec<String> = p.args.iter().map(|a| quote(a)).collect();
    println!("ffmpeg {}", line.join(" "));
    Ok(())
}

fn record(opts: &RecordOpts) -> Result<(), Failure> {
    let p = plan(opts, true)?;
    if let Some(dir) = p.output.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| Failure::Runtime(format!("No se pudo crear la carpeta: {e}")))?;
    }
    println!("Archivo: {}", p.output.display());
    let mut child = process::spawn_ffmpeg(&p.args, opts.verbose).map_err(|e| {
        Failure::Runtime(format!("No se pudo iniciar ffmpeg (¿está instalado?): {e}"))
    })?;
    println!("Grabando… presiona Enter para detener.");
    let waited = process_wait::wait_for_stop(&mut child, opts.seconds);
    let stopped = waited.and_then(|()| process::stop_gracefully(&mut child));
    drop(p.loopback);
    match stopped {
        Ok(true) => {
            println!("Grabación guardada: {}", p.output.display());
            Ok(())
        }
        Ok(false) => Err(Failure::Runtime(
            "ffmpeg terminó con error; el archivo puede faltar o estar incompleto. Probá de nuevo con --verbose para ver el motivo.".into(),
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

/// Imprime si hay una versión nueva. Sin `gh` con sesión no puede saberlo y lo dice.
/// Con `--json` imprime `{"current","latest","available","url"}` (lo usa la extensión de GNOME).
fn update(json: bool) {
    let current = ceibo_core::update::current_version();
    let latest = ceibo_core::update::fetch_latest();
    if json {
        let newer = latest
            .as_ref()
            .filter(|r| ceibo_core::update::is_newer(current, &r.version));
        let v = serde_json::json!({
            "current": current,
            "latest": newer.map(|r| r.version.clone()),
            "available": newer.is_some(),
            "url": newer.map(|r| r.url.clone()),
        });
        println!("{v}");
        return;
    }
    match latest {
        None => println!(
            "No se pudo consultar las versiones (hace falta la CLI `gh` con sesión). Instalada: {current}."
        ),
        Some(r) if ceibo_core::update::is_newer(current, &r.version) => {
            println!("Hay una versión nueva: {} (instalada: {current}).\n{}", r.version, r.url);
        }
        Some(_) => println!("Estás al día ({current})."),
    }
}

/// `ceibo update --install`: baja la versión nueva, verifica la suma y la instala cuando este comando termine.
fn install_update() -> Result<(), Failure> {
    let current = ceibo_core::update::current_version();
    let Some(r) = ceibo_core::update::available_update(current) else {
        println!("Estás al día ({current}), o no se pudo consultar (hace falta `gh` con sesión).");
        return Ok(());
    };
    println!("Descargando la versión {}…", r.version);
    let asset = ceibo_core::updater::download_and_verify(&r.version).map_err(Failure::Runtime)?;
    ceibo_core::updater::spawn_apply(&asset, std::process::id(), None).map_err(Failure::Runtime)?;
    println!(
        "Listo: la versión {} queda instalada en unos segundos.",
        r.version
    );
    Ok(())
}

fn run(args: &[String]) -> Result<(), Failure> {
    match cli::parse(args).map_err(Failure::Invalid)? {
        Command::Help => print!("{}", cli::HELP),
        Command::Version => println!("ceibo {}", ceibo_core::update::current_version()),
        Command::Update { json, install } => {
            if install {
                install_update()?;
            } else {
                update(json);
            }
        }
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
