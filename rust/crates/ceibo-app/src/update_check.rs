//! Versiones nuevas: busca al abrir la app y una vez al día, guarda lo que encontró para el menú y
//! Ajustes, y avisa una sola vez por versión. La lógica (comparar, consultar el release) está en
//! `ceibo_core::update`. Todavía no instala nada: «Actualizar a X» abre la página de descarga.

use crate::{notify, tray, AppState};
use ceibo_core::settings::Settings;
use ceibo_core::update::{available_update, current_version, Release};
use std::time::Duration;
use tauri::{AppHandle, Manager};

const FIRST_CHECK_DELAY: Duration = Duration::from_secs(10);
const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// Versión nueva ya conocida, si la hay.
pub fn known(app: &AppHandle) -> Option<Release> {
    app.state::<AppState>()
        .update
        .lock()
        .ok()
        .and_then(|g| g.clone())
}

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

/// Desde «Actualizar a X» en el menú: abre la página de descarga.
pub fn open_download(app: &AppHandle) {
    if let Some(r) = known(app) {
        open_url(app, &r.url);
    }
}

/// Al abrir la app y una vez al día.
pub fn spawn(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CHECK_DELAY);
        loop {
            refresh(&app);
            std::thread::sleep(CHECK_EVERY);
        }
    });
}

fn refresh(app: &AppHandle) {
    let found = available_update(current_version());
    if let Ok(mut slot) = app.state::<AppState>().update.lock() {
        *slot = found.clone();
    }
    tray::refresh_idle_menu(app);
    let Some(r) = found else {
        return;
    };
    let path = app.state::<AppState>().settings_path.clone();
    if Settings::load(&path).notified_version == r.version {
        return;
    }
    notify::info(
        app,
        "Ceibo Cap",
        &format!(
            "Hay una versión nueva: {} (instalada: {}). Usa «Actualizar a {}» en el menú.",
            r.version,
            current_version(),
            r.version
        ),
    );
    // Se relee antes de guardar: no pisa lo que cambió Ajustes mientras se consultaba.
    let mut latest = Settings::load(&path);
    latest.notified_version = r.version;
    if let Err(e) = latest.save(&path) {
        eprintln!("ceibo: no se pudo guardar el aviso de versión: {e}");
    }
}
