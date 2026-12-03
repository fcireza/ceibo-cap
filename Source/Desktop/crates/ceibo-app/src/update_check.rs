//! Versiones nuevas: busca al abrir la app y una vez al día, guarda lo que encontró para el menú y
//! Ajustes, y avisa una sola vez por versión. La lógica (comparar, consultar el release) está en
//! `ceibo_core::update`. «Actualizar a X» descarga y verifica el paquete (`ceibo_core::updater`) y lo
//! instala; con «Actualizaciones» activado lo deja listo para instalarlo al cerrar la app. Si falla,
//! abre la página de descarga.

use crate::{notify, tray, AppState};
use ceibo_core::settings::Settings;
use ceibo_core::update::{available_update, current_version, Release};
use ceibo_core::updater;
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

/// Desde «Actualizar a X» en el menú: descarga, verifica, instala y reinicia la app.
/// Si algo falla (sin `curl` ni PowerShell, sin conexión, suma que no coincide, carpeta sin permiso) avisa y abre la página de descarga.
pub fn install_now(app: &AppHandle) {
    let Some(release) = known(app) else {
        return;
    };
    if !crate::recorder::is_idle(app) {
        notify::info(
            app,
            "Ceibo Cap",
            "Terminá la grabación antes de actualizar.",
        );
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        notify::info(
            &app,
            "Ceibo Cap",
            &format!("Descargando la versión {}…", release.version),
        );
        let result = updater::download_and_verify(&release.version).and_then(|asset| {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            updater::spawn_apply(&asset, std::process::id(), Some(&exe))
        });
        match result {
            Ok(()) => {
                // Lo ya descargado para el cierre automático queda reemplazado por esta instalación.
                if let Ok(mut s) = app.state::<AppState>().staged.lock() {
                    *s = None;
                }
                notify::info(&app, "Ceibo Cap", "Instalando; la app se reinicia sola.");
                app.exit(0);
            }
            Err(e) => {
                notify::error(&app, &format!("No se pudo actualizar: {e}."));
                open_url(&app, &release.url);
            }
        }
    });
}

/// Al cerrar la app: si hay un paquete listo (actualización automática), se instala sin reabrirla.
pub fn apply_staged(app: &AppHandle) {
    let asset = app
        .state::<AppState>()
        .staged
        .lock()
        .ok()
        .and_then(|mut s| s.take());
    if let Some(asset) = asset {
        if let Err(e) = updater::spawn_apply(&asset, std::process::id(), None) {
            eprintln!("ceibo: no se pudo instalar la actualización: {e}");
        }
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
    stage_automatic(app, &r, &Settings::load(&path));
    // Se relee antes de guardar: no pisa lo que cambió Ajustes mientras se consultaba.
    let mut latest = Settings::load(&path);
    latest.notified_version = r.version;
    if let Err(e) = latest.save(&path) {
        eprintln!("ceibo: no se pudo guardar el aviso de versión: {e}");
    }
}

/// Con «Actualizaciones» activado: baja y verifica el paquete ya, y se instala al cerrar la app.
fn stage_automatic(app: &AppHandle, r: &Release, settings: &Settings) {
    if !settings.auto_update {
        return;
    }
    let already = app
        .state::<AppState>()
        .staged
        .lock()
        .map(|s| s.is_some())
        .unwrap_or(true);
    if already {
        return;
    }
    match updater::install_dir().and_then(|_| updater::download_and_verify(&r.version)) {
        Ok(asset) => {
            if let Ok(mut s) = app.state::<AppState>().staged.lock() {
                *s = Some(asset);
            }
            notify::info(
                app,
                "Ceibo Cap",
                &format!("La versión {} se instalará al cerrar la app.", r.version),
            );
        }
        Err(e) => eprintln!("ceibo: no se pudo preparar la actualización automática: {e}"),
    }
}
