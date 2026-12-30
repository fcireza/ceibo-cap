//! Versiones nuevas: busca al abrir la app y una vez al día, guarda lo que encontró para el menú y
//! Ajustes, y avisa una sola vez por versión. La lógica (comparar, consultar el release) está en
//! `ceibo_core::update`. «Actualizar a X» descarga y verifica el paquete (`ceibo_core::updater`) y lo
//! instala; con «Actualizaciones» activado lo deja listo para instalarlo al cerrar la app. Si falla,
//! abre la página de descarga.

use crate::{notify, tray, AppState};
use ceibo_core::settings::Settings;
use ceibo_core::update::{available_update, current_version, Release};
use ceibo_core::updater;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tauri::{AppHandle, Manager};

/// Una descarga a la vez: la automática y «Actualizar a X» usan la misma carpeta.
static DOWNLOADS: Mutex<()> = Mutex::new(());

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
        if let Err(e) = updater::install_dir() {
            notify::error(&app, &format!("No se pudo actualizar: {e}."));
            // Con Homebrew no se manda a la página: la copia se actualiza con `brew`.
            if !std::env::current_exe().is_ok_and(|p| updater::is_homebrew_copy(&p)) {
                open_url(&app, &release.url);
            }
            return;
        }
        notify::info(
            &app,
            "Ceibo Cap",
            &format!("Descargando la versión {}…", release.version),
        );
        let turn = take_turn(&DOWNLOADS);
        let state = app.state::<AppState>();
        let result = package_to_install(&state.staged, &release.version, || {
            updater::download_and_verify(&release.version)
        })
        .and_then(|asset| {
            // Mientras descargaba se pudo empezar a grabar: salir ahora cortaría la grabación.
            let Some(asset) =
                install_unless_recording(&state.staged, asset, || !crate::recorder::is_idle(&app))
            else {
                return Ok(false);
            };
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            updater::spawn_apply(&asset, std::process::id(), Some(&exe)).map(|()| true)
        });
        match result {
            Ok(false) => notify::info(
                &app,
                "Ceibo Cap",
                &format!(
                    "Estás grabando: la versión {} se instalará al cerrar la app.",
                    release.version
                ),
            ),
            Ok(true) => {
                // Lo ya descargado para el cierre automático queda reemplazado por esta instalación.
                if let Ok(mut s) = app.state::<AppState>().staged.lock() {
                    *s = None;
                }
                notify::info(&app, "Ceibo Cap", "Instalando; la app se reinicia sola.");
                // `exit` solo pide salir y vuelve. El turno no se devuelve nunca: otra descarga vaciaría
                // la carpeta antes de que se instale el paquete.
                std::mem::forget(turn);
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
        if updater::take_failed_update() {
            notify::error(
                &app,
                "No se pudo instalar la actualización: seguís usando la versión actual.",
            );
        }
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
    let settings = Settings::load(&path);
    let notified = announce_and_stage(
        &settings.notified_version,
        &r.version,
        || {
            notify::info(
                app,
                "Ceibo Cap",
                &format!(
                    "Hay una versión nueva: {} (instalada: {}). Usa «Actualizar a {}» en el menú.",
                    r.version,
                    current_version(),
                    r.version
                ),
            )
        },
        || stage_automatic(app, &r, &settings),
    );
    if !notified {
        return;
    }
    // Se relee antes de guardar: no pisa lo que cambió Ajustes mientras se consultaba.
    let mut latest = Settings::load(&path);
    latest.notified_version = r.version;
    if let Err(e) = latest.save(&path) {
        eprintln!("ceibo: no se pudo guardar el aviso de versión: {e}");
    }
}

/// El aviso sale una vez por versión; la descarga automática se intenta en cada chequeo.
/// Devuelve si se mostró el aviso.
fn announce_and_stage(
    notified: &str,
    version: &str,
    notice: impl FnOnce(),
    stage: impl FnOnce(),
) -> bool {
    let new = notified != version;
    if new {
        notice();
    }
    stage();
    new
}

/// Con «Actualizaciones» activado: baja y verifica el paquete ya, y se instala al cerrar la app.
fn stage_automatic(app: &AppHandle, r: &Release, settings: &Settings) {
    if !settings.auto_update {
        return;
    }
    let staged = stage_once(&DOWNLOADS, &app.state::<AppState>().staged, || {
        updater::install_dir().and_then(|_| updater::download_and_verify(&r.version))
    });
    match staged {
        Ok(true) => notify::info(
            app,
            "Ceibo Cap",
            &format!("La versión {} se instalará al cerrar la app.", r.version),
        ),
        Ok(false) => {}
        Err(e) => eprintln!("ceibo: no se pudo preparar la actualización automática: {e}"),
    }
}

/// Descarga y deja listo el paquete, salvo que ya haya uno: volver a descargar vaciaría la carpeta
/// donde está. Devuelve si dejó uno nuevo.
fn stage_once(
    downloads: &Mutex<()>,
    staged: &Mutex<Option<PathBuf>>,
    download: impl FnOnce() -> Result<PathBuf, String>,
) -> Result<bool, String> {
    let _turn = take_turn(downloads);
    if staged.lock().map(|s| s.is_some()).unwrap_or(true) {
        return Ok(false);
    }
    let asset = download()?;
    if let Ok(mut s) = staged.lock() {
        *s = Some(asset);
    }
    Ok(true)
}

/// Espera a que termine la descarga en curso, si la hay.
fn take_turn(downloads: &Mutex<()>) -> MutexGuard<'_, ()> {
    downloads.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Paquete para instalar ya: el que estaba listo, si es de `version`, o uno recién descargado. En los
/// dos casos deja de estar listo para el cierre: la descarga vacía su carpeta y puede fallar.
fn package_to_install(
    staged: &Mutex<Option<PathBuf>>,
    version: &str,
    download: impl FnOnce() -> Result<PathBuf, String>,
) -> Result<PathBuf, String> {
    let ready = staged.lock().ok().and_then(|mut s| s.take());
    let prefix = format!("ceibo-{version}-");
    match ready {
        Some(p)
            if p.is_file()
                && p.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with(&prefix)) =>
        {
            Ok(p)
        }
        _ => download(),
    }
}

/// El paquete para instalar ya; `None` si se está grabando: entonces queda listo para el cierre.
fn install_unless_recording(
    staged: &Mutex<Option<PathBuf>>,
    asset: PathBuf,
    recording: impl FnOnce() -> bool,
) -> Option<PathBuf> {
    if !recording() {
        return Some(asset);
    }
    if let Ok(mut s) = staged.lock() {
        *s = Some(asset);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(notified: &str) -> (bool, bool, bool) {
        let (mut noticed, mut staged) = (false, false);
        let shown = announce_and_stage(notified, "1.2.3", || noticed = true, || staged = true);
        (shown, noticed, staged)
    }

    #[test]
    fn a_new_version_is_announced_and_staged() {
        assert_eq!(run(""), (true, true, true));
    }

    #[test]
    fn an_already_announced_version_is_staged_again_without_a_notice() {
        assert_eq!(run("1.2.3"), (false, false, true));
    }

    #[test]
    fn a_staged_package_is_kept_and_only_a_failure_is_retried() {
        let (downloads, staged) = (Mutex::new(()), Mutex::new(None));
        assert!(stage_once(&downloads, &staged, || Err("sin red".into())).is_err());
        assert_eq!(stage_once(&downloads, &staged, || Ok("a".into())), Ok(true));
        assert_eq!(
            stage_once(&downloads, &staged, || panic!("no se vuelve a descargar")),
            Ok(false)
        );
        assert_eq!(*staged.lock().expect("staged"), Some("a".into()));
    }

    #[test]
    fn installing_now_forgets_the_staged_package_before_downloading() {
        let staged = Mutex::new(Some(PathBuf::from("a")));
        let result = package_to_install(&staged, "1.2.3", || {
            assert_eq!(*staged.lock().expect("staged"), None);
            Err("sin red".into())
        });
        assert_eq!(result, Err("sin red".into()));
        assert_eq!(*staged.lock().expect("staged"), None);
    }

    #[test]
    fn installing_now_uses_the_staged_package_of_that_version() {
        let d = tempfile::tempdir().expect("tmp");
        let package = d.path().join("ceibo-1.2.3-linux-x86_64.tar.gz");
        std::fs::write(&package, "x").expect("w");
        let staged = Mutex::new(Some(package.clone()));
        let result = package_to_install(&staged, "1.2.3", || panic!("ya está descargado"));
        assert_eq!(result, Ok(package.clone()));
        assert_eq!(*staged.lock().expect("staged"), None);
        // De otra versión, o si ya no está en el disco, se descarga.
        let fresh = || Ok(PathBuf::from("nuevo"));
        let staged = Mutex::new(Some(package.clone()));
        assert_eq!(package_to_install(&staged, "1.2.30", fresh), fresh());
        std::fs::remove_file(&package).expect("rm");
        let staged = Mutex::new(Some(package));
        assert_eq!(package_to_install(&staged, "1.2.3", fresh), fresh());
    }

    #[test]
    fn a_recording_started_during_the_download_leaves_the_package_for_the_exit() {
        let staged = Mutex::new(None);
        let package = PathBuf::from("a");
        let now = install_unless_recording(&staged, package.clone(), || false);
        assert_eq!(now, Some(package.clone()));
        assert_eq!(*staged.lock().expect("staged"), None);
        let now = install_unless_recording(&staged, package.clone(), || true);
        assert_eq!(now, None);
        assert_eq!(*staged.lock().expect("staged"), Some(package));
    }

    #[test]
    fn the_automatic_download_waits_for_the_one_in_progress() {
        let (downloads, staged) = (Mutex::new(()), Mutex::new(None));
        let started = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|s| {
            let turn = take_turn(&downloads);
            let automatic = s.spawn(|| {
                stage_once(&downloads, &staged, || {
                    started.store(true, std::sync::atomic::Ordering::SeqCst);
                    Ok("a".into())
                })
            });
            std::thread::sleep(Duration::from_millis(100));
            assert!(!started.load(std::sync::atomic::Ordering::SeqCst));
            drop(turn);
            assert_eq!(automatic.join().expect("hilo"), Ok(true));
        });
    }
}
