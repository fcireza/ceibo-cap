//! Lista de apps y ventanas grabables en Windows y Linux (X11).
//!
//! - Modelo y agrupación puros (`WindowInfo`, `group_windows`): cada app una vez, ordenadas sin
//!   distinguir mayúsculas; las ventanas sin título se omiten; como mucho `MAX_WINDOWS_PER_APP`
//!   por app. Una app con una sola ventana es una entrada simple; con varias se expande en el menú.
//! - Los listados del sistema nunca entran en pánico ni se cuelgan: ante cualquier fallo (falta la
//!   herramienta, sesión Wayland, tiempo agotado) devuelven una lista vacía.
//!   - Windows: PowerShell con C# en línea (`EnumWindows`, P/Invoke) que imprime JSON. No añade
//!     dependencias y no necesita nada instalado (PowerShell viene con Windows).
//!   - Linux: `xprop` (paquete `x11-utils`, presente en casi todo escritorio X11): `_NET_CLIENT_LIST`
//!     de la raíz y, por ventana, `WM_CLASS`, `_NET_WM_NAME` y `WM_NAME`. No añade dependencias;
//!     sin `xprop` la lista queda vacía.
//! - Los parsers de cada sistema son puros y se prueban con textos de ejemplo.
//!
//! Forma del JSON de `ceibo-app windows --json` (ver `grouped_json`):
//! `[{"app": "Firefox", "windows": [{"id": "0x1a00003", "title": "Inicio"}]}]`

use serde::Serialize;
use serde_json::Value;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Tope de ventanas que se listan por app.
pub const MAX_WINDOWS_PER_APP: usize = 15;
/// Tiempo máximo que se espera a la herramienta del sistema.
const TOOL_TIMEOUT: Duration = Duration::from_secs(8);

/// Una ventana del sistema. `id`: Linux, id X11 (`0x1a00003`); Windows, HWND (`0x000A0B2C`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub id: String,
    pub app: String,
    pub title: String,
}

/// Una ventana dentro de su app (lo que se serializa).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WindowEntry {
    pub id: String,
    pub title: String,
}

/// Una app con sus ventanas, en el orden en que el sistema las entregó.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppGroup {
    pub app: String,
    pub windows: Vec<WindowEntry>,
}

/// Agrupa por app (sin distinguir mayúsculas; se conserva el primer nombre visto), ordena las apps
/// sin distinguir mayúsculas, omite títulos vacíos y apps sin nombre, y limita las ventanas por app.
pub fn group_windows(list: Vec<WindowInfo>) -> Vec<AppGroup> {
    let mut groups: Vec<(String, AppGroup)> = Vec::new();
    for w in list {
        let (app, title) = (w.app.trim(), w.title.trim());
        if app.is_empty() || title.is_empty() {
            continue;
        }
        let key = app.to_lowercase();
        let at = match groups.iter().position(|(k, _)| *k == key) {
            Some(i) => i,
            None => {
                groups.push((
                    key,
                    AppGroup {
                        app: app.to_string(),
                        windows: Vec::new(),
                    },
                ));
                groups.len() - 1
            }
        };
        let g = &mut groups[at].1;
        if g.windows.len() < MAX_WINDOWS_PER_APP && !g.windows.iter().any(|e| e.id == w.id) {
            g.windows.push(WindowEntry {
                id: w.id,
                title: title.to_string(),
            });
        }
    }
    groups.sort_by(|a, b| a.0.cmp(&b.0));
    groups.into_iter().map(|(_, g)| g).collect()
}

/// JSON de `ceibo-app windows --json`: arreglo de `{"app", "windows": [{"id", "title"}]}`, con
/// sangría de 2 espacios y salto de línea final.
pub fn grouped_json(groups: &[AppGroup]) -> String {
    let mut s = serde_json::to_string_pretty(groups).unwrap_or_else(|_| "[]".into());
    s.push('\n');
    s
}

/// Lista del sistema ya agrupada (vacía si no se puede listar).
pub fn list_grouped() -> Vec<AppGroup> {
    group_windows(list_windows())
}

/// Ventanas del sistema actual; vacía en otros sistemas o si falla la herramienta.
pub fn list_windows() -> Vec<WindowInfo> {
    // Gancho de pruebas (solo en compilaciones de depuración, igual que `record`): ejercita el
    // listado de Linux en otros sistemas Unix con un `xprop` falso.
    #[cfg(debug_assertions)]
    if std::env::var("CEIBO_TEST_OS").as_deref() == Ok("linux") {
        return list_x11();
    }
    if cfg!(target_os = "windows") {
        list_windows_os()
    } else if cfg!(target_os = "linux") {
        list_x11()
    } else {
        Vec::new()
    }
}

// ---------------------------------------------------------------- ejecución acotada

/// Ejecuta `cmd` y devuelve su stdout si termina bien dentro del plazo; si no, `None` (lo mata).
fn run_capture(mut cmd: Command, timeout: Duration) -> Option<String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn().ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = std::io::Read::read_to_end(&mut out, &mut buf);
        buf
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if start.elapsed() < timeout => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let bytes = reader.join().ok()?;
    status
        .filter(|s| s.success())
        .map(|_| String::from_utf8_lossy(&bytes).into_owned())
}

// ---------------------------------------------------------------- Windows

/// Script de PowerShell: enumera las ventanas de nivel superior visibles (con título, no ocultas
/// por DWM) y escribe un arreglo JSON `[{"id": "0x…", "app": proceso, "title": título}]` en UTF-8.
const WINDOWS_SCRIPT: &str = r#"$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
public static class CeiboWin {
  delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc p, IntPtr l);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern int GetWindowTextLength(IntPtr h);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int size);
  public static List<string[]> All() {
    var r = new List<string[]>();
    EnumWindows(delegate (IntPtr h, IntPtr l) {
      if (!IsWindowVisible(h)) return true;
      int cloaked; if (DwmGetWindowAttribute(h, 14, out cloaked, 4) == 0 && cloaked != 0) return true;
      int n = GetWindowTextLength(h); if (n <= 0) return true;
      var sb = new StringBuilder(n + 1); GetWindowText(h, sb, sb.Capacity);
      uint pid; GetWindowThreadProcessId(h, out pid);
      string app = "";
      try { app = Process.GetProcessById((int)pid).ProcessName; } catch { }
      r.Add(new string[] { "0x" + h.ToInt64().ToString("X8"), app, sb.ToString() });
      return true;
    }, IntPtr.Zero);
    return r;
  }
}
'@
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$rows = @([CeiboWin]::All() | ForEach-Object { [pscustomobject]@{ id = $_[0]; app = $_[1]; title = $_[2] } })
ConvertTo-Json -InputObject $rows -Compress
"#;

fn list_windows_os() -> Vec<WindowInfo> {
    // El script va a un archivo temporal propio (más fiable que pasarlo por la línea de comandos).
    let path = std::env::temp_dir().join(format!("ceibo-windows-{}.ps1", std::process::id()));
    if std::fs::write(&path, WINDOWS_SCRIPT).is_err() {
        return Vec::new();
    }
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
    ])
    .arg(&path);
    let out = run_capture(cmd, TOOL_TIMEOUT);
    let _ = std::fs::remove_file(&path);
    out.map(|t| parse_windows_json(&t)).unwrap_or_default()
}

/// Interpreta la salida del script de PowerShell. Acepta un arreglo o un solo objeto (así lo
/// imprime `ConvertTo-Json` en versiones antiguas), con o sin BOM; `id` como texto o como número.
/// Entradas mal formadas se omiten; texto que no es JSON da una lista vacía.
pub fn parse_windows_json(text: &str) -> Vec<WindowInfo> {
    let Ok(value) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}').trim())
    else {
        return Vec::new();
    };
    let items = match value {
        Value::Array(a) => a,
        obj @ Value::Object(_) => vec![obj],
        _ => return Vec::new(),
    };
    items
        .iter()
        .filter_map(|v| {
            let id = match v.get("id")? {
                Value::String(s) if !s.is_empty() => s.clone(),
                Value::Number(n) => format!("0x{:X}", n.as_u64()?),
                _ => return None,
            };
            Some(WindowInfo {
                id,
                app: v.get("app")?.as_str()?.to_string(),
                title: v.get("title")?.as_str()?.to_string(),
            })
        })
        .collect()
}

// ---------------------------------------------------------------- Linux (X11)

/// Sesión Wayland: no hay captura de ventanas con x11grab, así que no se lista nada.
pub fn is_wayland(session_type: Option<&str>, wayland_display: Option<&str>) -> bool {
    session_type.is_some_and(|t| t.eq_ignore_ascii_case("wayland"))
        || wayland_display.is_some_and(|d| !d.is_empty())
}

fn xprop(args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("xprop");
    // Texto UTF-8 sin escapes octales.
    cmd.args(args);
    cmd.envs([("LC_ALL", "C.UTF-8"), ("LANG", "C.UTF-8")]);
    run_capture(cmd, TOOL_TIMEOUT)
}

fn list_x11() -> Vec<WindowInfo> {
    let var = |k: &str| std::env::var(k).ok();
    if is_wayland(
        var("XDG_SESSION_TYPE").as_deref(),
        var("WAYLAND_DISPLAY").as_deref(),
    ) || var("DISPLAY").is_none_or(|d| d.is_empty())
    {
        return Vec::new();
    }
    let Some(root) = xprop(&["-root", "_NET_CLIENT_LIST"]) else {
        return Vec::new();
    };
    parse_client_list(&root)
        .iter()
        .filter_map(|id| {
            let props = xprop(&[
                "-id",
                id,
                "WM_CLASS",
                "_NET_WM_NAME",
                "WM_NAME",
                "_NET_WM_WINDOW_TYPE",
            ])?;
            parse_xprop_window(id, &props)
        })
        .collect()
}

/// Ids de `xprop -root _NET_CLIENT_LIST`: `… window id # 0x1a00003, 0x2200007`.
pub fn parse_client_list(text: &str) -> Vec<String> {
    let Some((_, ids)) = text.split_once('#') else {
        return Vec::new();
    };
    ids.split(',')
        .map(str::trim)
        .filter(|id| {
            id.strip_prefix("0x")
                .is_some_and(|h| !h.is_empty() && h.bytes().all(|b| b.is_ascii_hexdigit()))
        })
        .map(String::from)
        .collect()
}

/// Los textos entre comillas de `= "a", "b"` (con `\"` y `\\` escapados).
fn quoted_values(rest: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur: Option<String> = None;
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match (&mut cur, c) {
            (None, '"') => cur = Some(String::new()),
            (Some(s), '\\') => {
                if let Some(n) = chars.next() {
                    s.push(n);
                }
            }
            (Some(_), '"') => out.extend(cur.take()),
            (Some(s), c) => s.push(c),
            (None, _) => {}
        }
    }
    out
}

/// Tipos de ventana que no son ventanas de una app.
const SKIPPED_TYPES: [&str; 5] = [
    "_NET_WM_WINDOW_TYPE_DOCK",
    "_NET_WM_WINDOW_TYPE_DESKTOP",
    "_NET_WM_WINDOW_TYPE_NOTIFICATION",
    "_NET_WM_WINDOW_TYPE_TOOLTIP",
    "_NET_WM_WINDOW_TYPE_DND",
];

/// Una ventana a partir de `xprop -id ID WM_CLASS _NET_WM_NAME WM_NAME _NET_WM_WINDOW_TYPE`.
/// La app es la clase (segundo valor de `WM_CLASS`); el título prefiere `_NET_WM_NAME`.
/// `None` si falta la clase o el título, o es un dock/escritorio/notificación.
pub fn parse_xprop_window(id: &str, text: &str) -> Option<WindowInfo> {
    let (mut class, mut net_name, mut name) = (None, None, None);
    for line in text.lines() {
        let Some((key, rest)) = line.split_once('=') else {
            continue;
        };
        let key = key.split('(').next().unwrap_or("").trim();
        match key {
            "WM_CLASS" => class = quoted_values(rest).pop().filter(|c| !c.is_empty()),
            "_NET_WM_NAME" => net_name = quoted_values(rest).pop(),
            "WM_NAME" => name = quoted_values(rest).pop(),
            "_NET_WM_WINDOW_TYPE" => {
                if SKIPPED_TYPES.iter().any(|t| rest.contains(t)) {
                    return None;
                }
            }
            _ => {}
        }
    }
    let title = net_name.filter(|t| !t.trim().is_empty()).or(name)?;
    Some(WindowInfo {
        id: id.to_string(),
        app: class?,
        title,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(id: &str, app: &str, title: &str) -> WindowInfo {
        WindowInfo {
            id: id.into(),
            app: app.into(),
            title: title.into(),
        }
    }

    #[test]
    fn grouping_lists_each_app_once_sorted_case_insensitively() {
        let g = group_windows(vec![
            w("3", "chrome", "B"),
            w("1", "Firefox", "A"),
            w("2", "Chrome", "C"),
            w("4", "alacritty", "term"),
        ]);
        let apps: Vec<_> = g.iter().map(|a| a.app.as_str()).collect();
        assert_eq!(apps, ["alacritty", "chrome", "Firefox"]);
        let chrome: Vec<_> = g[1].windows.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(chrome, ["B", "C"]);
    }

    #[test]
    fn grouping_skips_empty_titles_and_nameless_apps_and_repeated_ids() {
        let g = group_windows(vec![
            w("1", "A", "  "),
            w("2", "", "x"),
            w("3", "B", "one"),
            w("3", "B", "one again"),
        ]);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].app, "B");
        assert_eq!(g[0].windows.len(), 1);
        assert_eq!(g[0].windows[0].title, "one");
        assert!(group_windows(vec![]).is_empty());
    }

    #[test]
    fn grouping_caps_the_windows_of_one_app() {
        let many = (0..40).map(|i| w(&i.to_string(), "App", &format!("t{i}")));
        let g = group_windows(many.collect());
        assert_eq!(g[0].windows.len(), MAX_WINDOWS_PER_APP);
        assert_eq!(g[0].windows[0].title, "t0");
    }

    #[test]
    fn json_shape_is_pinned() {
        let g = group_windows(vec![w("0x1", "A", "uno"), w("0x2", "A", "dos \"q\"")]);
        assert_eq!(
            grouped_json(&g),
            "[\n  {\n    \"app\": \"A\",\n    \"windows\": [\n      {\n        \"id\": \"0x1\",\n        \"title\": \"uno\"\n      },\n      {\n        \"id\": \"0x2\",\n        \"title\": \"dos \\\"q\\\"\"\n      }\n    ]\n  }\n]\n"
        );
        assert_eq!(grouped_json(&[]), "[]\n");
    }

    #[test]
    fn windows_json_array_single_object_bom_and_numbers() {
        let arr = "\u{feff}[{\"id\":\"0x000A0B2C\",\"app\":\"chrome\",\"title\":\"Inicio – Chrome\"},{\"id\":2748,\"app\":\"notepad\",\"title\":\"a.txt\"},{\"id\":\"\",\"app\":\"x\",\"title\":\"y\"},{\"app\":\"x\"}]\r\n";
        assert_eq!(
            parse_windows_json(arr),
            [
                w("0x000A0B2C", "chrome", "Inicio – Chrome"),
                w("0xABC", "notepad", "a.txt")
            ]
        );
        let one = "{\"id\":\"0x10\",\"app\":\"a\",\"title\":\"b\"}";
        assert_eq!(parse_windows_json(one), [w("0x10", "a", "b")]);
        for bad in ["", "[]", "null", "Error: algo", "12"] {
            assert!(parse_windows_json(bad).is_empty(), "{bad:?}");
        }
    }

    #[test]
    fn wayland_detection() {
        assert!(is_wayland(Some("wayland"), None));
        assert!(is_wayland(Some("Wayland"), None));
        assert!(is_wayland(None, Some("wayland-0")));
        assert!(!is_wayland(Some("x11"), None));
        assert!(!is_wayland(Some("x11"), Some("")));
        assert!(!is_wayland(None, None));
    }

    #[test]
    fn client_list_ids() {
        assert_eq!(
            parse_client_list("_NET_CLIENT_LIST(WINDOW): window id # 0x1a00003, 0x2200007, 0x0\n"),
            ["0x1a00003", "0x2200007", "0x0"]
        );
        assert!(parse_client_list("_NET_CLIENT_LIST:  not found.\n").is_empty());
        assert!(parse_client_list("").is_empty());
        assert_eq!(
            parse_client_list("x # 0x1, zz, 0xg, 12\n"),
            ["0x1"],
            "solo ids hexadecimales"
        );
    }

    #[test]
    fn xprop_window_with_utf8_title_and_class() {
        let t = "WM_CLASS(STRING) = \"navigator\", \"Firefox\"\n_NET_WM_NAME(UTF8_STRING) = \"Inicio — Mozilla \\\"Firefox\\\"\"\nWM_NAME(STRING) = \"viejo\"\n_NET_WM_WINDOW_TYPE(ATOM) = _NET_WM_WINDOW_TYPE_NORMAL\n";
        assert_eq!(
            parse_xprop_window("0x1a00003", t),
            Some(w("0x1a00003", "Firefox", "Inicio — Mozilla \"Firefox\""))
        );
    }

    #[test]
    fn xprop_window_falls_back_to_wm_name_and_rejects_incomplete_or_docks() {
        let t = "WM_CLASS(STRING) = \"xterm\", \"XTerm\"\n_NET_WM_NAME:  not found.\nWM_NAME(STRING) = \"xterm\"\n";
        assert_eq!(
            parse_xprop_window("0x5", t),
            Some(w("0x5", "XTerm", "xterm"))
        );
        assert_eq!(
            parse_xprop_window("0x5", "WM_CLASS:  not found.\nWM_NAME(STRING) = \"x\"\n"),
            None
        );
        assert_eq!(
            parse_xprop_window("0x5", "WM_CLASS(STRING) = \"a\", \"A\"\n"),
            None
        );
        let dock = "WM_CLASS(STRING) = \"gnome-panel\", \"Gnome-panel\"\nWM_NAME(STRING) = \"Panel\"\n_NET_WM_WINDOW_TYPE(ATOM) = _NET_WM_WINDOW_TYPE_DOCK\n";
        assert_eq!(parse_xprop_window("0x6", dock), None);
    }

    #[test]
    fn os_listing_never_panics() {
        // En este sistema puede devolver cualquier cosa, pero nunca entrar en pánico ni colgarse.
        let _ = list_grouped();
    }
}
