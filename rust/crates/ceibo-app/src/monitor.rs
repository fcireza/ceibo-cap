//! Reglas de avisos durante la grabación (puras; usan las reglas de ceibo-core).

use crate::format::format_size;
use ceibo_core::alerts::{should_warn_big_file, should_warn_low_disk, LOW_DISK_THRESHOLD_BYTES};
use ceibo_core::settings::Settings;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Alert {
    LowDisk { free_bytes: u64 },
    BigFile { gb: u32 },
}

impl Alert {
    pub fn title_and_body(&self) -> (String, String) {
        match self {
            Self::LowDisk { free_bytes } => (
                "Poco espacio en disco".into(),
                format!("Quedan {} libres.", format_size(*free_bytes)),
            ),
            Self::BigFile { gb } => (
                "Archivo muy grande".into(),
                format!("La grabación ya pasó de {gb} GB."),
            ),
        }
    }
}

/// Cada aviso se da una sola vez por grabación.
#[derive(Debug, Default)]
pub struct AlertState {
    low_disk_warned: bool,
    big_file_warned: bool,
}

impl AlertState {
    pub fn check(&mut self, s: &Settings, free_bytes: Option<u64>, file_bytes: u64) -> Vec<Alert> {
        let mut out = Vec::new();
        if s.notify_disk {
            if let Some(free) = free_bytes {
                if should_warn_low_disk(free, LOW_DISK_THRESHOLD_BYTES, self.low_disk_warned) {
                    self.low_disk_warned = true;
                    out.push(Alert::LowDisk { free_bytes: free });
                }
            }
        }
        if s.notify_big && should_warn_big_file(file_bytes, s.notify_big_gb, self.big_file_warned) {
            self.big_file_warned = true;
            out.push(Alert::BigFile {
                gb: s.notify_big_gb,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_disk_alerts_once() {
        let mut st = AlertState::default();
        let s = Settings::default();
        assert_eq!(
            st.check(&s, Some(1_000_000_000), 0),
            vec![Alert::LowDisk {
                free_bytes: 1_000_000_000
            }]
        );
        assert!(st.check(&s, Some(1_000_000_000), 0).is_empty());
        assert!(AlertState::default()
            .check(&s, Some(50_000_000_000), 0)
            .is_empty());
    }

    #[test]
    fn big_file_alerts_once_at_the_chosen_size() {
        let mut st = AlertState::default();
        let s = Settings::default();
        assert!(st.check(&s, None, 4_999_999_999).is_empty());
        assert_eq!(
            st.check(&s, None, 5_000_000_000),
            vec![Alert::BigFile { gb: 5 }]
        );
        assert!(st.check(&s, None, 6_000_000_000).is_empty());
    }

    #[test]
    fn disabled_notifications_stay_silent() {
        let mut st = AlertState::default();
        let s = Settings {
            notify_disk: false,
            notify_big: false,
            ..Settings::default()
        };
        assert!(st.check(&s, Some(0), 99_000_000_000).is_empty());
    }

    #[test]
    fn alert_texts_are_spanish() {
        let (t, b) = Alert::LowDisk {
            free_bytes: 2_000_000_000,
        }
        .title_and_body();
        assert_eq!(
            (t.as_str(), b.as_str()),
            ("Poco espacio en disco", "Quedan 2.0 GB libres.")
        );
        let (t, _) = Alert::BigFile { gb: 5 }.title_and_body();
        assert_eq!(t, "Archivo muy grande");
    }
}
