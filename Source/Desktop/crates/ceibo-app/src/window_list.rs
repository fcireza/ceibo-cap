//! Caché de la lista de apps y ventanas del menú «Grabar una app» (Windows y Linux).
//! El listado real vive en `ceibo_core::windows`; aquí solo están el estado compartido y las
//! decisiones puras sobre cuándo volver a listar y qué destino sigue vigente.

use ceibo_core::record::Target;
use ceibo_core::windows::AppGroup;
use std::time::{Duration, Instant};

/// Separación mínima entre dos listados (el menú se reconstruye con cada clic).
pub const MIN_INTERVAL: Duration = Duration::from_secs(3);
/// Cada cuánto se vuelve a listar mientras la app está en reposo.
pub const IDLE_REFRESH_SECS: u64 = 10;

#[derive(Debug, Default)]
pub struct WindowCache {
    pub groups: Vec<AppGroup>,
    pub last_listed: Option<Instant>,
    pub in_flight: bool,
}

/// ¿Hay que lanzar un listado ahora? No si hay uno en curso o el último fue hace muy poco.
pub fn should_list(cache: &WindowCache, now: Instant, min_interval: Duration) -> bool {
    !cache.in_flight
        && cache
            .last_listed
            .is_none_or(|t| now.saturating_duration_since(t) >= min_interval)
}

/// ¿La ventana `id` está en la lista?
pub fn contains(groups: &[AppGroup], id: &str) -> bool {
    groups.iter().any(|g| g.windows.iter().any(|w| w.id == id))
}

/// Destino para el último elegido (`lastTarget`): la ventana solo si sigue en la lista; si no
/// (cerrada, o todavía sin listar) vuelve a la pantalla.
pub fn resolve_target(last: &str, groups: &[AppGroup]) -> Target {
    if last != "screen" && contains(groups, last) {
        Target::Window(last.to_string())
    } else {
        Target::Screen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceibo_core::windows::WindowEntry;

    fn groups() -> Vec<AppGroup> {
        vec![AppGroup {
            app: "Firefox".into(),
            windows: vec![WindowEntry {
                id: "0x1".into(),
                title: "Inicio".into(),
            }],
        }]
    }

    #[test]
    fn listing_waits_for_the_interval_and_for_the_one_in_flight() {
        let now = Instant::now();
        let mut c = WindowCache::default();
        assert!(should_list(&c, now, MIN_INTERVAL), "nunca listó");
        c.last_listed = Some(now);
        assert!(!should_list(&c, now, MIN_INTERVAL));
        assert!(should_list(&c, now + MIN_INTERVAL, MIN_INTERVAL));
        c.in_flight = true;
        assert!(!should_list(&c, now + MIN_INTERVAL * 10, MIN_INTERVAL));
    }

    #[test]
    fn last_target_falls_back_to_the_screen_when_the_window_is_gone() {
        assert_eq!(resolve_target("screen", &groups()), Target::Screen);
        assert_eq!(
            resolve_target("0x1", &groups()),
            Target::Window("0x1".into())
        );
        assert_eq!(resolve_target("0x9", &groups()), Target::Screen);
        assert_eq!(resolve_target("0x1", &[]), Target::Screen);
    }
}
