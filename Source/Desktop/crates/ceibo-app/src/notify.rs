//! Notificaciones del sistema mediante el plugin de Tauri.

use ceibo_core::paths::SAVE_DIR_UNAVAILABLE_TITLE;
use std::sync::atomic::{AtomicBool, Ordering};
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

/// ¿Ya se avisó en esta apertura de la app que la carpeta elegida no está disponible?
static SAVE_DIR_NOTICE_SHOWN: AtomicBool = AtomicBool::new(false);

/// Decisión pura: el aviso se muestra solo la primera vez que hace falta (`shown` pasa a `true`
/// en ese momento, de forma atómica: dos inicios a la vez no lo muestran dos veces).
fn first_notice<'a>(shown: &AtomicBool, notice: Option<&'a str>) -> Option<&'a str> {
    notice.filter(|_| !shown.swap(true, Ordering::SeqCst))
}

/// «Carpeta no disponible»: una vez por apertura de la app (como macOS), no en cada grabación ni
/// cada vez que se abre la carpeta. La carpeta que falta no se crea: una ruta escrita a mano en un
/// montaje desconectado dejaría carpetas sueltas en el punto de montaje vacío.
pub fn save_dir_unavailable(app: &AppHandle, notice: &str) {
    if let Some(body) = first_notice(&SAVE_DIR_NOTICE_SHOWN, Some(notice)) {
        info(app, SAVE_DIR_UNAVAILABLE_TITLE, body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_notice_is_shown_once_per_launch() {
        let shown = AtomicBool::new(false);
        assert_eq!(
            first_notice(&shown, None),
            None,
            "sin aviso no gasta la vez"
        );
        assert_eq!(first_notice(&shown, Some("a")), Some("a"));
        assert_eq!(first_notice(&shown, Some("a")), None);
        assert_eq!(first_notice(&shown, Some("b")), None);
        assert!(shown.load(Ordering::SeqCst));
    }
}
