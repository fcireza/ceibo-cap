//! Reglas de avisos (espejo de Source/macOS/Sources/ceibo/Alerts.swift).

pub const LOW_DISK_THRESHOLD_BYTES: u64 = 10_000_000_000;

/// Avisa una vez por grabación cuando el espacio libre baja del umbral.
pub fn should_warn_low_disk(free_bytes: u64, threshold_bytes: u64, already_warned: bool) -> bool {
    !already_warned && free_bytes < threshold_bytes
}

/// Avisa una vez por grabación cuando el archivo llega al tamaño elegido (GB decimales).
pub fn should_warn_big_file(bytes: u64, limit_gb: u32, already_warned: bool) -> bool {
    !already_warned && bytes >= u64::from(limit_gb) * 1_000_000_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_disk_threshold_is_ten_decimal_gb() {
        assert_eq!(LOW_DISK_THRESHOLD_BYTES, 10_000_000_000);
    }

    #[test]
    fn contract_threshold_matches() {
        assert_eq!(
            crate::contract()["alerts"]["lowDiskBytes"],
            LOW_DISK_THRESHOLD_BYTES
        );
    }

    #[test]
    fn low_disk_warns_only_below_threshold_and_once() {
        let t = LOW_DISK_THRESHOLD_BYTES;
        assert!(should_warn_low_disk(t - 1, t, false));
        assert!(!should_warn_low_disk(t, t, false));
        assert!(!should_warn_low_disk(t + 1, t, false));
        assert!(!should_warn_low_disk(0, t, true));
    }

    #[test]
    fn big_file_warns_at_limit_and_once() {
        assert!(!should_warn_big_file(4_999_999_999, 5, false));
        assert!(should_warn_big_file(5_000_000_000, 5, false));
        assert!(should_warn_big_file(2_000_000_000, 2, false));
        assert!(should_warn_big_file(10_000_000_000, 10, false));
        assert!(!should_warn_big_file(10_000_000_000, 5, true));
    }
}
