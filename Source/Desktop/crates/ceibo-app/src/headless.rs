//! Ejecución de los subcomandos sin ventana (`record`, `settings`, `update --json`,
//! `windows --json`, `requirements --json`).
//! Los formatos de stdout los interpreta la extensión de GNOME (`Extensions/GNOME/lib.js`).

use crate::command::{Command, RecordOpts};
use crate::{process_wait, setting_keys};
use ceibo_core::paths::{effective_save_dir, recording_file_name, Timestamp};
use ceibo_core::process;
use ceibo_core::record::{build_record_plan, RecordError, RecordRequest, Target, TargetOs};
use ceibo_core::settings::{resolve_settings_path, Settings};
use ceibo_core::windows;
use ceibo_core::windows::Rect;
use std::path::PathBuf;

pub const EXIT_RUNTIME: u8 = 1;
pub const EXIT_INVALID: u8 = 2;

/// Errores de entrada (código 2) o de ejecución (código 1).
pub enum Failure {
    Invalid(String),
    Runtime(String),
}

impl Failure {
    pub fn exit_code(&self) -> u8 {
        match self {
            Failure::Invalid(_) => EXIT_INVALID,
            Failure::Runtime(_) => EXIT_RUNTIME,
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Failure::Invalid(m) | Failure::Runtime(m) => m,
        }
    }
}

fn settings_path() -> Result<PathBuf, Failure> {
    resolve_settings_path()
        .ok_or_else(|| Failure::Runtime("No se encontró la carpeta de configuración.".into()))
}

fn host_os() -> Result<TargetOs, Failure> {
    // Gancho de pruebas: permite ejercitar `record` en otros sistemas Unix con un ffmpeg falso.
    // Solo existe en compilaciones de depuración: el binario de release no lo contiene.
    #[cfg(debug_assertions)]
    if std::env::var("CEIBO_TEST_OS").as_deref() == Ok("linux") {
        return Ok(TargetOs::Linux);
    }
    if cfg!(target_os = "linux") {
        Ok(TargetOs::Linux)
    } else if cfg!(target_os = "windows") {
        Ok(TargetOs::Windows)
    } else {
        Err(Failure::Runtime(
            "`record` solo está disponible en Linux y Windows: en macOS usa la bandeja.".into(),
        ))
    }
}

/// El área de la app `name` a partir de las ventanas que hay ahora (una sola fuente del
/// rectángulo para la bandeja y para la extensión de GNOME).
fn resolve_app_area(name: &str) -> Result<Rect, Failure> {
    // Primero se lista: en Windows el listado mide también el escritorio virtual.
    let groups = windows::list_grouped();
    let screen = windows::screen_area().ok_or_else(|| {
        Failure::Runtime(
            "No se pudo leer el tamaño de la pantalla (en Linux, ¿falta xwininfo?).".into(),
        )
    })?;
    windows::app_area(&groups, name, screen).ok_or_else(|| {
        Failure::Runtime(format!(
            "«{name}» no tiene ventanas visibles dentro de la pantalla."
        ))
    })
}

fn record(opts: &RecordOpts) -> Result<(), Failure> {
    if let Some(out) = opts.output.as_ref().filter(|o| o.exists()) {
        return Err(Failure::Invalid(format!(
            "«{}» ya existe; no se sobrescribe.",
            out.display()
        )));
    }
    let wants_area = opts.app.is_some() || opts.app_area.is_some();
    let os = match host_os() {
        Err(_) if wants_area => {
            return Err(Failure::Invalid(
                RecordError::AppAreaUnsupported.to_string(),
            ))
        }
        other => other?,
    };
    // Wayland: sin el ajuste `experimental` se rechaza igual que siempre; con él se graba por el
    // portal (`wayland.rs`, no verificado en una sesión real).
    #[cfg(unix)]
    let mut wayland = false;
    if os == TargetOs::Linux {
        if let Some(reason) = windows::wayland_refusal_from_env() {
            #[cfg(unix)]
            {
                let experimental = resolve_settings_path()
                    .map(|p| Settings::load(&p).experimental)
                    .unwrap_or(false);
                if !experimental {
                    return Err(Failure::Runtime(reason.into()));
                }
                wayland = true;
            }
            // Sin Unix no hay captura de Wayland: el rechazo de siempre.
            #[cfg(not(unix))]
            return Err(Failure::Runtime(reason.into()));
        }
    }
    let settings = Settings::load(&settings_path()?);
    let output = match &opts.output {
        Some(out) => out.clone(),
        None => {
            // «Guardar en»: si la carpeta elegida no está disponible se graba igual en la por defecto.
            let save = effective_save_dir(&settings.save_dir);
            if let Some(notice) = &save.notice {
                eprintln!("Aviso: {notice}");
            }
            // El nombre usa la hora local (UTC si no se puede resolver la zona).
            save.dir.join(recording_file_name(Timestamp::now_local()))
        }
    };
    #[cfg(unix)]
    if wayland {
        return record_wayland(opts, settings, output);
    }
    let target = match (&opts.window, opts.app_area, &opts.app) {
        (Some(id), _, _) => Target::Window(id.clone()),
        (None, Some(area), _) => Target::AppArea(area),
        (None, None, Some(name)) => Target::AppArea(resolve_app_area(name)?),
        _ => Target::Screen,
    };
    let mut req = RecordRequest::new(target, settings, output.clone());
    // Windows pide el nombre del micrófono (dshow): `CEIBO_MIC_DEVICE` manda; sin ella, el primero
    // que liste ffmpeg. La app de bandeja hace lo mismo.
    if os == TargetOs::Windows && req.settings.mic {
        let env = std::env::var("CEIBO_MIC_DEVICE").ok();
        let choice = ceibo_core::dshow::choose_mic(env.as_deref(), ceibo_core::dshow::list_output);
        req.mic_device = choice.device;
        if let Some(warning) = choice.warning {
            req.settings.mic = false;
            eprintln!("Aviso: {warning}");
        }
    }
    // Windows Graphics Capture (experimental): sin el ajuste no hace nada y se usa gdigrab.
    let mut window_video = None;
    if os == TargetOs::Windows {
        let (capture, note) = ceibo_core::wgc_logic::start_window_video(
            req.settings.experimental,
            &req.target,
            req.settings.fps,
        );
        if let Some(note) = note {
            eprintln!("ceibo: {note}");
        }
        if let Some(c) = capture {
            c.apply(&mut req);
            window_video = Some(c);
        }
    }
    // Audio por app (experimental, Linux X11): con el flag apagado no hace nada y sin flujo de
    // la app se graba el monitor de siempre; nunca hace fallar la grabación. Se suelta al final.
    let mut _app_audio = None;
    if os == TargetOs::Linux {
        let (audio, line) = ceibo_core::app_audio::setup(
            req.settings.experimental,
            req.settings.system_audio,
            &req.target,
            opts.app.as_deref(),
            &ceibo_core::app_audio::Tools::system(),
            ceibo_core::requirements::is_installed,
            windows::list_windows,
        );
        if let Some(line) = line {
            eprintln!("{line}");
        }
        if let Some(a) = &audio {
            req.system_audio_input = Some(a.input());
        }
        _app_audio = audio;
    }
    let plan = build_record_plan(&req, os).map_err(|e| Failure::Invalid(e.to_string()))?;
    for w in &plan.warnings {
        eprintln!("Aviso: {w}");
    }
    if let Some(dir) = output.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| Failure::Runtime(format!("No se pudo crear la carpeta: {e}")))?;
    }
    println!("Archivo: {}", output.display());
    let mut child = process::spawn_ffmpeg(&plan.args, false).map_err(|e| {
        Failure::Runtime(format!("No se pudo iniciar ffmpeg (¿está instalado?): {e}"))
    })?;
    println!("Grabando… presiona Enter para detener.");
    let waited = process_wait::wait_for_stop(&mut child, opts.seconds);
    let result = match waited.and_then(|()| process::stop_gracefully(&mut child)) {
        Ok(true) => {
            println!("Grabación guardada: {}", output.display());
            Ok(())
        }
        Ok(false) => Err(Failure::Runtime(
            "ffmpeg terminó con error; el archivo puede faltar o estar incompleto.".into(),
        )),
        Err(e) => Err(Failure::Runtime(format!("Error al detener ffmpeg: {e}"))),
    };
    drop(window_video);
    result
}

/// `record` en Wayland por el portal ScreenCast + PipeWire: el selector del sistema elige qué
/// grabar (la primera vez; después el `restore_token` guardado).
#[cfg(unix)]
fn record_wayland(opts: &RecordOpts, settings: Settings, output: PathBuf) -> Result<(), Failure> {
    use crate::wayland::{self, Timeouts};
    if opts.window.is_some() || opts.app.is_some() || opts.app_area.is_some() {
        return Err(Failure::Invalid(
            "En Wayland el selector del sistema elige qué grabar: no se admiten --window, --app ni --app-area."
                .into(),
        ));
    }
    // Registro de diagnóstico (se trunca en cada arranque): ninguna función de esta ruta se puede
    // probar en una máquina real desde aquí, así que todo fallo dice dónde mirar.
    let spath = settings_path()?;
    let log = wayland::PipeLog::open(&wayland::log_path(&spath));
    let rt = |e: wayland::WaylandError| {
        if e == wayland::WaylandError::Cancelled {
            return Failure::Runtime(e.to_string());
        }
        log.note(&format!("error: {e}"));
        Failure::Runtime(format!("{e} Registro: {}", log.path().display()))
    };
    wayland::preflight().map_err(rt)?;
    let bus = wayland::connect().map_err(rt)?;
    let (capture, held) = wayland::begin(bus, &spath, Timeouts::default()).map_err(rt)?;
    let mut req = RecordRequest::new(Target::Screen, settings, output.clone());
    wayland::apply_capture(&mut req, &capture).map_err(rt)?;
    let plan =
        build_record_plan(&req, TargetOs::Linux).map_err(|e| Failure::Invalid(e.to_string()))?;
    if let Some(dir) = output.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| Failure::Runtime(format!("No se pudo crear la carpeta: {e}")))?;
    }
    println!("Archivo: {}", output.display());
    let fps = req.settings.fps;
    let (mut child, mut hold) =
        wayland::launch(capture, held, fps, &plan.args, true, &log).map_err(rt)?;
    println!("Grabando… presiona Enter para detener.");
    let waited = process_wait::wait_for_stop(&mut child, opts.seconds);
    // En todos los caminos: GStreamer primero (ffmpeg ve el fin de la entrada), ffmpeg con gracia y
    // recogido, y la sesión del portal cerrada; el primer error se informa después.
    let stopped = wayland::finish_recording(waited, &mut hold.gst, &mut child);
    let gst_failure = hold.gst_failure();
    // Los lectores de stderr ya llegaron al fin de la salida: las colas están completas.
    log.settle(std::time::Duration::from_secs(2));
    drop(hold); // cierra la sesión del portal
    let failed = |what: &str| Failure::Runtime(log.long_message(what));
    match (gst_failure, stopped) {
        (Some(what), _) => Err(failed(&what)),
        (None, Ok(true)) => {
            println!("Grabación guardada: {}", output.display());
            Ok(())
        }
        (None, Ok(false)) => Err(failed(
            "ffmpeg terminó con error; el archivo puede faltar o estar incompleto.",
        )),
        (None, Err(e)) => Err(failed(&format!("Error al detener ffmpeg: {e}"))),
    }
}

fn set_setting(key: &str, value: &str) -> Result<(), Failure> {
    let path = settings_path()?;
    let mut settings = Settings::load(&path);
    setting_keys::apply_setting(&mut settings, key, value).map_err(Failure::Invalid)?;
    settings
        .save(&path)
        .map_err(|e| Failure::Runtime(format!("No se pudieron guardar los ajustes: {e}")))?;
    println!("Ajuste guardado: {key} = {value}");
    Ok(())
}

/// `{"current","latest","available","url"}`; si no se pudo consultar (sin `curl`, 403/429, sin red) `latest` y `url` son null.
fn update_json() -> String {
    let current = ceibo_core::update::current_version();
    let latest = ceibo_core::update::fetch_latest();
    let newer = latest
        .as_ref()
        .filter(|r| ceibo_core::update::is_newer(current, &r.version));
    serde_json::json!({
        "current": current,
        "latest": newer.map(|r| r.version.clone()),
        "available": newer.is_some(),
        "url": newer.map(|r| r.url.clone()),
    })
    .to_string()
}

pub fn run(cmd: &Command) -> Result<(), Failure> {
    match cmd {
        Command::Record(o) => record(o)?,
        Command::ShowSettings => {
            let json = serde_json::to_string_pretty(&Settings::load(&settings_path()?))
                .map_err(|e| Failure::Runtime(e.to_string()))?;
            println!("{json}");
        }
        Command::SetSetting { key, value } => set_setting(key, value)?,
        Command::UpdateJson => println!("{}", update_json()),
        Command::WindowsJson => print!("{}", windows::grouped_json(&windows::list_grouped())),
        Command::RequirementsJson => {
            let experimental = settings_path()
                .map(|p| Settings::load(&p).experimental)
                .unwrap_or(false);
            let missing = ceibo_core::requirements::current_with(experimental);
            print!("{}", ceibo_core::requirements::missing_json(&missing));
        }
    }
    Ok(())
}
