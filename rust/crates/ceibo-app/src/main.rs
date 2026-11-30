//! Ceibo para Linux y Windows: ícono de bandeja y ventana de Ajustes (Tauri 2).

mod command;
mod commands;
mod format;
mod headless;
mod icon;
mod launch_mode;
mod menu_model;
mod monitor;
mod notify;
mod process_wait;
mod recorder;
mod setting_keys;
mod settings_window;
mod tray;
mod update_check;
mod window_list;

use ceibo_core::settings::resolve_settings_path;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::Menu;
use tauri::{Manager, RunEvent, Wry};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

pub struct AppState {
    pub settings_path: PathBuf,
    pub recorder: Mutex<recorder::RecorderState<recorder::Active>>,
    pub recording_menu: Mutex<Option<Menu<Wry>>>,
    pub lister: Box<dyn window_list::WindowLister>,
    /// Versión nueva encontrada al abrir o en el chequeo diario.
    pub update: Mutex<Option<ceibo_core::update::Release>>,
    /// Paquete ya descargado y verificado que se instala al cerrar la app (actualización automática).
    pub staged: Mutex<Option<std::path::PathBuf>>,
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
    // Modo --settings: siempre una ventana propia, sin segunda bandeja ni atajo
    // (lo más simple y seguro; Guardar escribe el mismo JSON que lee la app de bandeja).
    let settings_only = mode == launch_mode::LaunchMode::SettingsOnly;
    let shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyR);

    let built = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, pressed, event| {
                    if *pressed == shortcut && event.state() == ShortcutState::Pressed {
                        recorder::toggle(app);
                    }
                })
                .build(),
        )
        .manage(AppState {
            settings_path,
            recorder: Mutex::new(recorder::RecorderState::Idle),
            recording_menu: Mutex::new(None),
            lister: window_list::default_lister(),
            update: Mutex::new(None),
            staged: Mutex::new(None),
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
            if let Err(e) = app.global_shortcut().register(shortcut) {
                eprintln!("ceibo: no se pudo registrar Ctrl+Alt+R: {e}");
            }
            update_check::spawn(&handle);
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(1));
                recorder::tick(&handle);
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
