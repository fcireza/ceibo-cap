//! Formatos de texto puros (cronómetro y tamaños).

/// `mm:ss`; los minutos siguen contando pasada la hora (65 min → `65:00`).
pub fn format_elapsed(secs: u64) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

/// Tamaño legible en unidades decimales (como Finder y los avisos de la app Mac).
pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1_000.0;
    let b = bytes as f64;
    if b >= KB * KB * KB {
        format!("{:.1} GB", b / (KB * KB * KB))
    } else if b >= KB * KB {
        format!("{:.0} MB", b / (KB * KB))
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_is_mm_ss() {
        assert_eq!(format_elapsed(0), "00:00");
        assert_eq!(format_elapsed(42), "00:42");
        assert_eq!(format_elapsed(754), "12:34");
        assert_eq!(format_elapsed(3_900), "65:00");
    }

    #[test]
    fn sizes_use_decimal_units() {
        assert_eq!(format_size(999), "999 B");
        assert_eq!(format_size(1_500), "2 KB");
        assert_eq!(format_size(48_000_000), "48 MB");
        assert_eq!(format_size(5_000_000_000), "5.0 GB");
        assert_eq!(format_size(1_250_000_000), "1.2 GB");
    }
}
