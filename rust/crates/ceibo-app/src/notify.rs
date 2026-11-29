//! Notificaciones del sistema mediante el plugin de Tauri.

use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

pub fn info(app: &AppHandle, title: &str, body: &str) {
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        eprintln!("ceibo: no se pudo mostrar la notificación «{title}»: {e}");
    }
}

/// Los errores se avisan siempre (no dependen de los ajustes).
pub fn error(app: &AppHandle, body: &str) {
    info(app, "Ceibo Cap: error", body);
}
