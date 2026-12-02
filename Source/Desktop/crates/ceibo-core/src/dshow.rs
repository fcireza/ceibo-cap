//! Micrófono por defecto en Windows: el primer dispositivo de audio DirectShow que lista ffmpeg.
//! El parser es puro (se prueba con texto de ejemplo); solo `list_output` llama a ffmpeg.

/// Argumentos para que ffmpeg liste los dispositivos dshow (escribe la lista en stderr y sale con error).
pub const LIST_ARGS: [&str; 6] = ["-list_devices", "true", "-f", "dshow", "-i", "dummy"];

/// Nombres de los dispositivos de audio de la salida de `ffmpeg -list_devices true -f dshow -i dummy`.
/// Entiende los dos formatos de ffmpeg: con secciones («DirectShow audio devices») y el nuevo, con
/// el tipo al final de cada línea («"Micrófono" (audio)»). Ignora las líneas «Alternative name».
pub fn parse_audio_devices(output: &str) -> Vec<String> {
    let mut in_audio_section = false;
    let mut devices = Vec::new();
    for line in output.lines() {
        let lower = line.to_lowercase();
        if lower.contains("directshow audio devices") {
            in_audio_section = true;
            continue;
        }
        if lower.contains("directshow video devices") {
            in_audio_section = false;
            continue;
        }
        if lower.contains("alternative name") {
            continue;
        }
        let Some(start) = line.find('"') else {
            continue;
        };
        let rest = &line[start + 1..];
        let Some(len) = rest.find('"') else {
            continue;
        };
        let name = &rest[..len];
        let tail = rest[len + 1..].to_lowercase();
        let is_audio = if tail.contains("(audio") {
            true
        } else if tail.contains("(video") || tail.contains("(none") {
            false
        } else {
            in_audio_section
        };
        if is_audio && !name.is_empty() {
            devices.push(name.to_string());
        }
    }
    devices
}

/// El micrófono a usar: `CEIBO_MIC_DEVICE` (si no está vacío) manda; si no, el primero de la lista.
/// `list_output` solo se llama cuando hace falta listar.
pub fn pick_mic_device(
    env_override: Option<&str>,
    list_output: impl FnOnce() -> String,
) -> Option<String> {
    if let Some(d) = env_override.filter(|d| !d.is_empty()) {
        return Some(d.to_string());
    }
    parse_audio_devices(&list_output()).into_iter().next()
}

/// Aviso cuando no hay micrófono: se graba sin él.
pub const NO_MIC_WARNING: &str = "No se encontró ningún micrófono (define CEIBO_MIC_DEVICE para elegir uno); se graba sin micrófono.";

/// Micrófono elegido para Windows y, si no hay ninguno, el aviso a mostrar (cada llamador lo muestra a su modo).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicChoice {
    pub device: Option<String>,
    pub warning: Option<&'static str>,
}

/// `CEIBO_MIC_DEVICE` manda; sin ella, el primer micrófono dshow de `list_output`; sin ninguno, aviso.
/// La usan la grabación headless y la app de bandeja.
pub fn choose_mic(env_override: Option<&str>, list_output: impl FnOnce() -> String) -> MicChoice {
    let device = pick_mic_device(env_override, list_output);
    let warning = device.is_none().then_some(NO_MIC_WARNING);
    MicChoice { device, warning }
}

/// Ejecuta ffmpeg para listar los dispositivos y devuelve su stderr (vacío si no se pudo lanzar).
pub fn list_output() -> String {
    let mut cmd = std::process::Command::new("ffmpeg");
    cmd.args(["-hide_banner"])
        .args(LIST_ARGS)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    match cmd.output() {
        Ok(o) => String::from_utf8_lossy(&o.stderr).into_owned(),
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECTIONS: &str = r#"[dshow @ 0000020] DirectShow video devices (some may be both video and audio devices)
[dshow @ 0000020]  "Integrated Camera"
[dshow @ 0000020]     Alternative name "@device_pnp_\\?\usb#vid_04f2"
[dshow @ 0000020] DirectShow audio devices
[dshow @ 0000020]  "Micrófono (Realtek Audio)"
[dshow @ 0000020]     Alternative name "@device_cm_{33D9A762}\wave_{1}"
[dshow @ 0000020]  "Headset (USB)"
[dshow @ 0000020]     Alternative name "@device_cm_{33D9A762}\wave_{2}"
dummy: Immediate exit requested
"#;

    const TYPED: &str = r#"[dshow @ 0000020] "Integrated Camera" (video)
[dshow @ 0000020]   Alternative name "@device_pnp_x"
[dshow @ 0000020] "Micrófono (Realtek Audio)" (audio)
[dshow @ 0000020]   Alternative name "@device_cm_x"
[dshow @ 0000020] "Capture card" (none)
dummy: Immediate exit requested
"#;

    #[test]
    fn parses_the_sectioned_format() {
        assert_eq!(
            parse_audio_devices(SECTIONS),
            vec!["Micrófono (Realtek Audio)", "Headset (USB)"]
        );
    }

    #[test]
    fn parses_the_typed_format() {
        assert_eq!(
            parse_audio_devices(TYPED),
            vec!["Micrófono (Realtek Audio)"]
        );
    }

    #[test]
    fn no_audio_devices_gives_an_empty_list() {
        assert!(parse_audio_devices("").is_empty());
        assert!(parse_audio_devices(
            "[dshow @ 1] DirectShow video devices\n[dshow @ 1]  \"Cam\"\n"
        )
        .is_empty());
    }

    #[test]
    fn env_override_wins_and_skips_listing() {
        let got = pick_mic_device(Some("Mi micro"), || panic!("no debe listar"));
        assert_eq!(got.as_deref(), Some("Mi micro"));
    }

    #[test]
    fn empty_override_falls_back_to_the_first_listed_device() {
        let got = pick_mic_device(Some(""), || SECTIONS.to_string());
        assert_eq!(got.as_deref(), Some("Micrófono (Realtek Audio)"));
        assert_eq!(pick_mic_device(None, || SECTIONS.to_string()), got);
    }

    #[test]
    fn no_device_and_no_override_is_none() {
        assert_eq!(pick_mic_device(None, String::new), None);
    }

    #[test]
    fn choose_mic_override_wins_without_listing() {
        let got = choose_mic(Some("Mi micro"), || panic!("no debe listar"));
        assert_eq!(got.device.as_deref(), Some("Mi micro"));
        assert_eq!(got.warning, None);
    }

    #[test]
    fn choose_mic_takes_the_first_device_when_env_is_empty_or_unset() {
        for env in [None, Some("")] {
            let got = choose_mic(env, || SECTIONS.to_string());
            assert_eq!(got.device.as_deref(), Some("Micrófono (Realtek Audio)"));
            assert_eq!(got.warning, None);
        }
    }

    #[test]
    fn choose_mic_without_devices_records_without_mic_and_warns() {
        let got = choose_mic(None, String::new);
        assert_eq!(got.device, None);
        assert_eq!(got.warning, Some(NO_MIC_WARNING));
    }

    #[test]
    fn no_mic_warning_wording_is_pinned() {
        assert_eq!(
            NO_MIC_WARNING,
            "No se encontró ningún micrófono (define CEIBO_MIC_DEVICE para elegir uno); se graba sin micrófono."
        );
    }
}
