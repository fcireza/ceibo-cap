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

/// Destino resuelto para el último elegido y si hubo que cambiarlo.
#[derive(Debug, PartialEq)]
pub struct Resolved {
    pub target: Target,
    /// La ventana elegida ya no está: se graba la pantalla y hay que avisarlo.
    pub fell_back: bool,
}

/// Destino para el último elegido (`lastTarget`). Una ventana vale si sigue en la lista. Con la
/// lista todavía sin hacer (`listed == false`, p. ej. recién abierta la app) no se puede saber:
/// se confía en el id guardado y, si ya no existe, ffmpeg lo avisa al arrancar. Con la lista
/// hecha y la ventana ausente se vuelve a la pantalla y `fell_back` pide avisar al usuario.
pub fn resolve_target(last: &str, groups: &[AppGroup], listed: bool) -> Resolved {
    let ok = |target| Resolved {
        target,
        fell_back: false,
    };
    if last == "screen" || last.is_empty() {
        ok(Target::Screen)
    } else if !listed || contains(groups, last) {
        ok(Target::Window(last.to_string()))
    } else {
        Resolved {
            target: Target::Screen,
            fell_back: true,
        }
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
                geometry: None,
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
        let r = |last, g: &[AppGroup], listed| resolve_target(last, g, listed);
        let win = |id: &str| Resolved {
            target: Target::Window(id.into()),
            fell_back: false,
        };
        let screen = |fell_back| Resolved {
            target: Target::Screen,
            fell_back,
        };
        assert_eq!(r("screen", &groups(), true), screen(false));
        assert_eq!(r("0x1", &groups(), true), win("0x1"));
        // una ventana que ya no está vuelve a la pantalla y avisa
        assert_eq!(r("0x9", &groups(), true), screen(true));
        assert_eq!(r("0x1", &[], true), screen(true));
        // lista sin hacer todavía: se confía en el id guardado, sin cambiarlo en silencio
        assert_eq!(r("0x1", &[], false), win("0x1"));
        assert_eq!(r("screen", &[], false), screen(false));
    }
}
