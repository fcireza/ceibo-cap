//! «Cambiar…» de «Guardar en»: selector de carpetas nativo, sin dependencias nuevas.
//! Windows: `FolderBrowserDialog` por PowerShell (el mismo `powershell.exe` que usa la lista de
//! ventanas). Linux: `zenity` y, si no está, `kdialog`. Sin ninguno se avisa y la ventana ofrece
//! escribir la ruta a mano. Las decisiones son puras (probadas); abrir el diálogo solo se verifica
//! en máquinas reales.

use ceibo_core::paths::{expand_save_dir, resolve_save_dir, SaveDir};
use serde::Serialize;
use std::path::Path;
use std::process::{Command, Stdio};

/// Título de los diálogos (el mismo texto que el panel de macOS).
pub const PICKER_TITLE: &str = "Elegí dónde guardar las grabaciones";

/// Aviso cuando no hay selector de carpetas instalado.
pub const NO_PICKER_MESSAGE: &str =
    "No se encontró un selector de carpetas (zenity o kdialog): escribí la ruta de la carpeta.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerOs {
    Windows,
    Linux,
}

impl PickerOs {
    pub fn current() -> Option<Self> {
        if cfg!(target_os = "windows") {
            Some(Self::Windows)
        } else if cfg!(target_os = "linux") {
            Some(Self::Linux)
        } else {
            None
        }
    }
}

/// Un programa a probar, con sus argumentos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerCommand {
    pub program: &'static str,
    pub args: Vec<String>,
}

/// Script del diálogo de Windows. La carpeta inicial llega por la variable `CEIBO_PICK_START`
/// (nunca dentro del texto del script). Un formulario invisible `TopMost` hace de dueño para que
/// el diálogo no quede detrás de Ajustes. Sale con la ruta elegida o vacío si se cancela.
const WINDOWS_SCRIPT: &str = "Add-Type -AssemblyName System.Windows.Forms
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$owner = New-Object System.Windows.Forms.Form -Property @{ TopMost = $true; ShowInTaskbar = $false }
$d = New-Object System.Windows.Forms.FolderBrowserDialog
$d.Description = $env:CEIBO_PICK_TITLE
$d.ShowNewFolderButton = $true
if ($env:CEIBO_PICK_START) { $d.SelectedPath = $env:CEIBO_PICK_START }
if ($d.ShowDialog($owner) -eq [System.Windows.Forms.DialogResult]::OK) { [Console]::Out.Write($d.SelectedPath) }
$owner.Dispose()
";

/// `-EncodedCommand` de PowerShell: el script en UTF-16LE y Base64 (sin comillas ni archivos).
pub fn encode_powershell(script: &str) -> String {
    const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |acc, (i, b)| acc | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(char::from(B64[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// Los selectores a probar, en orden.
pub fn picker_commands(os: PickerOs, start: &Path) -> Vec<PickerCommand> {
    match os {
        PickerOs::Windows => vec![PickerCommand {
            program: "powershell.exe",
            args: [
                "-NoProfile",
                "-NonInteractive",
                "-STA",
                "-ExecutionPolicy",
                "Bypass",
                "-EncodedCommand",
            ]
            .iter()
            .map(|s| s.to_string())
            .chain([encode_powershell(WINDOWS_SCRIPT)])
            .collect(),
        }],
        PickerOs::Linux => {
            // zenity abre la carpeta dada si termina en «/».
            let start = format!("{}/", start.display().to_string().trim_end_matches('/'));
            vec![
                PickerCommand {
                    program: "zenity",
                    args: vec![
                        "--file-selection".into(),
                        "--directory".into(),
                        format!("--title={PICKER_TITLE}"),
                        format!("--filename={start}"),
                    ],
                },
                PickerCommand {
                    program: "kdialog",
                    args: vec![
                        "--getexistingdirectory".into(),
                        start,
                        "--title".into(),
                        PICKER_TITLE.into(),
                    ],
                },
            ]
        }
    }
}

/// Qué hacer con lo que devolvió un selector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Picked(String),
    Cancelled,
    /// Falló sin que el usuario decidiera (sin pantalla, error): se prueba el siguiente.
    TryNext,
}

/// zenity y kdialog salen con 0 y la ruta, o con 1 al cancelar; el script de Windows sale con 0
/// y la ruta, o con 0 y nada al cancelar.
pub fn interpret(os: PickerOs, code: Option<i32>, stdout: &str) -> Step {
    let path = stdout.trim_end_matches(['\r', '\n']);
    match (os, code) {
        (_, Some(0)) if !path.is_empty() => Step::Picked(path.to_string()),
        (PickerOs::Windows, Some(0)) => Step::Cancelled,
        (PickerOs::Linux, Some(1)) => Step::Cancelled,
        _ => Step::TryNext,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Picked(String),
    Cancelled,
    /// Ningún selector disponible.
    Unavailable,
}

/// Abre el selector del sistema y espera la respuesta (bloquea: llamar fuera del hilo de la UI).
pub fn pick(os: PickerOs, start: &Path) -> Outcome {
    for c in picker_commands(os, start) {
        let mut cmd = Command::new(c.program);
        cmd.args(&c.args)
            .env("CEIBO_PICK_START", start)
            .env("CEIBO_PICK_TITLE", PICKER_TITLE)
            .stdin(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: sin consola; el diálogo se ve igual
        }
        let Ok(out) = cmd.output() else {
            continue; // no está instalado
        };
        match interpret(os, out.status.code(), &String::from_utf8_lossy(&out.stdout)) {
            Step::Picked(p) => return Outcome::Picked(p),
            Step::Cancelled => return Outcome::Cancelled,
            Step::TryNext => {}
        }
    }
    Outcome::Unavailable
}

/// Respuesta de `pick_save_dir` a la ventana: `kind` es `picked`, `cancelled` o `unavailable`;
/// `path` es el nuevo valor de `saveDir` (vacío = carpeta por defecto); `notice`, el aviso a mostrar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PickResult {
    pub kind: &'static str,
    pub path: String,
    pub notice: Option<String>,
}

/// Lo elegido → nuevo borrador de `saveDir`. Una carpeta que no se puede usar vuelve a la por
/// defecto con el aviso de macOS; elegir la propia carpeta por defecto la guarda como vacío.
pub fn pick_result(
    outcome: Outcome,
    default_dir: &Path,
    probe: impl Fn(&Path) -> bool,
) -> PickResult {
    match outcome {
        Outcome::Picked(p) => {
            let SaveDir { dir, notice } = resolve_save_dir(&p, default_dir, probe);
            let path = if notice.is_some() || dir == default_dir {
                String::new()
            } else {
                dir.display().to_string()
            };
            PickResult {
                kind: "picked",
                path,
                notice,
            }
        }
        Outcome::Cancelled => PickResult {
            kind: "cancelled",
            path: String::new(),
            notice: None,
        },
        Outcome::Unavailable => PickResult {
            kind: "unavailable",
            path: String::new(),
            notice: Some(NO_PICKER_MESSAGE.into()),
        },
    }
}

/// Valida `saveDir` antes de guardar: vacío o una ruta completa (también `~/…`); devuelve el texto
/// sin espacios alrededor. Una ruta relativa no se guarda.
pub fn validate_save_dir(value: &str) -> Result<String, String> {
    let v = value.trim();
    if v.is_empty() || expand_save_dir(v, Some(Path::new("/"))).is_some() {
        Ok(v.to_string())
    } else {
        Err(format!(
            "«Guardar en» necesita una ruta completa (por ejemplo /home/vos/Videos o D:\\Videos), no «{v}»."
        ))
    }
}

/// `saveDir` a guardar: si no cambió respecto de lo guardado (`stored`) se conserva tal cual, aunque
/// sea inválido (al grabar cae a la carpeta por defecto con el aviso); si cambió, se valida.
pub fn save_dir_to_store(incoming: &str, stored: &str) -> Result<String, String> {
    if incoming == stored {
        Ok(stored.to_string())
    } else {
        validate_save_dir(incoming)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn powershell_encoding_is_utf16le_base64() {
        assert_eq!(encode_powershell("dir"), "ZABpAHIA");
        assert_eq!(encode_powershell("a"), "YQA=");
        assert_eq!(encode_powershell(""), "");
        assert_eq!(encode_powershell("é"), "6QA=");
    }

    #[test]
    fn windows_runs_one_sta_powershell_with_the_encoded_script() {
        let c = picker_commands(PickerOs::Windows, Path::new(r"C:\Users\a\Videos"));
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].program, "powershell.exe");
        assert!(c[0].args.contains(&"-STA".to_string()));
        assert_eq!(c[0].args.last(), Some(&encode_powershell(WINDOWS_SCRIPT)));
        // La carpeta inicial nunca va dentro del script ni de los argumentos.
        assert!(!c[0].args.iter().any(|a| a.contains("Users")));
    }

    #[test]
    fn linux_tries_zenity_then_kdialog_in_the_start_folder() {
        let c = picker_commands(PickerOs::Linux, Path::new("/home/a/Videos/Grabaciones/"));
        let programs: Vec<_> = c.iter().map(|c| c.program).collect();
        assert_eq!(programs, ["zenity", "kdialog"]);
        assert_eq!(
            c[0].args,
            [
                "--file-selection",
                "--directory",
                "--title=Elegí dónde guardar las grabaciones",
                "--filename=/home/a/Videos/Grabaciones/",
            ]
        );
        assert_eq!(
            c[1].args,
            [
                "--getexistingdirectory",
                "/home/a/Videos/Grabaciones/",
                "--title",
                "Elegí dónde guardar las grabaciones",
            ]
        );
    }

    #[test]
    fn exit_codes_mean_picked_cancelled_or_try_the_next() {
        let l = PickerOs::Linux;
        let w = PickerOs::Windows;
        assert_eq!(
            interpret(l, Some(0), "/media/a b\n"),
            Step::Picked("/media/a b".into())
        );
        assert_eq!(interpret(l, Some(1), ""), Step::Cancelled);
        assert_eq!(interpret(l, Some(5), ""), Step::TryNext);
        assert_eq!(interpret(l, None, ""), Step::TryNext);
        assert_eq!(interpret(l, Some(0), "\n"), Step::TryNext);
        assert_eq!(
            interpret(w, Some(0), "D:\\Videos\r\n"),
            Step::Picked("D:\\Videos".into())
        );
        assert_eq!(interpret(w, Some(0), ""), Step::Cancelled);
        assert_eq!(interpret(w, Some(1), ""), Step::TryNext);
    }

    const DEF: &str = "/home/a/Videos/Grabaciones";

    #[test]
    fn a_picked_folder_becomes_the_draft() {
        let ok = |p: &Path| p == Path::new("/media/a/Videos");
        assert_eq!(
            pick_result(
                Outcome::Picked("/media/a/Videos/".into()),
                Path::new(DEF),
                ok
            ),
            PickResult {
                kind: "picked",
                path: "/media/a/Videos".into(),
                notice: None
            }
        );
    }

    #[test]
    fn an_unusable_pick_falls_back_to_the_default_with_the_notice() {
        assert_eq!(
            pick_result(Outcome::Picked("/media/usb".into()), Path::new(DEF), |_| {
                false
            }),
            PickResult {
                kind: "picked",
                path: String::new(),
                notice: Some(
                    "La carpeta elegida no está disponible; se usa /home/a/Videos/Grabaciones."
                        .into()
                )
            }
        );
    }

    #[test]
    fn picking_the_default_folder_stores_empty() {
        assert_eq!(
            pick_result(Outcome::Picked(DEF.into()), Path::new(DEF), |_| true).path,
            ""
        );
    }

    #[test]
    fn cancel_and_no_picker() {
        let r = pick_result(Outcome::Cancelled, Path::new(DEF), |_| true);
        assert_eq!((r.kind, r.notice), ("cancelled", None));
        let r = pick_result(Outcome::Unavailable, Path::new(DEF), |_| true);
        assert_eq!(r.kind, "unavailable");
        assert_eq!(r.notice.as_deref(), Some(NO_PICKER_MESSAGE));
    }

    #[test]
    fn an_unchanged_invalid_save_dir_never_blocks_saving() {
        // Otro ajuste cambia y el `saveDir` guardado (relativo, editado a mano) queda intacto.
        assert_eq!(
            save_dir_to_store("Videos", "Videos").as_deref(),
            Ok("Videos")
        );
        assert_eq!(save_dir_to_store(" a/b ", " a/b ").as_deref(), Ok(" a/b "));
    }

    #[test]
    fn a_changed_save_dir_is_validated() {
        assert!(matches!(
            save_dir_to_store("Videos", "/media/a"),
            Err(e) if e.starts_with("«Guardar en» necesita una ruta completa")
        ));
        assert!(save_dir_to_store("otra", "Videos").is_err());
        assert_eq!(
            save_dir_to_store("/media/b/", "Videos").as_deref(),
            Ok("/media/b/")
        );
        assert_eq!(
            save_dir_to_store(" D:\\Videos ", "").as_deref(),
            Ok("D:\\Videos")
        );
        assert_eq!(save_dir_to_store("", "/media/a").as_deref(), Ok(""));
    }

    #[test]
    fn save_dir_must_be_empty_or_a_full_path() {
        for ok in ["", "  ", "/media/a", "~/Videos", "D:\\Videos", " /x/ "] {
            assert!(validate_save_dir(ok).is_ok(), "{ok}");
        }
        assert_eq!(validate_save_dir(" /x/ ").as_deref(), Ok("/x/"));
        for bad in ["Videos", "./a", "C:a"] {
            assert_eq!(
                validate_save_dir(bad),
                Err(format!(
                    "«Guardar en» necesita una ruta completa (por ejemplo /home/vos/Videos o D:\\Videos), no «{bad}»."
                ))
            );
        }
    }
}
