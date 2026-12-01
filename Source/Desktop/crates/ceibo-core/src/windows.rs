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

/// Rectángulo en píxeles de pantalla (`x`, `y` pueden ser negativos en ventanas fuera de pantalla).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    /// `x,y,w,h` (lo que recibe `record --app-area`); ancho y alto deben ser positivos.
    pub fn parse(text: &str) -> Option<Rect> {
        let mut it = text.split(',').map(str::trim);
        let x = it.next()?.parse().ok()?;
        let y = it.next()?.parse().ok()?;
        let width: u32 = it.next()?.parse().ok()?;
        let height: u32 = it.next()?.parse().ok()?;
        (it.next().is_none() && width > 0 && height > 0).then_some(Rect {
            x,
            y,
            width,
            height,
        })
    }
}

/// Área de pantalla que cubre todos los rectángulos, recortada a la pantalla `screen` (ancho, alto)
/// y con ancho y alto pares (libx264 con yuv420p los exige). `None` si no hay rectángulos, si la
/// pantalla no tiene tamaño o si nada cae dentro de ella.
pub fn bounding_area(rects: &[Rect], screen: (u32, u32)) -> Option<Rect> {
    let (sw, sh) = (i64::from(screen.0), i64::from(screen.1));
    let first = rects.first()?;
    let mut b = (
        i64::from(first.x),
        i64::from(first.y),
        i64::from(first.x) + i64::from(first.width),
        i64::from(first.y) + i64::from(first.height),
    );
    for r in &rects[1..] {
        b.0 = b.0.min(i64::from(r.x));
        b.1 = b.1.min(i64::from(r.y));
        b.2 = b.2.max(i64::from(r.x) + i64::from(r.width));
        b.3 = b.3.max(i64::from(r.y) + i64::from(r.height));
    }
    let (x0, y0, x1, y1) = (b.0.max(0), b.1.max(0), b.2.min(sw), b.3.min(sh));
    // Par hacia abajo; mínimo 2 píxeles.
    let (w, h) = ((x1 - x0) & !1, (y1 - y0) & !1);
    if w < 2 || h < 2 {
        return None;
    }
    Some(Rect {
        x: x0 as i32,
        y: y0 as i32,
        width: w as u32,
        height: h as u32,
    })
}

/// Una ventana del sistema. `id`: Linux, id X11 (`0x1a00003`); Windows, HWND (`0x000A0B2C`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowInfo {
    pub id: String,
    pub app: String,
    pub title: String,
    /// Posición y tamaño si se conocen y la ventana está visible (Linux, `xwininfo`).
    pub geometry: Option<Rect>,
}

/// Una ventana dentro de su app (lo que se serializa).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WindowEntry {
    pub id: String,
    pub title: String,
    /// Campos nuevos `x`, `y`, `width`, `height` (solo si se conocen; el contrato anterior no cambia).
    #[serde(flatten)]
    pub geometry: Option<Rect>,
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
                geometry: w.geometry,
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
                geometry: None,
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

fn xwininfo(args: &[&str]) -> Option<String> {
    let mut cmd = Command::new("xwininfo");
    cmd.args(args);
    cmd.envs([("LC_ALL", "C.UTF-8"), ("LANG", "C.UTF-8")]);
    run_capture(cmd, TOOL_TIMEOUT)
}

/// Tamaño de la pantalla X11 (ventana raíz) o `None` si no se puede leer.
pub fn x11_screen_size() -> Option<(u32, u32)> {
    let r = parse_xwininfo_raw(&xwininfo(&["-root"])?)?;
    Some((r.width, r.height))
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
            let mut info = parse_xprop_window(id, &props)?;
            info.geometry = xwininfo(&["-id", id]).and_then(|t| parse_xwininfo(&t));
            Some(info)
        })
        .collect()
}

fn xwininfo_number(text: &str, label: &str) -> Option<i64> {
    text.lines()
        .find_map(|l| l.trim().strip_prefix(label))
        .and_then(|v| v.trim().parse().ok())
}

/// Geometría absoluta de `xwininfo -id ID` sin mirar si está visible.
fn parse_xwininfo_raw(text: &str) -> Option<Rect> {
    let x = xwininfo_number(text, "Absolute upper-left X:")?;
    let y = xwininfo_number(text, "Absolute upper-left Y:")?;
    let w = xwininfo_number(text, "Width:")?;
    let h = xwininfo_number(text, "Height:")?;
    if w <= 0 || h <= 0 {
        return None;
    }
    Some(Rect {
        x: i32::try_from(x).ok()?,
        y: i32::try_from(y).ok()?,
        width: u32::try_from(w).ok()?,
        height: u32::try_from(h).ok()?,
    })
}

/// Geometría de una ventana a partir de `xwininfo -id ID`; `None` si no está visible
/// (`Map State` distinto de `IsViewable`, p. ej. minimizada) o falta algún dato.
pub fn parse_xwininfo(text: &str) -> Option<Rect> {
    let viewable = text.lines().any(|l| {
        l.trim()
            .strip_prefix("Map State:")
            .is_some_and(|s| s.trim() == "IsViewable")
    });
    if viewable {
        parse_xwininfo_raw(text)
    } else {
        None
    }
}

/// Rectángulos de las ventanas visibles de la app `app` (sin distinguir mayúsculas).
pub fn app_rects(groups: &[AppGroup], app: &str) -> Vec<Rect> {
    groups
        .iter()
        .filter(|g| g.app.eq_ignore_ascii_case(app))
        .flat_map(|g| g.windows.iter().filter_map(|w| w.geometry))
        .collect()
}

/// Área que cubre las ventanas visibles de `app`, recortada a la pantalla (ver `bounding_area`).
pub fn app_area(groups: &[AppGroup], app: &str, screen: (u32, u32)) -> Option<Rect> {
    bounding_area(&app_rects(groups, app), screen)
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
            "_NET_WM_WINDOW_TYPE" if SKIPPED_TYPES.iter().any(|t| rest.contains(t)) => return None,
            _ => {}
        }
    }
    let title = net_name.filter(|t| !t.trim().is_empty()).or(name)?;
    Some(WindowInfo {
        id: id.to_string(),
        app: class?,
        title,
        geometry: None,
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
            geometry: None,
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

    fn r(x: i32, y: i32, width: u32, height: u32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn bounding_area_empty_and_single() {
        assert_eq!(bounding_area(&[], (1920, 1080)), None);
        assert_eq!(
            bounding_area(&[r(100, 50, 800, 600)], (1920, 1080)),
            Some(r(100, 50, 800, 600))
        );
    }

    #[test]
    fn bounding_area_overlapping_and_apart() {
        assert_eq!(
            bounding_area(&[r(0, 0, 400, 300), r(200, 100, 400, 400)], (1920, 1080)),
            Some(r(0, 0, 600, 500))
        );
        assert_eq!(
            bounding_area(
                &[r(100, 100, 200, 200), r(1000, 700, 200, 200)],
                (1920, 1080)
            ),
            Some(r(100, 100, 1100, 800))
        );
    }

    #[test]
    fn bounding_area_clamps_offscreen_parts() {
        assert_eq!(
            bounding_area(
                &[r(-100, -50, 500, 400), r(1800, 1000, 400, 400)],
                (1920, 1080)
            ),
            Some(r(0, 0, 1920, 1080))
        );
        // Totalmente fuera: nada que grabar.
        assert_eq!(bounding_area(&[r(2000, 0, 300, 300)], (1920, 1080)), None);
        assert_eq!(bounding_area(&[r(-500, 0, 300, 300)], (1920, 1080)), None);
        assert_eq!(bounding_area(&[r(0, 0, 10, 10)], (0, 0)), None);
    }

    #[test]
    fn bounding_area_sizes_are_even() {
        assert_eq!(
            bounding_area(&[r(11, 21, 801, 601)], (1920, 1080)),
            Some(r(11, 21, 800, 600))
        );
        assert_eq!(
            bounding_area(&[r(0, 0, 1919, 1079)], (1921, 1081)),
            Some(r(0, 0, 1918, 1078))
        );
        assert_eq!(bounding_area(&[r(0, 0, 1, 500)], (1920, 1080)), None);
    }

    #[test]
    fn rect_parse() {
        assert_eq!(Rect::parse("10,20,300,400"), Some(r(10, 20, 300, 400)));
        assert_eq!(Rect::parse("-5, 0, 2, 2"), Some(r(-5, 0, 2, 2)));
        for bad in ["", "1,2,3", "1,2,3,4,5", "1,2,0,4", "1,2,3,-4", "a,b,c,d"] {
            assert_eq!(Rect::parse(bad), None, "{bad:?}");
        }
    }

    const XWININFO: &str = "\nxwininfo: Window id: 0x1a00003 \"Inicio\"\n\n  Absolute upper-left X:  -10\n  Absolute upper-left Y:  50\n  Relative upper-left X:  0\n  Relative upper-left Y:  0\n  Width: 800\n  Height: 600\n  Depth: 24\n  Map State: IsViewable\n";

    #[test]
    fn xwininfo_geometry_only_when_viewable() {
        assert_eq!(parse_xwininfo(XWININFO), Some(r(-10, 50, 800, 600)));
        let hidden = XWININFO.replace("IsViewable", "IsUnMapped");
        assert_eq!(parse_xwininfo(&hidden), None);
        assert_eq!(parse_xwininfo(""), None);
        assert_eq!(parse_xwininfo("Map State: IsViewable\nWidth: 5\n"), None);
        assert_eq!(parse_xwininfo_raw(&hidden), Some(r(-10, 50, 800, 600)));
    }

    #[test]
    fn app_area_uses_only_the_apps_windows_with_geometry() {
        let mut a = w("1", "Chrome", "A");
        a.geometry = Some(r(0, 0, 400, 300));
        let mut b = w("2", "chrome", "B");
        b.geometry = Some(r(300, 200, 400, 300));
        let c = w("3", "Chrome", "sin geometría");
        let mut other = w("4", "XTerm", "t");
        other.geometry = Some(r(1000, 800, 100, 100));
        let g = group_windows(vec![a, b, c, other]);
        assert_eq!(
            app_area(&g, "chrome", (1920, 1080)),
            Some(r(0, 0, 700, 500))
        );
        assert_eq!(app_area(&g, "Nada", (1920, 1080)), None);
    }

    #[test]
    fn json_adds_geometry_fields_only_when_known() {
        let mut a = w("0x1", "A", "uno");
        a.geometry = Some(r(1, 2, 3, 4));
        let g = group_windows(vec![a, w("0x2", "A", "dos")]);
        let v: Value = serde_json::from_str(&grouped_json(&g)).expect("json");
        let ws = &v[0]["windows"];
        assert_eq!(ws[0]["x"], 1);
        assert_eq!(ws[0]["height"], 4);
        assert!(ws[1].get("x").is_none());
    }

    #[test]
    fn os_listing_never_panics() {
        // En este sistema puede devolver cualquier cosa, pero nunca entrar en pánico ni colgarse.
        let _ = list_grouped();
    }
}
