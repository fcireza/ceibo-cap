//! Modelo puro del menú de la bandeja (el orden y los textos se prueban aquí;
//! `tray.rs` lo convierte en un menú real de Tauri).

use crate::format::format_elapsed;
use ceibo_core::settings::{Appearance, Settings};
use ceibo_core::windows::AppGroup;

pub const ID_RECORD_SCREEN: &str = "record_screen";
pub const ID_WINDOWS: &str = "windows";
pub const ID_WINDOW_PREFIX: &str = "window:";
pub const ID_APP_PREFIX: &str = "app:";
/// «Todas las ventanas» de una app (Linux y Windows): `all:<app>`.
pub const ID_ALL_PREFIX: &str = "all:";
/// `last_target` de «Todas las ventanas»: `app:<app>`.
pub const LAST_APP_PREFIX: &str = "app:";

/// ¿Este sistema (`std::env::consts::OS`) ofrece «Todas las ventanas»? Linux (X11, `x11grab`) y
/// Windows (región del escritorio con `gdigrab`); en macOS no se muestra (allí la captura es por
/// ventana o por app con ScreenCaptureKit, fuera de este menú).
pub fn all_windows_on(os: &str) -> bool {
    matches!(os, "linux" | "windows")
}

/// `all_windows_on` para el sistema de esta compilación.
pub fn all_windows_supported() -> bool {
    all_windows_on(std::env::consts::OS)
}
pub const ID_NO_WINDOWS: &str = "no_windows";
pub const ID_SYSTEM_AUDIO: &str = "system_audio";
pub const ID_MIC: &str = "mic";
pub const ID_SETTINGS: &str = "settings";
pub const ID_OPEN_FOLDER: &str = "open_folder";
pub const ID_APPEARANCE: &str = "appearance";
pub const ID_APPEARANCE_PREFIX: &str = "appearance:";
pub const ID_UPDATE: &str = "update";
pub const ID_QUIT: &str = "quit";
pub const ID_STOP: &str = "stop";
pub const ID_SAVING: &str = "saving";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    Item {
        id: String,
        text: String,
        checked: Option<bool>,
        enabled: bool,
        /// Atajo guardado (forma canónica, «Ctrl+Alt+R») que se muestra a la derecha.
        shortcut: Option<String>,
    },
    Submenu {
        id: String,
        text: String,
        items: Vec<Entry>,
    },
    /// «Actualizar a X»: se dibuja con un punto naranja al lado.
    Update {
        id: String,
        text: String,
    },
    Separator,
}

fn item(id: &str, text: &str) -> Entry {
    Entry::Item {
        id: id.into(),
        text: text.into(),
        checked: None,
        enabled: true,
        shortcut: None,
    }
}

fn check(id: &str, text: &str, checked: bool) -> Entry {
    Entry::Item {
        id: id.into(),
        text: text.into(),
        checked: Some(checked),
        enabled: true,
        shortcut: None,
    }
}

fn with_shortcut(entry: Entry, saved: &str) -> Entry {
    match entry {
        Entry::Item {
            id,
            text,
            checked,
            enabled,
            ..
        } => Entry::Item {
            id,
            text,
            checked,
            enabled,
            shortcut: Some(saved.to_string()),
        },
        other => other,
    }
}

/// Atajo para mostrar en el menú: solo si el guardado es válido (forma canónica).
pub fn menu_shortcut(saved: &str) -> Option<String> {
    ceibo_core::shortcut::parse_shortcut(saved)
        .ok()
        .map(|s| s.to_string())
}

pub fn stop_label(elapsed_secs: u64) -> String {
    format!("Detener grabación  {}", format_elapsed(elapsed_secs))
}

pub fn tooltip(recording: Option<u64>) -> String {
    match recording {
        Some(secs) => format!("Ceibo Cap — Grabando {}", format_elapsed(secs)),
        None => "Ceibo Cap".into(),
    }
}

/// Valor guardado de cada modo de apariencia, en el orden del menú.
pub const APPEARANCES: [(Appearance, &str, &str); 3] = [
    (Appearance::Light, "light", "Claro"),
    (Appearance::Auto, "auto", "Auto"),
    (Appearance::Dark, "dark", "Oscuro"),
];

/// Submenú «Apariencia» con el modo actual marcado.
fn appearance_menu(current: Appearance) -> Entry {
    Entry::Submenu {
        id: ID_APPEARANCE.into(),
        text: "Apariencia".into(),
        items: APPEARANCES
            .iter()
            .map(|(a, key, label)| {
                check(
                    &format!("{ID_APPEARANCE_PREFIX}{key}"),
                    label,
                    *a == current,
                )
            })
            .collect(),
    }
}

/// Contenido de «Grabar una app»: cada app una vez; con una sola ventana es un ítem simple (se
/// graba directo) y con varias es un submenú con una entrada por ventana. ffmpeg no puede grabar
/// una app entera en Windows ni en Linux: con `all_windows` (los dos) la primera entrada del
/// submenú graba el área que cubre todas las ventanas de la app y, si no, solo la ventana elegida.
/// Con la lista vacía, una sola línea deshabilitada con `empty` (ver
/// `ceibo_core::requirements::empty_window_list_text`).
fn app_entries(
    settings: &Settings,
    apps: &[AppGroup],
    all_windows: bool,
    empty: &str,
) -> Vec<Entry> {
    if apps.is_empty() {
        return vec![Entry::Item {
            id: ID_NO_WINDOWS.into(),
            text: empty.into(),
            checked: None,
            enabled: false,
            shortcut: None,
        }];
    }
    let window = |id: &str, text: &str| {
        check(
            &format!("{ID_WINDOW_PREFIX}{id}"),
            text,
            settings.last_target == id,
        )
    };
    apps.iter()
        .filter_map(|app| match app.windows.as_slice() {
            [] => None,
            [only] => Some(window(&only.id, &app.app)),
            _ => {
                let all = all_windows.then(|| {
                    check(
                        &format!("{ID_ALL_PREFIX}{}", app.app),
                        ALL_WINDOWS_TEXT,
                        settings.last_target == format!("{LAST_APP_PREFIX}{}", app.app),
                    )
                });
                let items = all
                    .into_iter()
                    .chain(app.windows.iter().map(|w| window(&w.id, &w.title)))
                    .collect();
                Some(Entry::Submenu {
                    id: format!("{ID_APP_PREFIX}{}", app.app),
                    text: app.app.clone(),
                    items,
                })
            }
        })
        .collect()
}

/// Menú en reposo, en el orden exacto del diseño.
/// `update` es la versión nueva disponible, si se conoce: solo entonces aparece el ítem de actualizar.
/// (La bandeja usa `idle_entries_with_empty`; esta forma con la línea por defecto queda para las pruebas.)
#[cfg(test)]
pub fn idle_entries(settings: &Settings, apps: &[AppGroup], update: Option<&str>) -> Vec<Entry> {
    idle_entries_for(settings, apps, update, all_windows_supported())
}

/// Como `idle_entries`, con el texto de la lista vacía según los requisitos que faltan (diseño 04:
/// «Falta xprop (paquete x11-utils)» en Linux, «No se pudo listar ventanas» en Windows).
pub fn idle_entries_with_empty(
    settings: &Settings,
    apps: &[AppGroup],
    update: Option<&str>,
    empty: &str,
) -> Vec<Entry> {
    idle_entries_full(settings, apps, update, all_windows_supported(), empty)
}

pub const ALL_WINDOWS_TEXT: &str = "Todas las ventanas";

/// Como `idle_entries`, con «Todas las ventanas» explícito (las pruebas cubren ambos sistemas).
#[cfg(test)]
pub fn idle_entries_for(
    settings: &Settings,
    apps: &[AppGroup],
    update: Option<&str>,
    all_windows: bool,
) -> Vec<Entry> {
    idle_entries_full(
        settings,
        apps,
        update,
        all_windows,
        ceibo_core::requirements::NO_WINDOWS_TEXT,
    )
}

fn idle_entries_full(
    settings: &Settings,
    apps: &[AppGroup],
    update: Option<&str>,
    all_windows: bool,
    empty: &str,
) -> Vec<Entry> {
    let window_items = app_entries(settings, apps, all_windows, empty);
    let record = check(
        ID_RECORD_SCREEN,
        "Grabar pantalla completa",
        settings.last_target == "screen",
    );
    let record = match menu_shortcut(&settings.shortcut) {
        Some(sc) => with_shortcut(record, &sc),
        None => record,
    };
    let mut entries = vec![
        record,
        Entry::Submenu {
            id: ID_WINDOWS.into(),
            text: "Grabar una app".into(),
            items: window_items,
        },
        Entry::Separator,
        check(ID_SYSTEM_AUDIO, "Audio del sistema", settings.system_audio),
        check(ID_MIC, "Micrófono", settings.mic),
        Entry::Separator,
        item(ID_OPEN_FOLDER, "Abrir carpeta de grabaciones"),
        appearance_menu(settings.appearance),
        item(ID_SETTINGS, "Ajustes…"),
        Entry::Separator,
        item(ID_QUIT, "Salir"),
    ];
    if let Some(version) = update {
        // Va justo después de «Ajustes…», con un punto naranja (lo pone `tray.rs`).
        let at = entries
            .iter()
            .position(|e| matches!(e, Entry::Item { id, .. } if id == ID_SETTINGS))
            .map_or(entries.len(), |p| p + 1);
        entries.insert(
            at,
            Entry::Update {
                id: ID_UPDATE.into(),
                text: format!("Actualizar a {version}"),
            },
        );
    }
    entries
}

/// Menú mientras se graba: «Detener grabación» reemplaza los ítems de grabar.
pub fn recording_entries(elapsed_secs: u64, settings: &Settings) -> Vec<Entry> {
    let stop = item(ID_STOP, &stop_label(elapsed_secs));
    let stop = match menu_shortcut(&settings.shortcut) {
        Some(sc) => with_shortcut(stop, &sc),
        None => stop,
    };
    vec![
        stop,
        Entry::Separator,
        item(ID_OPEN_FOLDER, "Abrir carpeta de grabaciones"),
        appearance_menu(settings.appearance),
        item(ID_SETTINGS, "Ajustes…"),
        Entry::Separator,
        item(ID_QUIT, "Salir"),
    ]
}

/// Menú mientras ffmpeg termina de guardar: sin acciones de grabar ni detener.
pub fn stopping_entries() -> Vec<Entry> {
    vec![
        Entry::Item {
            id: ID_SAVING.into(),
            text: SAVING_TEXT.into(),
            checked: None,
            enabled: false,
            shortcut: None,
        },
        Entry::Separator,
        item(ID_QUIT, "Salir"),
    ]
}

pub const SAVING_TEXT: &str = "Guardando…";

pub fn stopping_tooltip() -> String {
    format!("Ceibo Cap — {SAVING_TEXT}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceibo_core::requirements::{missing, Os, Requirement, Session};
    use ceibo_core::windows::WindowEntry;

    #[test]
    fn stopping_menu_disables_saving_entry() {
        let e = stopping_entries();
        assert!(matches!(
            &e[0],
            Entry::Item { id, enabled: false, .. } if id == ID_SAVING
        ));
        assert_eq!(stopping_tooltip(), "Ceibo Cap — Guardando…");
    }

    fn texts(entries: &[Entry]) -> Vec<String> {
        entries
            .iter()
            .map(|e| match e {
                Entry::Item { text, .. }
                | Entry::Submenu { text, .. }
                | Entry::Update { text, .. } => text.clone(),
                Entry::Separator => "---".into(),
            })
            .collect()
    }

    #[test]
    fn idle_menu_has_exact_order_and_texts() {
        let e = idle_entries(&Settings::default(), &[], None);
        assert_eq!(
            texts(&e),
            [
                "Grabar pantalla completa",
                "Grabar una app",
                "---",
                "Audio del sistema",
                "Micrófono",
                "---",
                "Abrir carpeta de grabaciones",
                "Apariencia",
                "Ajustes…",
                "---",
                "Salir"
            ]
        );
    }

    #[test]
    fn recording_menu_replaces_record_items_and_keeps_the_rest() {
        let e = recording_entries(42, &Settings::default());
        assert_eq!(
            texts(&e),
            [
                "Detener grabación  00:42",
                "---",
                "Abrir carpeta de grabaciones",
                "Apariencia",
                "Ajustes…",
                "---",
                "Salir"
            ]
        );
    }

    #[test]
    fn check_items_follow_settings() {
        let s = Settings {
            system_audio: false,
            mic: true,
            last_target: "0x1".into(),
            ..Settings::default()
        };
        let e = idle_entries(&s, &[], None);
        let checked = |i: usize| match &e[i] {
            Entry::Item { checked, .. } => *checked,
            _ => None,
        };
        assert_eq!(checked(0), Some(false));
        assert_eq!(checked(3), Some(false));
        assert_eq!(checked(4), Some(true));
        let e = idle_entries(&Settings::default(), &[], None);
        assert!(matches!(
            &e[0],
            Entry::Item {
                checked: Some(true),
                ..
            }
        ));
    }

    #[test]
    fn empty_window_list_shows_one_disabled_item() {
        let e = idle_entries(&Settings::default(), &[], None);
        match &e[1] {
            Entry::Submenu { items, .. } => {
                assert_eq!(items.len(), 1);
                assert!(matches!(&items[0], Entry::Item { enabled: false, .. }));
            }
            other => panic!("inesperado: {other:?}"),
        }
    }

    /// La línea de la lista vacía según el estado de los requisitos (diseño 04).
    fn empty_line(os: Os, missing: &[Requirement]) -> Vec<Entry> {
        let empty = ceibo_core::requirements::empty_window_list_text(os, missing);
        windows_submenu(&idle_entries_with_empty(
            &Settings::default(),
            &[],
            None,
            empty,
        ))
    }

    fn disabled(text: &str) -> Vec<Entry> {
        vec![Entry::Item {
            id: ID_NO_WINDOWS.into(),
            text: text.into(),
            checked: None,
            enabled: false,
            shortcut: None,
        }]
    }

    #[test]
    fn empty_window_list_line_follows_the_missing_requirements() {
        let no_utils = missing(Os::Linux, Session::X11, |n| n != "xprop");
        let all_there = missing(Os::Linux, Session::X11, |_| true);
        assert_eq!(
            empty_line(Os::Linux, &no_utils),
            disabled("Falta xprop (paquete x11-utils)")
        );
        assert_eq!(
            empty_line(Os::Windows, &[]),
            disabled("No se pudo listar ventanas")
        );
        assert_eq!(
            empty_line(Os::Linux, &all_there),
            disabled("No hay ventanas disponibles")
        );
        // con ventanas la lista manda, falte lo que falte
        let apps = vec![app("Zoom", &[("0x1", "Zoom")])];
        let items = windows_submenu(&idle_entries_with_empty(
            &Settings::default(),
            &apps,
            None,
            "x",
        ));
        assert!(matches!(&items[0], Entry::Item { text, .. } if text == "Zoom"));
    }

    fn app(name: &str, windows: &[(&str, &str)]) -> AppGroup {
        AppGroup {
            app: name.into(),
            windows: windows
                .iter()
                .map(|(id, title)| WindowEntry {
                    id: (*id).into(),
                    title: (*title).into(),
                    geometry: None,
                })
                .collect(),
        }
    }

    fn windows_submenu(e: &[Entry]) -> Vec<Entry> {
        match &e[1] {
            Entry::Submenu { id, items, .. } if id == ID_WINDOWS => items.clone(),
            other => panic!("inesperado: {other:?}"),
        }
    }

    #[test]
    fn an_app_with_one_window_is_a_plain_entry_named_after_the_app() {
        let s = Settings {
            last_target: "0x2".into(),
            ..Settings::default()
        };
        let apps = [
            app("Firefox", &[("0x1", "Uno")]),
            app("XTerm", &[("0x2", "xterm")]),
        ];
        let items = windows_submenu(&idle_entries(&s, &apps, None));
        assert_eq!(
            items,
            [
                check("window:0x1", "Firefox", false),
                check("window:0x2", "XTerm", true),
            ]
        );
    }

    #[test]
    fn on_linux_and_windows_the_expanded_app_starts_with_all_windows() {
        let s = Settings {
            last_target: "app:Chrome".into(),
            ..Settings::default()
        };
        let apps = [
            app("Chrome", &[("0x1", "Correo"), ("0x3", "Mapa")]),
            app("XTerm", &[("0x2", "xterm")]),
        ];
        let items = windows_submenu(&idle_entries_for(&s, &apps, None, true));
        assert_eq!(
            items,
            [
                Entry::Submenu {
                    id: "app:Chrome".into(),
                    text: "Chrome".into(),
                    items: vec![
                        check("all:Chrome", "Todas las ventanas", true),
                        check("window:0x1", "Correo", false),
                        check("window:0x3", "Mapa", false),
                    ],
                },
                // una app con una sola ventana se graba directo, sin «Todas las ventanas»
                check("window:0x2", "XTerm", false),
            ]
        );
    }

    #[test]
    fn without_all_windows_support_the_menu_is_per_window_only() {
        let apps = [app("Chrome", &[("0x1", "Correo"), ("0x3", "Mapa")])];
        let items = windows_submenu(&idle_entries_for(&Settings::default(), &apps, None, false));
        let Entry::Submenu { items, .. } = &items[0] else {
            panic!("submenú esperado");
        };
        assert_eq!(items.len(), 2);
        assert!(!items.iter().any(
            |e| matches!(e, Entry::Item { id, text, .. } if id.starts_with("all:") || text == "Todas las ventanas")
        ));
        // la compilación actual sigue la regla: Linux y Windows
        assert_eq!(
            all_windows_supported(),
            cfg!(any(target_os = "linux", target_os = "windows"))
        );
    }

    #[test]
    fn all_windows_is_offered_on_linux_and_windows_but_not_macos() {
        assert!(all_windows_on("linux"));
        assert!(all_windows_on("windows"));
        assert!(!all_windows_on("macos"));
        assert!(!all_windows_on(""));
    }

    #[test]
    fn an_app_with_several_windows_expands_with_one_entry_per_window() {
        let s = Settings {
            last_target: "0x3".into(),
            ..Settings::default()
        };
        let apps = [app("Chrome", &[("0x1", "Correo"), ("0x3", "Mapa")])];
        let items = windows_submenu(&idle_entries_for(&s, &apps, None, false));
        assert_eq!(
            items,
            [Entry::Submenu {
                id: "app:Chrome".into(),
                text: "Chrome".into(),
                items: vec![
                    check("window:0x1", "Correo", false),
                    check("window:0x3", "Mapa", true),
                ],
            }]
        );
    }

    #[test]
    fn tooltip_shows_timer_only_while_recording() {
        assert_eq!(tooltip(None), "Ceibo Cap");
        assert_eq!(tooltip(Some(75)), "Ceibo Cap — Grabando 01:15");
    }

    #[test]
    fn appearance_submenu_marks_the_saved_mode_in_both_menus() {
        let s = Settings {
            appearance: Appearance::Dark,
            ..Settings::default()
        };
        for entries in [idle_entries(&s, &[], None), recording_entries(1, &s)] {
            let sub = entries
                .iter()
                .find_map(|e| match e {
                    Entry::Submenu { id, items, .. } if id == ID_APPEARANCE => Some(items.clone()),
                    _ => None,
                })
                .expect("submenu");
            let state: Vec<_> = sub
                .iter()
                .map(|e| match e {
                    Entry::Item {
                        id, text, checked, ..
                    } => (id.clone(), text.clone(), *checked),
                    _ => unreachable!(),
                })
                .collect();
            assert_eq!(
                state,
                [
                    (
                        "appearance:light".to_string(),
                        "Claro".to_string(),
                        Some(false)
                    ),
                    (
                        "appearance:auto".to_string(),
                        "Auto".to_string(),
                        Some(false)
                    ),
                    (
                        "appearance:dark".to_string(),
                        "Oscuro".to_string(),
                        Some(true)
                    ),
                ]
            );
        }
    }

    #[test]
    fn update_item_appears_only_with_a_new_version_and_never_while_recording() {
        let none = texts(&idle_entries(&Settings::default(), &[], None));
        assert!(!none.iter().any(|t| t.starts_with("Actualizar")));
        let some = texts(&idle_entries(&Settings::default(), &[], Some("0.2.0")));
        let settings = some.iter().position(|t| t == "Ajustes…").expect("ajustes");
        assert_eq!(some[settings + 1], "Actualizar a 0.2.0");
        assert!(!texts(&recording_entries(5, &Settings::default()))
            .iter()
            .any(|t| t.starts_with("Actualizar")));
    }

    fn shortcut_of(e: &Entry) -> Option<String> {
        match e {
            Entry::Item { shortcut, .. } => shortcut.clone(),
            _ => None,
        }
    }

    #[test]
    fn shortcut_is_on_exactly_record_and_stop() {
        let s = Settings {
            shortcut: "Ctrl+Alt+R".into(),
            ..Settings::default()
        };
        let idle = idle_entries(&s, &[], Some("1.0"));
        let recording = recording_entries(3, &s);
        for (name, entries, expected_id) in [
            ("idle", idle, ID_RECORD_SCREEN),
            ("recording", recording, ID_STOP),
        ] {
            let with: Vec<_> = entries
                .iter()
                .filter_map(|e| match e {
                    Entry::Item {
                        id,
                        shortcut: Some(sc),
                        ..
                    } => Some((id.clone(), sc.clone())),
                    _ => None,
                })
                .collect();
            assert_eq!(
                with,
                [(expected_id.to_string(), "Ctrl+Alt+R".to_string())],
                "{name}"
            );
        }
    }

    #[test]
    fn saved_shortcut_is_shown_canonical_and_invalid_is_hidden() {
        assert_eq!(
            menu_shortcut("shift+ctrl+k").as_deref(),
            Some("Ctrl+Shift+K")
        );
        assert_eq!(menu_shortcut("nonsense"), None);
        let s = Settings {
            shortcut: "R".into(),
            ..Settings::default()
        };
        assert!(idle_entries(&s, &[], None)
            .iter()
            .all(|e| shortcut_of(e).is_none()));
    }
}
