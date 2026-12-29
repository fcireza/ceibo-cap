//! Ceibo para Linux y Windows: ícono de bandeja y ventana de Ajustes (Tauri 2).

mod command;
mod commands;
// Wayland (portal ScreenCast + PipeWire) y el paso del fd solo existen en Unix; en Windows no se
// compila nada de esto.
#[cfg(unix)]
mod fd_inherit;
mod folder_picker;
mod format;
mod headless;
mod hotkey;
mod icon;
mod launch_mode;
mod menu_model;
mod monitor;
mod notify;
mod process_wait;
mod recorder;
mod setting_keys;
mod settings_window;
mod single_instance;
mod tray;
mod update_check;
#[cfg(unix)]
mod wayland;
mod window_list;

use ceibo_core::settings::resolve_settings_path;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::Menu;
use tauri::{Manager, RunEvent, Wry};
use tauri_plugin_global_shortcut::ShortcutState;

pub struct AppState {
    pub settings_path: PathBuf,
    /// Grabador; ver en `recorder::Recorder` el protocolo de candados con la bandeja.
    pub recorder: recorder::Recorder<recorder::Active>,
    /// Cancela el arranque de Wayland mientras espera al selector del sistema (salir, o pulsar
    /// el atajo otra vez); ver `recorder::toggle` y `recorder::quit`.
    #[cfg(unix)]
    pub wayland_cancel: wayland::CancelHub,
    pub recording_menu: Mutex<Option<Menu<Wry>>>,
    /// Apps y ventanas del menú «Grabar una app» (se lista fuera del hilo de la interfaz).
    pub windows: Mutex<window_list::WindowCache>,
    /// Versión nueva encontrada al abrir o en el chequeo diario.
    pub update: Mutex<Option<ceibo_core::update::Release>>,
    /// Paquete ya descargado y verificado que se instala al cerrar la app (actualización automática).
    pub staged: Mutex<Option<std::path::PathBuf>>,
    /// Esta instancia es la de la bandeja y maneja el atajo global (no la de `--settings`).
    pub owns_shortcut: bool,
    /// Atajo registrado ahora (texto canónico); `None` si el sistema no dejó registrarlo.
    pub registered_shortcut: Mutex<Option<String>>,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = match launch_mode::parse(&args) {
        Ok(mode) => mode,
        Err(m) => {
            eprintln!("Error: {m}");
            std::process::exit(i32::from(headless::EXIT_INVALID));
        }
    };
    // Subcomandos: sin Tauri, sin ventana ni bandeja.
    if let launch_mode::LaunchMode::Headless(cmd) = &mode {
        return match headless::run(cmd) {
            Ok(()) => (),
            Err(f) => {
                eprintln!("Error: {}", f.message());
                std::process::exit(i32::from(f.exit_code()));
            }
        };
    }
    let Some(settings_path) = resolve_settings_path() else {
        eprintln!("ceibo: no se encontró la carpeta de configuración.");
        std::process::exit(1);
    };
    // Un segundo arranque de la bandeja abre solo Ajustes. `_lock` vive hasta que termina el proceso.
    let (mode, _lock) = single_instance::claim(mode, &settings_path.with_file_name("ceibo.lock"));
    // Modo --settings: siempre una ventana propia, sin segunda bandeja ni atajo
    // (lo más simple y seguro; Guardar escribe el mismo JSON que lee la app de bandeja).
    let settings_only = mode == launch_mode::LaunchMode::SettingsOnly;

    let built = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                // Solo hay un atajo registrado (el de Ajustes): cualquier pulsación lo es.
                .with_handler(move |app, _pressed, event| {
                    if event.state() == ShortcutState::Pressed {
                        recorder::toggle(app);
                    }
                })
                .build(),
        )
        .manage(AppState {
            settings_path,
            recorder: recorder::Recorder::default(),
            #[cfg(unix)]
            wayland_cancel: wayland::CancelHub::default(),
            recording_menu: Mutex::new(None),
            windows: Mutex::new(window_list::WindowCache::default()),
            update: Mutex::new(None),
            staged: Mutex::new(None),
            owns_shortcut: !settings_only,
            registered_shortcut: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_appearance,
            commands::save_settings,
            commands::get_launch_at_login,
            commands::get_update_info,
            commands::get_platform,
            commands::get_presets,
            commands::get_recordings_dir,
            commands::pick_save_dir,
            commands::requirements,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            tray::apply_appearance(
                &handle,
                ceibo_core::settings::Settings::load(&app.state::<AppState>().settings_path)
                    .appearance,
            );
            if settings_only {
                settings_window::show(&handle);
                return Ok(());
            }
            tray::create(&handle)?;
            // Si falla (por ejemplo en Wayland) se registra y se sigue sin atajo.
            let state = app.state::<AppState>();
            let wanted = ceibo_core::settings::Settings::load(&state.settings_path).shortcut;
            match hotkey::replace(&handle, None, &wanted) {
                Ok(()) => *state.registered_shortcut.lock().expect("shortcut") = Some(wanted),
                Err(e) => {
                    eprintln!("ceibo: {wanted}: {e}");
                    notify::info(
                        &handle,
                        "Ceibo Cap",
                        &format!("No se pudo registrar el atajo {wanted} ({e}); usa el menú de la bandeja."),
                    );
                }
            }
            update_check::spawn(&handle);
            tray::refresh_windows_async(&handle);
            std::thread::spawn(move || {
                let mut seconds = 0u64;
                loop {
                    std::thread::sleep(Duration::from_secs(1));
                    recorder::tick(&handle);
                    seconds += 1;
                    // La lista de ventanas se renueva en reposo, nunca mientras se graba.
                    if seconds.is_multiple_of(window_list::IDLE_REFRESH_SECS)
                        && recorder::is_idle(&handle)
                    {
                        tray::refresh_windows_async(&handle);
                    }
                }
            });
            Ok(())
        })
        .build(tauri::generate_context!());

    match built {
        Ok(app) => app.run(move |app, event| {
            if let RunEvent::Exit = event {
                update_check::apply_staged(app);
            }
            // La app vive en la bandeja: cerrar Ajustes no la termina.
            if let RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() && !settings_only {
                    api.prevent_exit();
                }
            }
        }),
        Err(e) => {
            eprintln!("ceibo: no se pudo iniciar la app: {e}");
            std::process::exit(1);
        }
    }
}
