//! Búsqueda de versiones nuevas: a mano desde el menú y una vez al día en segundo plano.
//! La lógica (comparar versiones, consultar el release) está en `ceibo_core::update`.

use crate::{notify, AppState};
use ceibo_core::settings::Settings;
use ceibo_core::update::{available_update, current_version, fetch_latest, Release};
use std::time::Duration;
use tauri::{AppHandle, Manager};

const FIRST_CHECK_DELAY: Duration = Duration::from_secs(45);
const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

fn open_url(app: &AppHandle, url: &str) {
    let opener = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(opener).arg(url).spawn() {
        notify::error(app, &format!("No se pudo abrir la descarga: {e}"));
    }
}

fn announce(app: &AppHandle, r: &Release) {
    notify::info(
        app,
        "Ceibo Cap",
        &format!(
            "Hay una versión nueva: {} (instalada: {}). Usa «Buscar actualizaciones…» en el menú para descargarla.",
            r.version,
            current_version()
        ),
    );
}

/// Desde el menú: siempre responde. Con una versión nueva abre la página de descarga.
pub fn check_now(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let current = current_version();
        match fetch_latest() {
            None => notify::info(
                &app,
                "Ceibo Cap",
                "No se pudo buscar actualizaciones (hace falta la CLI `gh` con sesión).",
            ),
            Some(r) if ceibo_core::update::is_newer(current, &r.version) => {
                announce(&app, &r);
                open_url(&app, &r.url);
            }
            Some(_) => notify::info(
                &app,
                "Ceibo Cap",
                &format!("Estás al día (versión {current})."),
            ),
        }
    });
}

/// En segundo plano: una vez al día, solo si el ajuste está activo, y avisa una sola vez por versión.
pub fn spawn_daily(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CHECK_DELAY);
        loop {
            check_in_background(&app);
            std::thread::sleep(CHECK_EVERY);
        }
    });
}

fn check_in_background(app: &AppHandle) {
    let path = app.state::<AppState>().settings_path.clone();
    let settings = Settings::load(&path);
    if !settings.check_updates {
        return;
    }
    let Some(r) = available_update(current_version()) else {
        return;
    };
    if settings.notified_version == r.version {
        return;
    }
    announce(app, &r);
    // Se relee antes de guardar: no pisa lo que cambió Ajustes mientras se consultaba.
    let mut latest = Settings::load(&path);
    latest.notified_version = r.version;
    if let Err(e) = latest.save(&path) {
        eprintln!("ceibo: no se pudo guardar el aviso de versión: {e}");
    }
}
