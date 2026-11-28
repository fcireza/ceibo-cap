//! Carpeta y nombre de las grabaciones.

use std::path::PathBuf;

/// `<Videos>/Grabaciones`; si el sistema no informa Videos, `~/Videos/Grabaciones`.
pub fn recordings_dir() -> PathBuf {
    let base = dirs::video_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Videos")))
        .unwrap_or_else(|| PathBuf::from("Videos"));
    base.join("Grabaciones")
}

/// Fecha y hora como enteros simples (sin dependencias de fechas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timestamp {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl Timestamp {
    /// Convierte segundos desde la época Unix a fecha civil UTC.
    pub fn from_unix_utc(secs: u64) -> Self {
        let days = (secs / 86_400) as i64;
        let rem = secs % 86_400;
        // Algoritmo de Howard Hinnant (civil_from_days).
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
        Self {
            year,
            month,
            day,
            hour: (rem / 3600) as u32,
            minute: (rem % 3600 / 60) as u32,
            second: (rem % 60) as u32,
        }
    }
}

impl Timestamp {
    /// Hora actual en la zona horaria local; si no se puede resolver, UTC.
    pub fn now_local() -> Self {
        use chrono::{Datelike, Local, TimeZone, Timelike};
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        match i64::try_from(secs)
            .ok()
            .and_then(|s| Local.timestamp_opt(s, 0).single())
        {
            Some(t) => Self {
                year: t.year(),
                month: t.month(),
                day: t.day(),
                hour: t.hour(),
                minute: t.minute(),
                second: t.second(),
            },
            None => Self::from_unix_utc(secs),
        }
    }
}

/// `ceibo-YYYY-MM-DD_HH-mm-ss.mp4`
pub fn recording_file_name(t: Timestamp) -> String {
    format!(
        "ceibo-{:04}-{:02}-{:02}_{:02}-{:02}-{:02}.mp4",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_name_is_zero_padded() {
        let t = Timestamp {
            year: 2026,
            month: 1,
            day: 2,
            hour: 3,
            minute: 4,
            second: 5,
        };
        assert_eq!(recording_file_name(t), "ceibo-2026-01-02_03-04-05.mp4");
    }

    #[test]
    fn unix_epoch_converts() {
        let t = Timestamp::from_unix_utc(0);
        assert_eq!(recording_file_name(t), "ceibo-1970-01-01_00-00-00.mp4");
    }

    #[test]
    fn known_instants_convert() {
        // 2000-02-29 12:34:56 UTC y 2026-11-28 23:59:59 UTC
        assert_eq!(
            recording_file_name(Timestamp::from_unix_utc(951_827_696)),
            "ceibo-2000-02-29_12-34-56.mp4"
        );
        assert_eq!(
            recording_file_name(Timestamp::from_unix_utc(1_795_910_399)),
            "ceibo-2026-11-28_23-59-59.mp4"
        );
    }

    #[test]
    fn now_local_is_a_valid_civil_time() {
        let t = Timestamp::now_local();
        assert!(t.year >= 2024);
        assert!((1..=12).contains(&t.month) && (1..=31).contains(&t.day));
        assert!(t.hour < 24 && t.minute < 60 && t.second < 61);
    }

    #[test]
    fn recordings_dir_ends_with_grabaciones() {
        assert!(recordings_dir().ends_with("Grabaciones"));
    }
}
