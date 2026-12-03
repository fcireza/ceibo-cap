//! Bandeja del sistema: construye los menús reales a partir de `menu_model`.

use crate::menu_model::{
    idle_entries_with_empty, recording_entries, stopping_entries, stopping_tooltip, tooltip, Entry,
    ID_ALL_PREFIX, ID_APPEARANCE, ID_APPEARANCE_PREFIX, ID_MIC, ID_OPEN_FOLDER, ID_QUIT,
    ID_RECORD_SCREEN, ID_SETTINGS, ID_STOP, ID_SYSTEM_AUDIO, ID_UPDATE, ID_WINDOW_PREFIX,
};
use crate::{icon, recorder, settings_window, window_list, AppState};
use ceibo_core::paths::effective_save_dir;
use ceibo_core::record::Target;
use ceibo_core::settings::{Appearance, Settings};
use std::time::Instant;
use tauri::menu::{
    CheckMenuItem, IconMenuItem, IsMenuItem, Menu, MenuEvent, MenuItem, MenuItemKind,
    PredefinedMenuItem, Submenu,
};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

const TRAY_ID: &str = "main";

/// Acelerador que se le entrega a la biblioteca del menú, o `None` si su propio parser lo
/// rechaza (la biblioteca lo descartaría en silencio; así queda explícito y se registra).
/// Decisión pura: no toca ningún menú.
fn accelerator_for(shortcut: &str) -> Option<String> {
    use std::str::FromStr;
    tauri_plugin_global_shortcut::Shortcut::from_str(shortcut)
        .ok()
        .map(|_| shortcut.to_string())
}

/// Atajo que dibuja la bandeja a la derecha del ítem (Windows y Linux). En el menú emergente de
/// la bandeja muda no registra el acelerador como tecla (solo lo hace en menús de ventana), así que
/// es solo informativo y no duplica al atajo global. En macOS lo dibuja la app Swift.
/// Si la biblioteca rechaza la combinación, el ítem se crea sin atajo y el menú sigue entero.
fn accelerator(shortcut: &Option<String>) -> Option<String> {
    if cfg!(target_os = "macos") {
        return None;
    }
    let saved = shortcut.as_deref()?;
    let accel = accelerator_for(saved);
    if accel.is_none() {
        eprintln!("ceibo: la bandeja no acepta el atajo «{saved}»; se muestra sin atajo.");
    }
    accel
}

fn append_all(
    app: &AppHandle,
    entries: &[Entry],
    add: &mut dyn FnMut(&dyn IsMenuItem<Wry>) -> tauri::Result<()>,
) -> tauri::Result<()> {
    for e in entries {
        match e {
            Entry::Separator => add(&PredefinedMenuItem::separator(app)?)?,
            Entry::Item {
                id,
                text,
                checked: None,
                enabled,
                shortcut,
            } => add(&MenuItem::with_id(
                app,
                id,
                text,
                *enabled,
                accelerator(shortcut),
            )?)?,
            Entry::Item {
                id,
                text,
                checked: Some(c),
                enabled,
                shortcut,
            } => add(&CheckMenuItem::with_id(
                app,
                id,
                text,
                *enabled,
                *c,
                accelerator(shortcut),
            )?)?,
            Entry::Update { id, text } => add(&IconMenuItem::with_id(
                app,
                id,
                text,
                true,
                Some(icon::update_dot()),
                None::<&str>,
            )?)?,
            Entry::Submenu { id, text, items } => {
                let sub = Submenu::with_id(app, id, text, true)?;
                append_all(app, items, &mut |i| sub.append(i))?;
                add(&sub)?;
            }
        }
    }
    Ok(())
}

fn build_menu(app: &AppHandle, entries: &[Entry]) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    append_all(app, entries, &mut |i| menu.append(i))?;
    Ok(menu)
}

fn idle_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let state = app.state::<AppState>();
    let settings = Settings::load(&state.settings_path);
    let update = crate::update_check::known(app).map(|r| r.version);
    let (windows, missing) = state
        .windows
        .lock()
        .map(|c| (c.groups.clone(), c.missing.clone()))
        .unwrap_or_default();
    let empty = ceibo_core::requirements::empty_window_list_text(
        ceibo_core::requirements::host_os(),
        &missing,
    );
    build_menu(
        app,
        &idle_entries_with_empty(&settings, &windows, update.as_deref(), empty),
    )
}

fn set_menu(app: &AppHandle, menu: Menu<Wry>, tip: &str, recording: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        if let Some(image) = icon::tray_image(recording) {
            let _ = tray.set_icon(Some(image));
        }
        if let Err(e) = tray.set_menu(Some(menu)) {
            eprintln!("ceibo: no se pudo cambiar el menú: {e}");
        }
        let _ = tray.set_tooltip(Some(tip));
    }
}

/// Pone el menú de reposo con la lista de ventanas que ya se conoce, sin volver a listar.
fn rebuild_idle_menu(app: &AppHandle) {
    match idle_menu(app) {
        Ok(m) => set_menu(app, m, &tooltip(None), false),
        Err(e) => eprintln!("ceibo: no se pudo construir el menú: {e}"),
    }
}

/// Como `rebuild_idle_menu`, pero solo si sigue en reposo al cambiar el menú (hilo de trabajo):
/// `Recorder::render` ordena este cambio con los de grabar/detener, así que el menú de reposo nunca
/// pisa al de grabación, y no tiene tomado el estado del grabador (ver `recorder::Recorder`).
fn rebuild_idle_menu_if_idle(app: &AppHandle) {
    app.state::<AppState>().recorder.render(|phase| {
        if phase == recorder::Phase::Idle {
            rebuild_idle_menu(app);
        }
    });
}

/// Lista las apps y ventanas en un hilo aparte (nunca bloquea la interfaz) y, si la lista cambió y
/// la app sigue en reposo, reconstruye el menú. Se ignora si ya hay un listado en curso o el último
/// fue hace menos de `window_list::MIN_INTERVAL`.
pub fn refresh_windows_async(app: &AppHandle) {
    {
        let state = app.state::<AppState>();
        let Ok(mut cache) = state.windows.lock() else {
            return;
        };
        if !window_list::should_list(&cache, Instant::now(), window_list::MIN_INTERVAL) {
            return;
        }
        cache.in_flight = true;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let groups =
            std::panic::catch_unwind(ceibo_core::windows::list_grouped).unwrap_or_default();
        // Los requisitos se miden en el mismo hilo (buscan en el PATH: nunca en el de la interfaz).
        let missing =
            std::panic::catch_unwind(ceibo_core::requirements::current).unwrap_or_default();
        let changed = {
            let state = app.state::<AppState>();
            let result = match state.windows.lock() {
                Ok(mut cache) => {
                    cache.in_flight = false;
                    cache.last_listed = Some(Instant::now());
                    let changed = cache.groups != groups || cache.missing != missing;
                    cache.groups = groups;
                    cache.missing = missing;
                    changed
                }
                Err(_) => false,
            };
            result
        };
        // Solo cuando la lista cambió; con el menú abierto el sistema puede mostrar el cambio al
        // cerrarlo y volver a abrirlo (no hay una forma portátil de saber si está abierto).
        if changed {
            rebuild_idle_menu_if_idle(&app);
        }
    });
}

/// Reconstruye el menú en reposo (tras cambiar ajustes); no toca el de grabación. También pide
/// una lista de ventanas nueva (en segundo plano).
/// Se llama desde el hilo de eventos: nunca espera. Si otro hilo está cambiando la bandeja, se
/// rehace en un hilo de trabajo cuando termine.
pub fn refresh_idle_menu(app: &AppHandle) {
    match recorder::refresh_idle_with(&app.state::<AppState>().recorder, || rebuild_idle_menu(app))
    {
        Some(false) => return,
        Some(true) => {}
        None => {
            let app = app.clone();
            std::thread::spawn(move || rebuild_idle_menu_if_idle(&app));
        }
    }
    refresh_windows_async(app);
}

/// Pone el menú de reposo SIN consultar el estado: lo llama `recorder::stop_blocking` dentro de
/// `Recorder::render`, que ya comprobó el reposo. Para el resto de los casos usa `refresh_idle_menu`.
pub fn show_idle(app: &AppHandle) {
    rebuild_idle_menu(app);
    refresh_windows_async(app);
}

pub fn show_stopping(app: &AppHandle) {
    match build_menu(app, &stopping_entries()) {
        Ok(m) => set_menu(app, m, &stopping_tooltip(), true),
        Err(e) => eprintln!("ceibo: no se pudo construir el menú: {e}"),
    }
}

pub fn show_recording(app: &AppHandle, secs: u64) {
    match build_menu(
        app,
        &recording_entries(
            secs,
            &Settings::load(&app.state::<AppState>().settings_path),
        ),
    ) {
        Ok(m) => {
            if let Ok(mut slot) = app.state::<AppState>().recording_menu.lock() {
                *slot = Some(m.clone());
            }
            set_menu(app, m, &tooltip(Some(secs)), true);
        }
        Err(e) => eprintln!("ceibo: no se pudo construir el menú: {e}"),
    }
}

/// Actualiza el texto «Detener grabación  mm:ss» y el tooltip sin rehacer el menú.
pub fn update_timer(app: &AppHandle, secs: u64, tip: &str) {
    // Se copia el ítem y se suelta el candado antes de `set_text` (que espera al hilo principal).
    let item = app
        .state::<AppState>()
        .recording_menu
        .lock()
        .ok()
        .and_then(|slot| slot.as_ref().and_then(|m| m.get(ID_STOP)));
    if let Some(MenuItemKind::MenuItem(i)) = item {
        let _ = i.set_text(crate::menu_model::stop_label(secs));
    }
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(tip));
    }
}

fn toggle_setting(app: &AppHandle, f: impl FnOnce(&mut Settings)) {
    let path = app.state::<AppState>().settings_path.clone();
    let mut s = Settings::load(&path);
    f(&mut s);
    if let Err(e) = s.save(&path) {
        eprintln!("ceibo: no se pudieron guardar los ajustes: {e}");
    }
    refresh_idle_menu(app);
}

/// Aplica el modo a las ventanas de la app; `Auto` vuelve a seguir al sistema.
pub fn apply_appearance(app: &AppHandle, appearance: Appearance) {
    app.set_theme(match appearance {
        Appearance::Light => Some(tauri::Theme::Light),
        Appearance::Dark => Some(tauri::Theme::Dark),
        Appearance::Auto => None,
    });
}

/// Guarda el modo, lo aplica y deja marcado solo ese en el menú de grabando
/// (el de reposo se vuelve a armar solo).
fn set_appearance(app: &AppHandle, appearance: Appearance) {
    toggle_setting(app, |s| s.appearance = appearance);
    apply_appearance(app, appearance);
    // Copia y suelta el candado antes de tocar el menú (mismo criterio que `update_timer`).
    let sub = app
        .state::<AppState>()
        .recording_menu
        .lock()
        .ok()
        .and_then(|slot| slot.as_ref().and_then(|m| m.get(ID_APPEARANCE)));
    if let Some(MenuItemKind::Submenu(sub)) = sub {
        for (a, key, _) in crate::menu_model::APPEARANCES {
            if let Some(MenuItemKind::Check(c)) = sub.get(&format!("{ID_APPEARANCE_PREFIX}{key}")) {
                let _ = c.set_checked(a == appearance);
            }
        }
    }
}

fn open_folder(app: &AppHandle) {
    // La carpeta de «Guardar en»; si no está disponible, la por defecto con el mismo aviso.
    let save = effective_save_dir(&Settings::load(&app.state::<AppState>().settings_path).save_dir);
    if let Some(notice) = &save.notice {
        crate::notify::save_dir_unavailable(app, notice);
    }
    let dir = save.dir;
    if let Err(e) = std::fs::create_dir_all(&dir) {
        crate::notify::error(app, &format!("No se pudo crear la carpeta: {e}"));
        return;
    }
    let opener = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(opener).arg(&dir).spawn() {
        crate::notify::error(app, &format!("No se pudo abrir la carpeta: {e}"));
    }
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    let id = event.id().as_ref();
    match id {
        ID_RECORD_SCREEN => recorder::start(app, Target::Screen),
        ID_STOP => recorder::stop_async(app),
        ID_SYSTEM_AUDIO => toggle_setting(app, |s| s.system_audio = !s.system_audio),
        ID_MIC => toggle_setting(app, |s| s.mic = !s.mic),
        ID_SETTINGS => settings_window::show(app),
        ID_OPEN_FOLDER => {
            // La prueba de la carpeta puede tardar hasta 2 s: fuera del hilo del menú.
            let app = app.clone();
            std::thread::spawn(move || open_folder(&app));
        }
        ID_UPDATE => crate::update_check::install_now(app),
        ID_QUIT => recorder::quit(app),
        other => {
            if let Some(key) = other.strip_prefix(ID_APPEARANCE_PREFIX) {
                if let Some((a, _, _)) = crate::menu_model::APPEARANCES
                    .iter()
                    .find(|(_, k, _)| *k == key)
                {
                    set_appearance(app, *a);
                }
            } else if let Some(name) = other.strip_prefix(ID_ALL_PREFIX) {
                recorder::start_app_area(app, name.to_string());
            } else if let Some(window) = other.strip_prefix(ID_WINDOW_PREFIX) {
                recorder::start(app, Target::Window(window.to_string()));
            }
        }
    }
    // Los ítems con casilla cambian solos al hacer clic: vuelve a reflejar los ajustes.
    if recorder::is_idle(app) {
        refresh_idle_menu(app);
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let menu = idle_menu(app)?;
    // Windows entrega clics al ícono: el izquierdo graba y el menú va con el derecho.
    // En Linux el sistema no los entrega: el clic abre el menú y su primer ítem graba.
    let left_click_opens_menu = !cfg!(any(windows, target_os = "macos"));
    let mut builder = TrayIconBuilder::with_id(TRAY_ID);
    if let Some(image) = icon::tray_image(false) {
        builder = builder.icon(image);
    }
    builder
        .tooltip(tooltip(None))
        .menu(&menu)
        .show_menu_on_left_click(left_click_opens_menu)
        .on_menu_event(on_menu_event)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if !cfg!(any(windows, target_os = "macos")) {
                    return;
                }
                recorder::toggle(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accelerator_is_kept_when_the_library_parses_it() {
        for ok in [
            "Ctrl+Alt+R",
            "Ctrl+Shift+K",
            "Super+5",
            "Alt+F12",
            "Ctrl+Alt+Super+Q",
        ] {
            assert_eq!(accelerator_for(ok).as_deref(), Some(ok), "{ok}");
        }
    }

    #[test]
    fn accelerator_is_dropped_when_the_library_rejects_it() {
        for bad in ["", "Ctrl+", "Ctrl+Alt+Ñ", "Ctrl+Alt+Nada", "nonsense+++"] {
            assert_eq!(accelerator_for(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn every_shortcut_our_parser_accepts_is_accepted_by_the_library() {
        // Las formas canónicas que puede producir `parse_shortcut`.
        for mods in [
            "Ctrl",
            "Alt",
            "Ctrl+Alt",
            "Ctrl+Shift",
            "Alt+Super",
            "Ctrl+Alt+Shift+Super",
        ] {
            for key in ["A", "Z", "0", "9", "F1", "F12"] {
                let s = format!("{mods}+{key}");
                let canon = ceibo_core::shortcut::parse_shortcut(&s)
                    .expect(&s)
                    .to_string();
                assert_eq!(
                    accelerator_for(&canon).as_deref(),
                    Some(canon.as_str()),
                    "{canon}"
                );
            }
        }
    }
}
