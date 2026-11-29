//! Formatos de texto puros (cronómetro y tamaños).

/// `mm:ss`; los minutos siguen contando pasada la hora (65 min → `65:00`).
pub fn format_elapsed(secs: u64) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

/// Tamaño legible en unidades decimales (como Finder y los avisos de la app Mac).
pub fn format_size(bytes: u64) -> String {
    if bytes < 1_000 {
        return format!("{bytes} B");
    }
    let b = bytes as f64;
    let kb = (b / 1e3).round();
    if kb < 1_000.0 {
        return format!("{kb:.0} KB");
    }
    let mb = (b / 1e6).round();
    if mb < 1_000.0 {
        return format!("{mb:.0} MB");
    }
    format!("{:.1} GB", b / 1e9)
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

    #[test]
    fn sizes_promote_at_unit_boundaries() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1_000), "1 KB");
        assert_eq!(format_size(999_499), "999 KB");
        assert_eq!(format_size(999_500), "1 MB");
        assert_eq!(format_size(999_999), "1 MB");
        assert_eq!(format_size(1_000_000), "1 MB");
        assert_eq!(format_size(999_499_999), "999 MB");
        assert_eq!(format_size(999_500_000), "1.0 GB");
        assert_eq!(format_size(1_000_000_000), "1.0 GB");
    }
}
