//! Grabación: arranca y detiene ffmpeg, cronómetro, avisos y cambio de menú.
//! Toca procesos y ventanas reales, por eso se verifica solo en máquinas reales.

use crate::format::format_size;
use crate::menu_model::tooltip;
use crate::monitor::AlertState;
use crate::{notify, tray, AppState};
use ceibo_core::paths::{recording_file_name, recordings_dir, Timestamp};
use ceibo_core::process;
use ceibo_core::record::{build_record_plan, RecordRequest, Target, TargetOs};
use ceibo_core::settings::Settings;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const CHECK_EVERY: Duration = Duration::from_secs(30);

pub struct Active {
    child: Child,
    output: PathBuf,
    started: Instant,
    alerts: AlertState,
    last_check: Instant,
}

fn host_os() -> Option<TargetOs> {
    if cfg!(target_os = "linux") {
        Some(TargetOs::Linux)
    } else if cfg!(target_os = "windows") {
        Some(TargetOs::Windows)
    } else {
        None
    }
}

/// `screen` o el id/título de una ventana (lo último elegido en el menú).
pub fn target_from_last(last: &str) -> Target {
    if last == "screen" {
        Target::Screen
    } else {
        Target::Window(last.to_string())
    }
}

pub fn is_recording(app: &AppHandle) -> bool {
    app.state::<AppState>()
        .recorder
        .lock()
        .map(|r| r.is_some())
        .unwrap_or(false)
}

/// Alterna: detiene si graba; si no, graba lo último elegido.
pub fn toggle(app: &AppHandle) {
    if is_recording(app) {
        stop_async(app);
    } else {
        let last = Settings::load(&app.state::<AppState>().settings_path).last_target;
        start(app, target_from_last(&last));
    }
}

pub fn start(app: &AppHandle, target: Target) {
    let state = app.state::<AppState>();
    let Ok(mut guard) = state.recorder.lock() else {
        return;
    };
    if guard.is_some() {
        return;
    }
    let mut settings = Settings::load(&state.settings_path);
    let last = match &target {
        Target::Screen => "screen".to_string(),
        Target::Window(id) => id.clone(),
    };
    if settings.last_target != last {
        settings.last_target = last;
        if let Err(e) = settings.save(&state.settings_path) {
            eprintln!("ceibo: no se pudo guardar el último destino: {e}");
        }
    }
    let Some(os) = host_os() else {
        notify::error(
            app,
            "Este sistema no está soportado: usa la app de barra de menú de macOS.",
        );
        return;
    };
    let output = recordings_dir().join(recording_file_name(Timestamp::now_local()));
    let mut req = RecordRequest::new(target, settings.clone(), output.clone());
    if let Ok(d) = std::env::var("DISPLAY") {
        req.display = d;
    }
    req.mic_device = std::env::var("CEIBO_MIC_DEVICE")
        .ok()
        .filter(|d| !d.is_empty());
    let plan = match build_record_plan(&req, os) {
        Ok(p) => p,
        Err(e) => {
            notify::error(
                app,
                &format!(
                    "{e} Define la variable CEIBO_MIC_DEVICE o desactiva el micrófono en Ajustes."
                ),
            );
            return;
        }
    };
    for w in &plan.warnings {
        notify::info(app, "Ceibo", &w.to_string());
    }
    if let Some(dir) = output.parent() {
        if let Err(e) = std::fs::create_dir_all(dir) {
            notify::error(
                app,
                &format!("No se pudo crear la carpeta de grabaciones: {e}"),
            );
            return;
        }
    }
    match process::spawn_ffmpeg(&plan.args, false) {
        Ok(child) => {
            *guard = Some(Active {
                child,
                output,
                started: Instant::now(),
                alerts: AlertState::default(),
                last_check: Instant::now(),
            });
            drop(guard);
            tray::show_recording(app, 0);
            if settings.notify_start {
                notify::info(app, "Grabando", "Grabación iniciada.");
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => notify::error(
            app,
            "No se encontró ffmpeg. Instálalo (Linux: sudo apt install ffmpeg; Windows: winget install ffmpeg) y vuelve a intentar.",
        ),
        Err(e) => notify::error(app, &format!("No se pudo iniciar ffmpeg: {e}")),
    }
}

/// Detiene en otro hilo (esperar a ffmpeg puede tardar hasta 10 s).
pub fn stop_async(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || stop_blocking(&app));
}

/// Detiene ffmpeg con gracia, vuelve al menú en reposo y avisa «guardada».
pub fn stop_blocking(app: &AppHandle) {
    let state = app.state::<AppState>();
    let taken = state.recorder.lock().ok().and_then(|mut g| g.take());
    let Some(mut active) = taken else {
        return;
    };
    tray::show_idle(app);
    let clean = process::stop_gracefully(&mut active.child).unwrap_or(false);
    let size = std::fs::metadata(&active.output)
        .map(|m| m.len())
        .unwrap_or(0);
    let settings = Settings::load(&state.settings_path);
    if clean && settings.notify_saved {
        let name = file_name(&active.output);
        notify::info(
            app,
            "Grabación guardada",
            &format!("{name} · {}", format_size(size)),
        );
    } else if !clean {
        notify::error(
            app,
            "ffmpeg no terminó bien; el archivo puede estar incompleto.",
        );
    }
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Una vez por segundo: cronómetro, y cada 30 s los avisos de disco y tamaño.
pub fn tick(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut ended = false;
    let mut elapsed = None;
    let mut alerts = Vec::new();
    if let Ok(mut guard) = state.recorder.lock() {
        if let Some(a) = guard.as_mut() {
            if matches!(a.child.try_wait(), Ok(Some(_))) {
                ended = true;
            }
            elapsed = Some(a.started.elapsed().as_secs());
            if a.last_check.elapsed() >= CHECK_EVERY {
                a.last_check = Instant::now();
                let settings = Settings::load(&state.settings_path);
                let free = a.output.parent().and_then(|d| fs4::available_space(d).ok());
                let size = std::fs::metadata(&a.output).map(|m| m.len()).unwrap_or(0);
                alerts = a.alerts.check(&settings, free, size);
            }
        }
    }
    if let Some(secs) = elapsed {
        tray::update_timer(app, secs, &tooltip(Some(secs)));
    }
    for alert in alerts {
        let (t, b) = alert.title_and_body();
        notify::info(app, &t, &b);
    }
    if ended {
        stop_async(app);
    }
}

/// Salir: si graba, detiene y guarda primero.
pub fn quit(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        stop_blocking(&app);
        app.exit(0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn last_target_maps_to_screen_or_window() {
        assert_eq!(target_from_last("screen"), Target::Screen);
        assert_eq!(
            target_from_last("0x1a00003"),
            Target::Window("0x1a00003".into())
        );
    }
}
