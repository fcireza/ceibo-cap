//! Una sola app de bandeja por usuario (Windows y Linux): la primera toma un candado de archivo.

use crate::launch_mode::LaunchMode;
use std::fs::{File, TryLockError};
use std::path::Path;

/// Modo con el que arrancar. El archivo devuelto es el candado: hay que mantenerlo vivo mientras
/// viva el proceso.
pub fn claim(mode: LaunchMode, lock_path: &Path) -> (LaunchMode, Option<File>) {
    if mode != LaunchMode::Tray {
        return (mode, None);
    }
    match open(lock_path).map(|f| (f.try_lock(), f)) {
        Ok((Ok(()), file)) => (mode, Some(file)),
        Ok((Err(TryLockError::WouldBlock), _)) => (LaunchMode::SettingsOnly, None),
        // Sin candado utilizable se arranca como siempre.
        Ok((Err(TryLockError::Error(e)), _)) | Err(e) => {
            eprintln!("ceibo: no se pudo tomar el candado de instancia: {e}");
            (mode, None)
        }
    }
}

fn open(path: &Path) -> std::io::Result<File> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_tray_opens_only_settings_while_the_first_one_lives() {
        let d = tempfile::tempdir().expect("tmp");
        let path = d.path().join("nueva").join("ceibo.lock");
        let (mode, first) = claim(LaunchMode::Tray, &path);
        assert_eq!(mode, LaunchMode::Tray);
        assert!(first.is_some());
        let (mode, second) = claim(LaunchMode::Tray, &path);
        assert_eq!(mode, LaunchMode::SettingsOnly);
        assert!(second.is_none());
        // Con `drop` solo, un hijo de otra prueba a medio lanzar puede retener el candado un instante.
        first.expect("candado").unlock().expect("unlock");
        assert_eq!(claim(LaunchMode::Tray, &path).0, LaunchMode::Tray);
    }

    #[test]
    fn settings_only_does_not_take_the_lock() {
        let d = tempfile::tempdir().expect("tmp");
        let path = d.path().join("ceibo.lock");
        let (mode, lock) = claim(LaunchMode::SettingsOnly, &path);
        assert_eq!(mode, LaunchMode::SettingsOnly);
        assert!(lock.is_none());
        assert_eq!(claim(LaunchMode::Tray, &path).0, LaunchMode::Tray);
    }

    #[test]
    fn an_unusable_lock_starts_the_tray_anyway() {
        let d = tempfile::tempdir().expect("tmp");
        let (mode, lock) = claim(LaunchMode::Tray, d.path());
        assert_eq!(mode, LaunchMode::Tray);
        assert!(lock.is_none());
    }
}
