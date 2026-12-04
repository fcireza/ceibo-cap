//! Capa de comandos de Ajustes: funciones puras sobre un archivo (probadas) y
//! los comandos de Tauri que las envuelven.

use crate::folder_picker::{self, pick_result, Outcome, PickResult, PickerOs};
use crate::AppState;
use ceibo_core::paths::{
    effective_save_dir, is_writable_dir_bounded, recordings_dir, SAVE_DIR_UNAVAILABLE_TITLE,
};
use ceibo_core::quality::QualityPreset;
use ceibo_core::settings::Settings;
use serde::Serialize;
use std::io;
use std::path::Path;
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

/// Guarda los valores editados en Ajustes. `last_target` lo maneja el menú,
/// así que se conserva el del disco (la ventana puede llevar uno viejo).
pub fn store_settings(path: &Path, mut incoming: Settings) -> io::Result<Settings> {
    let disk = Settings::load(path);
    incoming.last_target = disk.last_target;
    // La apariencia se aplica al instante (menú o ventana), no con Guardar.
    incoming.appearance = disk.appearance;
    incoming.save(path)?;
    Ok(incoming)
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PresetInfo {
    pub id: &'static str,
    pub resolution: ceibo_core::quality::VideoResolution,
    pub fps: u32,
    pub codec: ceibo_core::quality::VideoCodec,
    pub audio: ceibo_core::quality::AudioQuality,
}

/// Los presets salen del núcleo para que la ventana no duplique los valores.
pub fn preset_infos() -> Vec<PresetInfo> {
    QualityPreset::ALL
        .into_iter()
        .map(|p| PresetInfo {
            id: match p {
                QualityPreset::Small => "small",
                QualityPreset::Normal => "normal",
                QualityPreset::High => "high",
            },
            resolution: p.resolution(),
            fps: p.fps(),
            codec: p.codec(),
            audio: p.audio(),
        })
        .collect()
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveResult {
    pub settings: Settings,
    /// Mensaje si no se pudo cambiar «abrir al iniciar sesión».
    pub warning: Option<String>,
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    Settings::load(&state.settings_path)
}

/// Cambia la apariencia al instante, sin pasar por Guardar.
#[tauri::command]
pub fn set_appearance(
    app: AppHandle,
    state: State<'_, AppState>,
    appearance: ceibo_core::settings::Appearance,
) -> Result<(), String> {
    let mut s = Settings::load(&state.settings_path);
    s.appearance = appearance;
    s.save(&state.settings_path)
        .map_err(|e| format!("No se pudieron guardar los ajustes: {e}"))?;
    crate::tray::apply_appearance(&app, appearance);
    crate::tray::refresh_idle_menu(&app);
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct UpdateInfo {
    pub current: &'static str,
    /// Versión nueva disponible, si se conoce.
    pub available: Option<String>,
}

#[tauri::command]
pub fn get_update_info(app: AppHandle) -> UpdateInfo {
    UpdateInfo {
        current: ceibo_core::update::current_version(),
        available: crate::update_check::known(&app).map(|r| r.version),
    }
}

#[tauri::command]
pub fn get_launch_at_login(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
pub fn get_platform() -> &'static str {
    std::env::consts::OS
}

/// Lo que falta según el sistema, la sesión, el `finder` y el flag `experimental` del archivo de
/// ajustes: apagado, la misma lista de siempre (`missing`); encendido, más la fila OPCIONAL
/// pulseaudio-utils (audio por app, `ceibo_core::app_audio`).
pub fn requirements_for(
    settings_path: &Path,
    os: ceibo_core::requirements::Os,
    session: ceibo_core::requirements::Session,
    finder: impl Fn(&str) -> bool,
) -> Vec<ceibo_core::requirements::Requirement> {
    let experimental = Settings::load(settings_path).experimental;
    ceibo_core::requirements::missing_for(os, session, experimental, finder)
}

/// «Faltan requisitos» de Ajustes (Windows y Linux; vacío en macOS). `async` para que la búsqueda
/// en el PATH no corra en el hilo de la interfaz.
#[tauri::command]
pub async fn requirements(
    state: State<'_, AppState>,
) -> Result<Vec<ceibo_core::requirements::Requirement>, ()> {
    use ceibo_core::requirements::{host_os, is_installed, session_from_env};
    Ok(requirements_for(
        &state.settings_path,
        host_os(),
        session_from_env(),
        is_installed,
    ))
}

#[tauri::command]
pub fn get_presets() -> Vec<PresetInfo> {
    preset_infos()
}

/// La carpeta por defecto (la que se usa con `saveDir` vacío).
#[tauri::command]
pub fn get_recordings_dir() -> String {
    recordings_dir().display().to_string()
}

/// «Cambiar…» de «Guardar en»: abre el selector de carpetas del sistema empezando en la carpeta
/// del borrador (`current`) y devuelve el nuevo borrador. No guarda nada: eso lo hace Guardar.
#[tauri::command]
pub async fn pick_save_dir(app: AppHandle, current: String) -> PickResult {
    let default_dir = recordings_dir();
    let Some(os) = PickerOs::current() else {
        return pick_result(Outcome::Unavailable, &default_dir, is_writable_dir_bounded);
    };
    let start = effective_save_dir(&current).dir;
    let outcome = tauri::async_runtime::spawn_blocking(move || folder_picker::pick(os, &start))
        .await
        .unwrap_or(Outcome::Unavailable);
    let result = pick_result(outcome, &default_dir, is_writable_dir_bounded);
    if result.kind == "picked" {
        if let Some(notice) = &result.notice {
            crate::notify::info(&app, SAVE_DIR_UNAVAILABLE_TITLE, notice);
        }
    }
    result
}

/// Qué hacer con el atajo global al guardar. Solo un atajo editado y que no se puede registrar impide
/// guardar; un registro fallido del arranque nunca bloquea otros ajustes.
#[derive(Debug, PartialEq)]
enum ShortcutAction {
    /// Registrar el nuevo atajo (si falla, no se guarda nada).
    Rebind,
    /// El atajo no cambió pero no estaba registrado: reintentar sin bloquear.
    Retry,
    /// No tocar el atajo.
    Keep,
}

fn shortcut_action(owns_shortcut: bool, edited: bool, registered: bool) -> ShortcutAction {
    match (owns_shortcut, edited, registered) {
        (false, _, _) => ShortcutAction::Keep,
        (true, true, _) => ShortcutAction::Rebind,
        (true, false, false) => ShortcutAction::Retry,
        (true, false, true) => ShortcutAction::Keep,
    }
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    mut settings: Settings,
) -> Result<SaveResult, String> {
    // El atajo se valida y se registra antes de guardar: si falla, no se toca nada.
    settings.shortcut = ceibo_core::shortcut::parse_shortcut(&settings.shortcut)
        .map_err(|e| format!("Atajo inválido: {e}"))?
        .to_string();
    let stored = Settings::load(&state.settings_path);
    // Solo se valida «Guardar en» si cambió: un valor viejo inválido no impide guardar lo demás.
    settings.save_dir = folder_picker::save_dir_to_store(&settings.save_dir, &stored.save_dir)?;
    let new_shortcut = settings.shortcut.clone();
    let mut registered = state.registered_shortcut.lock().expect("shortcut");
    let edited = new_shortcut != stored.shortcut;
    let previous = registered.clone();
    let action = shortcut_action(state.owns_shortcut, edited, registered.is_some());
    let rebind = action == ShortcutAction::Rebind;
    match action {
        ShortcutAction::Rebind => {
            crate::hotkey::replace(&app, previous.as_deref(), &new_shortcut)?;
            *registered = Some(new_shortcut.clone());
        }
        // El registro del arranque había fallado (Wayland, atajo ocupado): se reintenta sin molestar;
        // si vuelve a fallar, el resto de los ajustes se guarda igual.
        ShortcutAction::Retry => {
            if crate::hotkey::replace(&app, None, &new_shortcut).is_ok() {
                *registered = Some(new_shortcut.clone());
            }
        }
        ShortcutAction::Keep => {}
    }
    let wanted = settings.launch_at_login;
    let manager = app.autolaunch();
    let current = manager.is_enabled().unwrap_or(false);
    let mut warning = None;
    if wanted != current {
        let r = if wanted {
            manager.enable()
        } else {
            manager.disable()
        };
        if let Err(e) = r {
            warning = Some(format!(
                "No se pudo cambiar «Abrir Ceibo Cap al iniciar sesión»: {e}"
            ));
            settings.launch_at_login = current;
        }
    }
    let stored = match store_settings(&state.settings_path, settings) {
        Ok(s) => s,
        Err(e) => {
            if rebind {
                // No se guardó: vuelve el atajo anterior.
                if let Some(p) = &previous {
                    let _ = crate::hotkey::replace(&app, Some(&new_shortcut), p);
                }
                *registered = previous;
            }
            return Err(format!("No se pudieron guardar los ajustes: {e}"));
        }
    };
    drop(registered);
    crate::tray::refresh_idle_menu(&app);
    Ok(SaveResult {
        settings: stored,
        warning,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceibo_core::quality::{AudioQuality, VideoCodec, VideoResolution};

    /// «Faltan requisitos» de Ajustes lee `experimental` del archivo: apagado, la lista de siempre;
    /// encendido (Linux X11 sin pactl/parec), suma la fila opcional pulseaudio-utils al final.
    #[test]
    fn requirements_follow_the_experimental_flag_from_the_settings_file() {
        use ceibo_core::requirements::{missing, Os, Session};
        let d = tempfile::tempdir().expect("tmp");
        let path = d.path().join("s.json");
        let present = |n: &str| ["xprop", "xwininfo"].contains(&n);
        let off = requirements_for(&path, Os::Linux, Session::X11, present);
        assert_eq!(off, missing(Os::Linux, Session::X11, present));
        let ids: Vec<_> = off.iter().map(|r| r.id).collect();
        assert_eq!(ids, ["ffmpeg"]);
        Settings {
            experimental: true,
            ..Settings::default()
        }
        .save(&path)
        .expect("save");
        let on = requirements_for(&path, Os::Linux, Session::X11, present);
        let ids: Vec<_> = on.iter().map(|r| r.id).collect();
        assert_eq!(ids, ["ffmpeg", "pulseaudio-utils"]);
        assert_eq!(on[1].title, "pulseaudio-utils (opcional)");
        assert!(requirements_for(&path, Os::MacOs, Session::X11, present).is_empty());
    }

    #[test]
    fn a_failed_startup_registration_never_blocks_saving() {
        // Regresión: con el registro del arranque fallido (Wayland, atajo ocupado) y el atajo sin editar,
        // guardar cualquier ajuste no debe exigir registrarlo otra vez.
        assert_eq!(shortcut_action(true, false, false), ShortcutAction::Retry);
        assert_ne!(shortcut_action(true, false, false), ShortcutAction::Rebind);
    }

    #[test]
    fn only_an_edited_shortcut_is_rebound() {
        assert_eq!(shortcut_action(true, true, true), ShortcutAction::Rebind);
        assert_eq!(shortcut_action(true, true, false), ShortcutAction::Rebind);
        assert_eq!(shortcut_action(true, false, true), ShortcutAction::Keep);
        // La ventana de Ajustes (otro proceso) nunca toca el atajo global.
        assert_eq!(shortcut_action(false, true, false), ShortcutAction::Keep);
        assert_eq!(shortcut_action(false, false, false), ShortcutAction::Keep);
    }

    #[test]
    fn get_save_round_trip_on_a_temp_path() {
        let dir = tempfile::tempdir().expect("tmp");
        let path = dir.path().join("x").join("settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
        let s = Settings {
            resolution: VideoResolution::P720,
            fps: 15,
            codec: VideoCodec::Hevc,
            audio: AudioQuality::Medium,
            mic: true,
            notify_start: true,
            notify_big_gb: 10,
            ..Settings::default()
        };
        let stored = store_settings(&path, s.clone()).expect("store");
        assert_eq!(stored, s);
        assert_eq!(Settings::load(&path), s);
        assert_eq!(s.preset(), Some(QualityPreset::Small));
    }

    #[test]
    fn saving_keeps_the_last_target_chosen_from_the_menu() {
        let dir = tempfile::tempdir().expect("tmp");
        let path = dir.path().join("settings.json");
        let on_disk = Settings {
            last_target: "0xabc".into(),
            ..Settings::default()
        };
        on_disk.save(&path).expect("save");
        let edited = Settings {
            last_target: "screen".into(),
            mic: true,
            ..Settings::default()
        };
        let stored = store_settings(&path, edited).expect("store");
        assert_eq!(stored.last_target, "0xabc");
        assert!(Settings::load(&path).mic);
    }

    #[test]
    fn saving_stores_the_chosen_save_dir() {
        let dir = tempfile::tempdir().expect("tmp");
        let path = dir.path().join("settings.json");
        let edited = Settings {
            save_dir: "/media/a/Videos".into(),
            ..Settings::default()
        };
        let stored = store_settings(&path, edited).expect("store");
        assert_eq!(stored.save_dir, "/media/a/Videos");
        assert_eq!(Settings::load(&path).save_dir, "/media/a/Videos");
    }

    #[test]
    fn window_json_shape_matches_the_cli_file() {
        let json = serde_json::json!({
            "resolution": "p1080", "fps": 60, "codec": "hevc", "audio": "low",
            "systemAudio": false, "mic": true, "lastTarget": "screen",
            "notifySaved": false, "notifyStart": true, "notifyDisk": false,
            "notifyBig": false, "notifyBigGb": 2, "launchAtLogin": true
        });
        let s: Settings = serde_json::from_value(json).expect("parse");
        assert_eq!(s.resolution, VideoResolution::P1080);
        assert_eq!((s.fps, s.notify_big_gb), (60, 2));
        assert!(!s.system_audio && s.mic && s.launch_at_login);
    }

    #[test]
    fn presets_come_from_the_core() {
        let p = preset_infos();
        let ids: Vec<_> = p.iter().map(|x| x.id).collect();
        assert_eq!(ids, ["small", "normal", "high"]);
        assert_eq!(p[0].resolution, VideoResolution::P720);
        assert_eq!(p[0].fps, 15);
        assert_eq!(p[0].codec, VideoCodec::Hevc);
        assert_eq!(p[2].resolution, VideoResolution::Original);
        let v = serde_json::to_value(&p[0]).expect("json");
        assert_eq!(v["resolution"], "p720");
        assert_eq!(v["codec"], "hevc");
        assert_eq!(v["audio"], "medium");
    }
}
