//! Constructor puro del comando ffmpeg (no lanza procesos).

use crate::quality::{output_size, VideoCodec};
use crate::settings::Settings;
use crate::windows::Rect;
use std::fmt;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetOs {
    Linux,
    Windows,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Screen,
    /// Linux: id de ventana X11 (`0x1a00003`). Windows: el HWND en hexadecimal (`0x000A0B2C`, lo
    /// que lista `windows.rs`) o, como alternativa, el título de la ventana.
    Window(String),
    /// Linux (X11) y Windows: el área de pantalla que cubre todas las ventanas de una app
    /// («Todas las ventanas»). Linux: `x11grab -video_size WxH -i :0.0+X,Y`; Windows: `gdigrab
    /// -offset_x X -offset_y Y -video_size WxH -i desktop` (X, Y pueden ser negativos con varios
    /// monitores). Ya recortada a la pantalla y con tamaño par (`windows::bounding_area`).
    AppArea(Rect),
}

/// Dónde lee ffmpeg el audio ya capturado: un puerto TCP local (Windows: loopback) o un socket
/// Unix (Linux: audio por app). El de Unix vive en un directorio `0700`, así que solo el mismo
/// usuario puede conectarse; ffmpeg no puede presentar una contraseña por TCP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioEndpoint {
    Tcp(u16),
    Unix(std::path::PathBuf),
}

/// Audio del sistema ya capturado por la app y servido por un socket local (Windows: loopback;
/// Linux: audio por app experimental, `app_audio`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemAudioInput {
    pub endpoint: AudioEndpoint,
    pub sample_rate: u32,
    pub channels: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordRequest {
    pub target: Target,
    pub settings: Settings,
    pub output: PathBuf,
    /// Tamaño de la pantalla, si se conoce, para calcular la escala exacta.
    pub screen_size: Option<(u32, u32)>,
    /// Solo Linux.
    pub display: String,
    /// Solo Windows: nombre del dispositivo dshow del micrófono.
    pub mic_device: Option<String>,
    /// Windows: el audio del sistema (loopback WASAPI) que ffmpeg lee por TCP; sin esto, grabar
    /// con audio del sistema avisa y sigue sin él. Linux: el flujo de una sola app (experimental,
    /// `app_audio`); sin esto, el monitor por defecto de siempre.
    pub system_audio_input: Option<SystemAudioInput>,
    /// Entrada de vídeo ya preparada por quien llama (rawvideo por stdin o TCP) que sustituye a la
    /// captura de pantalla o ventana propia del sistema; `None`: la de siempre (x11grab, gdigrab).
    /// Quién la rellena depende del sistema: Linux/Wayland (portal ScreenCast, rawvideo por stdin)
    /// la reemplaza solo con `Target::Screen`; Windows (Windows Graphics Capture, experimental) solo
    /// se respeta con `Target::Window`. En cualquier otro destino se ignora (x11grab, gdigrab).
    pub video_input: Option<Vec<String>>,
}

impl RecordRequest {
    pub fn new(target: Target, settings: Settings, output: PathBuf) -> Self {
        Self {
            target,
            settings,
            output,
            screen_size: None,
            display: ":0.0".into(),
            mic_device: None,
            system_audio_input: None,
            video_input: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordError {
    MicDeviceRequired,
    /// «Todas las ventanas» (grabar el área de una app) solo existe en Windows y Linux (X11); en
    /// macOS no (la app usa su propia captura por ventana).
    AppAreaUnsupported,
}

/// Aviso no fatal: la grabación sigue, pero con una limitación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordWarning {
    /// Windows: se graba sin el audio del sistema.
    SystemAudioUnavailable,
}

impl fmt::Display for RecordWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SystemAudioUnavailable => {
                f.write_str("No se pudo capturar el audio del sistema en Windows; se graba sin él.")
            }
        }
    }
}

/// Argumentos de ffmpeg más los avisos que el llamador debe mostrar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordPlan {
    pub args: Vec<String>,
    pub warnings: Vec<RecordWarning>,
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MicDeviceRequired => f.write_str("En Windows hace falta indicar el micrófono."),
            Self::AppAreaUnsupported => f.write_str(
                "«Todas las ventanas» solo está disponible en Windows y Linux (X11); en este sistema graba una ventana.",
            ),
        }
    }
}

impl std::error::Error for RecordError {}

/// `true` si `id` es un HWND en hexadecimal (`0x` y de 1 a 16 dígitos hexadecimales).
pub fn is_hwnd(id: &str) -> bool {
    id.strip_prefix("0x")
        .is_some_and(|h| (1..=16).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Entrada de gdigrab para una ventana: `hwnd=0x…` si es un HWND (opción `hwnd` de gdigrab,
/// FFmpeg 6.1 o posterior: con un ffmpeg anterior falla al arrancar) y, si no, `title=` con el
/// título exacto de la ventana (alternativa que funciona en todas las versiones).
pub fn gdigrab_window_input(id: &str) -> String {
    if is_hwnd(id) {
        format!("hwnd={id}")
    } else {
        format!("title={id}")
    }
}

fn push(args: &mut Vec<String>, items: &[&str]) {
    args.extend(items.iter().map(|s| (*s).to_string()));
}

/// Entrada de audio f32le servida por un socket local (loopback de Windows; audio por app en Linux).
fn push_tcp_audio(args: &mut Vec<String>, sys: &SystemAudioInput) {
    push(
        args,
        &[
            "-thread_queue_size",
            "1024",
            "-f",
            "f32le",
            "-ar",
            &sys.sample_rate.to_string(),
            "-ac",
            &sys.channels.to_string(),
            "-i",
            &match &sys.endpoint {
                AudioEndpoint::Tcp(port) => format!("tcp://127.0.0.1:{port}"),
                AudioEndpoint::Unix(path) => format!("unix://{}", path.display()),
            },
        ],
    );
}

/// Solo los argumentos (descarta los avisos).
pub fn build_ffmpeg_args(req: &RecordRequest, os: TargetOs) -> Result<Vec<String>, RecordError> {
    build_record_plan(req, os).map(|p| p.args)
}

pub fn build_record_plan(req: &RecordRequest, os: TargetOs) -> Result<RecordPlan, RecordError> {
    let s = &req.settings;
    let mut args = Vec::new();
    let mut warnings = Vec::new();
    let mut audio_inputs = 0;

    match os {
        TargetOs::Linux => {
            // Linux: la entrada propia (portal de Wayland) solo vale para `Target::Screen`; con una
            // ventana o un área X11 se ignora y sigue x11grab.
            let custom_video = match (&req.target, &req.video_input) {
                (Target::Screen, Some(input)) => Some(input),
                _ => None,
            };
            if let Some(input) = custom_video {
                args.extend(input.iter().cloned());
            } else {
                push(
                    &mut args,
                    &["-f", "x11grab", "-framerate", &s.fps.to_string()],
                );
                if let Target::Window(id) = &req.target {
                    push(&mut args, &["-window_id", id]);
                }
                if let Target::AppArea(r) = &req.target {
                    push(
                        &mut args,
                        &[
                            "-video_size",
                            &format!("{}x{}", r.width, r.height),
                            "-i",
                            &format!("{}+{},{}", req.display, r.x, r.y),
                        ],
                    );
                } else {
                    push(&mut args, &["-i", &req.display]);
                }
            }
            if s.mic {
                push(&mut args, &["-f", "pulse", "-i", "default"]);
                audio_inputs += 1;
            }
            if s.system_audio {
                // Audio por app (experimental, `app_audio`): solo si ya arrancó la captura del
                // flujo de la app; si no, exactamente el monitor de siempre.
                match &req.system_audio_input {
                    Some(sys) => push_tcp_audio(&mut args, sys),
                    None => push(&mut args, &["-f", "pulse", "-i", "@DEFAULT_MONITOR@"]),
                }
                audio_inputs += 1;
            }
        }
        TargetOs::Windows => {
            if s.system_audio && req.system_audio_input.is_none() {
                warnings.push(RecordWarning::SystemAudioUnavailable);
            }
            let mic = match (s.mic, &req.mic_device) {
                (true, None) => return Err(RecordError::MicDeviceRequired),
                (true, Some(d)) => Some(d),
                (false, _) => None,
            };
            let custom_video = match (&req.target, &req.video_input) {
                (Target::Window(_), Some(input)) => Some(input),
                _ => None,
            };
            if let Some(input) = custom_video {
                args.extend(input.iter().cloned());
            } else {
                push(
                    &mut args,
                    &["-f", "gdigrab", "-framerate", &s.fps.to_string()],
                );
            }
            match &req.target {
                _ if custom_video.is_some() => {}
                Target::Screen => push(&mut args, &["-i", "desktop"]),
                Target::Window(id) => push(&mut args, &["-i", &gdigrab_window_input(id)]),
                Target::AppArea(r) => push(
                    &mut args,
                    &[
                        "-offset_x",
                        &r.x.to_string(),
                        "-offset_y",
                        &r.y.to_string(),
                        "-video_size",
                        &format!("{}x{}", r.width, r.height),
                        "-i",
                        "desktop",
                    ],
                ),
            }
            if let Some(device) = mic {
                push(
                    &mut args,
                    &["-f", "dshow", "-i", &format!("audio={device}")],
                );
                audio_inputs += 1;
            }
            if let (true, Some(sys)) = (s.system_audio, &req.system_audio_input) {
                push_tcp_audio(&mut args, sys);
                audio_inputs += 1;
            }
        }
    }

    match audio_inputs {
        0 => push(&mut args, &["-an"]),
        1 => push(&mut args, &["-map", "0:v", "-map", "1:a"]),
        _ => push(
            &mut args,
            &[
                "-filter_complex",
                "[1:a][2:a]amix=inputs=2:duration=longest[a]",
                "-map",
                "0:v",
                "-map",
                "[a]",
            ],
        ),
    }

    match s.codec {
        VideoCodec::H264 => push(
            &mut args,
            &["-c:v", "libx264", "-preset", "veryfast", "-crf", "23"],
        ),
        VideoCodec::Hevc => push(
            &mut args,
            &[
                "-c:v", "libx265", "-preset", "veryfast", "-crf", "28", "-tag:v", "hvc1",
            ],
        ),
    }
    if let Some(max) = s.resolution.max_height() {
        let source_size = match &req.target {
            Target::AppArea(r) => Some((r.width, r.height)),
            _ => req.screen_size,
        };
        let filter = match source_size {
            Some((w, h)) => {
                let (w, h) = output_size(w, h, Some(max));
                format!("scale={w}:{h}")
            }
            None => format!("scale=-2:{max}"),
        };
        push(&mut args, &["-vf", &filter]);
    }
    push(&mut args, &["-pix_fmt", "yuv420p"]);

    if audio_inputs > 0 {
        push(
            &mut args,
            &[
                "-c:a",
                "aac",
                "-ar",
                &s.audio.sample_rate().to_string(),
                "-ac",
                &s.audio.channels().to_string(),
            ],
        );
    }
    push(
        &mut args,
        &[
            "-movflags",
            "+frag_keyframe+empty_moov+default_base_moof",
            "-y",
        ],
    );
    args.push(req.output.to_string_lossy().into_owned());
    Ok(RecordPlan { args, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quality::{AudioQuality, QualityPreset, VideoResolution};

    fn req(f: impl FnOnce(&mut RecordRequest)) -> RecordRequest {
        let settings = Settings {
            system_audio: false,
            ..Settings::default()
        };
        let mut r = RecordRequest::new(Target::Screen, settings, PathBuf::from("out.mp4"));
        f(&mut r);
        r
    }

    fn v(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn linux_video_input_replaces_x11grab_and_keeps_audio_and_encoding() {
        let input: Vec<String> = ["-f", "rawvideo", "-video_size", "1920x1080", "-i", "-"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let args = build_ffmpeg_args(
            &req(|r| {
                r.video_input = Some(input.clone());
                r.settings.mic = true;
            }),
            TargetOs::Linux,
        )
        .expect("args");
        assert_eq!(args[..input.len()], input[..]);
        assert!(!args.iter().any(|a| a == "x11grab" || a == ":0.0"));
        let rest = args[input.len()..].join(" ");
        assert!(rest.starts_with("-f pulse -i default -map 0:v -map 1:a -c:v libx264"));
    }

    #[test]
    fn linux_without_video_input_still_uses_x11grab() {
        let args = build_ffmpeg_args(&req(|_| {}), TargetOs::Linux).expect("args");
        assert_eq!(&args[..5], ["-f", "x11grab", "-framerate", "30", "-i"]);
    }

    #[test]
    fn linux_screen_no_audio_exact() {
        let args = build_ffmpeg_args(&req(|_| {}), TargetOs::Linux).expect("args");
        assert_eq!(
            args,
            v(&[
                "-f",
                "x11grab",
                "-framerate",
                "30",
                "-i",
                ":0.0",
                "-an",
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-crf",
                "23",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+frag_keyframe+empty_moov+default_base_moof",
                "-y",
                "out.mp4"
            ])
        );
    }

    #[test]
    fn linux_window_adds_window_id_before_input() {
        let r = req(|r| {
            r.target = Target::Window("0x1a00003".into());
            r.display = ":1".into();
        });
        let args = build_ffmpeg_args(&r, TargetOs::Linux).expect("args");
        assert_eq!(
            &args[..8],
            &v(&[
                "-f",
                "x11grab",
                "-framerate",
                "30",
                "-window_id",
                "0x1a00003",
                "-i",
                ":1"
            ])[..]
        );
    }

    fn area() -> Target {
        Target::AppArea(Rect {
            x: 100,
            y: 50,
            width: 800,
            height: 600,
        })
    }

    #[test]
    fn linux_app_area_records_the_rectangle_with_x11grab() {
        let r = req(|r| {
            r.target = area();
            r.display = ":1".into();
        });
        let args = build_ffmpeg_args(&r, TargetOs::Linux).expect("args");
        assert_eq!(
            &args[..8],
            &v(&[
                "-f",
                "x11grab",
                "-framerate",
                "30",
                "-video_size",
                "800x600",
                "-i",
                ":1+100,50"
            ])[..]
        );
        assert!(!args.contains(&"-window_id".to_string()));
    }

    #[test]
    fn linux_app_area_scales_from_the_area_not_the_screen() {
        let r = req(|r| {
            r.target = Target::AppArea(Rect {
                x: 0,
                y: 0,
                width: 1600,
                height: 1200,
            });
            r.screen_size = Some((3840, 2160));
            r.settings.resolution = VideoResolution::P720;
        });
        let args = build_ffmpeg_args(&r, TargetOs::Linux).expect("args");
        let at = args.iter().position(|a| a == "-vf").expect("-vf");
        assert_eq!(args[at + 1], "scale=960:720");
    }

    #[test]
    fn windows_app_area_records_a_desktop_region_with_gdigrab() {
        let r = req(|r| {
            r.target = area();
            r.settings.mic = false;
        });
        let args = build_ffmpeg_args(&r, TargetOs::Windows).expect("args");
        assert_eq!(
            &args[..11],
            &v(&[
                "-f",
                "gdigrab",
                "-framerate",
                "30",
                "-offset_x",
                "100",
                "-offset_y",
                "50",
                "-video_size",
                "800x600",
                "-i"
            ])[..]
        );
        assert_eq!(args[11], "desktop");
        assert_eq!(args[12], "-an");
        assert!(!args.iter().any(|a| a.starts_with("hwnd=")));
    }

    #[test]
    fn windows_app_area_accepts_negative_offsets_and_scales_from_the_area() {
        let r = req(|r| {
            r.target = Target::AppArea(Rect {
                x: -1800,
                y: -40,
                width: 1600,
                height: 1200,
            });
            r.settings.mic = false;
            r.screen_size = Some((3840, 2160));
            r.settings.resolution = VideoResolution::P720;
        });
        let args = build_ffmpeg_args(&r, TargetOs::Windows).expect("args");
        assert_eq!(
            &args[4..8],
            &v(&["-offset_x", "-1800", "-offset_y", "-40"])[..]
        );
        let at = args.iter().position(|a| a == "-vf").expect("-vf");
        assert_eq!(args[at + 1], "scale=960:720");
    }

    #[test]
    fn windows_app_area_keeps_the_audio_inputs_after_the_video() {
        let r = req(|r| {
            r.target = area();
            r.settings.mic = true;
            r.mic_device = Some("Micro".into());
        });
        let args = build_ffmpeg_args(&r, TargetOs::Windows).expect("args");
        let at = args.iter().position(|a| a == "audio=Micro").expect("mic");
        assert!(args.iter().position(|a| a == "desktop").expect("desktop") < at);
        assert_eq!(args.iter().filter(|a| *a == "-offset_x").count(), 1);
    }

    #[test]
    fn app_area_unsupported_message_names_windows_and_linux() {
        let m = RecordError::AppAreaUnsupported.to_string();
        assert!(
            m.contains("solo está disponible en Windows y Linux (X11)"),
            "{m}"
        );
    }

    #[test]
    fn windows_window_by_hwnd_uses_gdigrab_hwnd() {
        let r = req(|r| {
            r.target = Target::Window("0x000A0B2C".into());
            r.settings.mic = false;
        });
        let args = build_ffmpeg_args(&r, TargetOs::Windows).expect("args");
        assert_eq!(
            &args[..5],
            &v(&["-f", "gdigrab", "-framerate", "30", "-i"])[..]
        );
        assert_eq!(args[5], "hwnd=0x000A0B2C");
        assert_eq!(args[6], "-an");
    }

    #[test]
    fn windows_window_by_title_keeps_title_fallback() {
        let r = req(|r| {
            r.target = Target::Window("Bloc de notas".into());
            r.settings.mic = false;
        });
        let args = build_ffmpeg_args(&r, TargetOs::Windows).expect("args");
        assert_eq!(args[5], "title=Bloc de notas");
        // Un título que se parece a un HWND pero no lo es sigue siendo título.
        assert_eq!(gdigrab_window_input("0xZZ"), "title=0xZZ");
        assert_eq!(gdigrab_window_input("0x"), "title=0x");
        assert_eq!(
            gdigrab_window_input("0x12345678901234567"),
            "title=0x12345678901234567"
        );
        assert_eq!(gdigrab_window_input("0xff"), "hwnd=0xff");
    }

    #[test]
    fn windows_screen_still_records_the_desktop() {
        let r = req(|r| r.settings.mic = false);
        assert_eq!(
            build_ffmpeg_args(&r, TargetOs::Windows).expect("args")[5],
            "desktop"
        );
    }

    #[test]
    fn linux_system_audio_only_maps_input_one() {
        let r = req(|r| r.settings.system_audio = true);
        let args = build_ffmpeg_args(&r, TargetOs::Linux).expect("args");
        assert_eq!(
            &args[6..],
            &v(&[
                "-f",
                "pulse",
                "-i",
                "@DEFAULT_MONITOR@",
                "-map",
                "0:v",
                "-map",
                "1:a",
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-crf",
                "23",
                "-pix_fmt",
                "yuv420p",
                "-c:a",
                "aac",
                "-ar",
                "48000",
                "-ac",
                "2",
                "-movflags",
                "+frag_keyframe+empty_moov+default_base_moof",
                "-y",
                "out.mp4"
            ])[..]
        );
    }

    #[test]
    fn linux_mic_only_uses_pulse_default() {
        let r = req(|r| r.settings.mic = true);
        let args = build_ffmpeg_args(&r, TargetOs::Linux).expect("args");
        assert_eq!(
            &args[6..14],
            &v(&["-f", "pulse", "-i", "default", "-map", "0:v", "-map", "1:a"])[..]
        );
        assert!(!args.contains(&"-an".to_string()));
    }

    #[test]
    fn linux_both_audio_inputs_are_mixed() {
        let r = req(|r| {
            r.settings.mic = true;
            r.settings.system_audio = true;
        });
        let args = build_ffmpeg_args(&r, TargetOs::Linux).expect("args");
        assert_eq!(
            &args[6..20],
            &v(&[
                "-f",
                "pulse",
                "-i",
                "default",
                "-f",
                "pulse",
                "-i",
                "@DEFAULT_MONITOR@",
                "-filter_complex",
                "[1:a][2:a]amix=inputs=2:duration=longest[a]",
                "-map",
                "0:v",
                "-map",
                "[a]"
            ])[..]
        );
    }

    /// Audio por app (experimental): con la captura de `app_audio` se lee su socket en vez del
    /// monitor; sin ella (el caso por defecto) los argumentos son los de siempre (pruebas de arriba).
    #[test]
    fn linux_app_audio_replaces_only_the_monitor_input() {
        let sys = SystemAudioInput {
            endpoint: AudioEndpoint::Tcp(4321),
            sample_rate: 48_000,
            channels: 2,
        };
        let r = req(|r| {
            r.target = Target::Window("0x1".into());
            r.settings.mic = true;
            r.settings.system_audio = true;
            r.system_audio_input = Some(sys.clone());
        });
        let plan = build_record_plan(&r, TargetOs::Linux).expect("plan");
        assert_eq!(
            &plan.args[8..26],
            &v(&[
                "-f",
                "pulse",
                "-i",
                "default",
                "-thread_queue_size",
                "1024",
                "-f",
                "f32le",
                "-ar",
                "48000",
                "-ac",
                "2",
                "-i",
                "tcp://127.0.0.1:4321",
                "-filter_complex",
                "[1:a][2:a]amix=inputs=2:duration=longest[a]",
                "-map",
                "0:v",
            ])[..]
        );
        assert!(!plan.args.join(" ").contains("@DEFAULT_MONITOR@"));
        assert!(plan.warnings.is_empty());
        // Sin audio del sistema, el socket no se usa.
        let r = req(|r| r.system_audio_input = Some(sys));
        let args = build_ffmpeg_args(&r, TargetOs::Linux).expect("args");
        assert!(args.contains(&"-an".to_string()), "{args:?}");
    }

    /// El audio por app de Linux llega por un socket Unix: ffmpeg lo lee con `unix://<ruta>`,
    /// nunca por un puerto TCP que cualquier proceso local podría abrir.
    #[test]
    fn linux_app_audio_unix_endpoint_is_read_with_the_unix_protocol() {
        let r = req(|r| {
            r.target = Target::Window("0x1".into());
            r.settings.system_audio = true;
            r.system_audio_input = Some(SystemAudioInput {
                endpoint: AudioEndpoint::Unix("/run/user/1000/ceibo-audio-1-2/a.sock".into()),
                sample_rate: 48_000,
                channels: 2,
            });
        });
        let a = build_ffmpeg_args(&r, TargetOs::Linux)
            .expect("args")
            .join(" ");
        assert!(
            a.contains("-f f32le -ar 48000 -ac 2 -i unix:///run/user/1000/ceibo-audio-1-2/a.sock"),
            "{a}"
        );
        assert!(!a.contains("tcp://"), "{a}");
    }

    #[test]
    fn hevc_encoding_and_audio_quality() {
        let r = req(|r| {
            r.settings.apply_preset(QualityPreset::Small);
            r.settings.mic = true;
        });
        let args = build_ffmpeg_args(&r, TargetOs::Linux)
            .expect("args")
            .join(" ");
        assert!(args.contains("-c:v libx265 -preset veryfast -crf 28 -tag:v hvc1"));
        assert!(args.contains("-c:a aac -ar 24000 -ac 2"));
        assert!(args.contains("-framerate 15"));
        let mut r = r;
        r.settings.audio = AudioQuality::Low;
        let args = build_ffmpeg_args(&r, TargetOs::Linux)
            .expect("args")
            .join(" ");
        assert!(args.contains("-c:a aac -ar 16000 -ac 1"));
    }

    #[test]
    fn scale_uses_screen_size_when_known() {
        let r = req(|r| {
            r.settings.resolution = VideoResolution::P1080;
            r.screen_size = Some((2560, 1440));
        });
        let args = build_ffmpeg_args(&r, TargetOs::Linux).expect("args");
        let i = args.iter().position(|a| a == "-vf").expect("-vf");
        assert_eq!(args[i + 1], "scale=1920:1080");
        assert_eq!(args[i + 2], "-pix_fmt");
    }

    #[test]
    fn scale_falls_back_to_auto_width_and_original_has_none() {
        let r = req(|r| r.settings.resolution = VideoResolution::P720);
        let args = build_ffmpeg_args(&r, TargetOs::Windows).expect("args");
        let i = args.iter().position(|a| a == "-vf").expect("-vf");
        assert_eq!(args[i + 1], "scale=-2:720");
        let args = build_ffmpeg_args(&req(|_| {}), TargetOs::Windows).expect("args");
        assert!(!args.contains(&"-vf".to_string()));
    }

    #[test]
    fn windows_screen_exact() {
        let args = build_ffmpeg_args(&req(|_| {}), TargetOs::Windows).expect("args");
        assert_eq!(
            args,
            v(&[
                "-f",
                "gdigrab",
                "-framerate",
                "30",
                "-i",
                "desktop",
                "-an",
                "-c:v",
                "libx264",
                "-preset",
                "veryfast",
                "-crf",
                "23",
                "-pix_fmt",
                "yuv420p",
                "-movflags",
                "+frag_keyframe+empty_moov+default_base_moof",
                "-y",
                "out.mp4"
            ])
        );
    }

    #[test]
    fn windows_window_uses_title() {
        let r = req(|r| r.target = Target::Window("Bloc de notas".into()));
        let args = build_ffmpeg_args(&r, TargetOs::Windows).expect("args");
        assert_eq!(&args[4..6], &v(&["-i", "title=Bloc de notas"])[..]);
    }

    #[test]
    fn windows_mic_uses_dshow_device() {
        let r = req(|r| {
            r.settings.mic = true;
            r.mic_device = Some("Micrófono (USB)".into());
        });
        let args = build_ffmpeg_args(&r, TargetOs::Windows).expect("args");
        assert_eq!(
            &args[6..14],
            &v(&[
                "-f",
                "dshow",
                "-i",
                "audio=Micrófono (USB)",
                "-map",
                "0:v",
                "-map",
                "1:a"
            ])[..]
        );
        assert!(args.join(" ").contains("-c:a aac -ar 48000 -ac 2"));
    }

    #[test]
    fn windows_mic_without_device_errors() {
        let r = req(|r| r.settings.mic = true);
        assert_eq!(
            build_ffmpeg_args(&r, TargetOs::Windows),
            Err(RecordError::MicDeviceRequired)
        );
    }

    #[test]
    fn windows_system_audio_records_without_it_and_warns() {
        let r = req(|r| r.settings.system_audio = true);
        let plan = build_record_plan(&r, TargetOs::Windows).expect("plan");
        assert_eq!(plan.warnings, vec![RecordWarning::SystemAudioUnavailable]);
        let without = build_record_plan(&req(|_| {}), TargetOs::Windows).expect("plan");
        assert_eq!(plan.args, without.args);
        assert!(plan.args.contains(&"-an".to_string()));
        assert!(without.warnings.is_empty());
    }

    #[test]
    fn linux_system_audio_has_no_warning() {
        let r = req(|r| r.settings.system_audio = true);
        let plan = build_record_plan(&r, TargetOs::Linux).expect("plan");
        assert!(plan.warnings.is_empty());
    }

    #[test]
    fn output_path_with_spaces_stays_one_argument() {
        for os in [TargetOs::Linux, TargetOs::Windows] {
            let r = req(|r| r.output = PathBuf::from("/tmp/Mis Videos/Grabaciones/a b.mp4"));
            let args = build_ffmpeg_args(&r, os).expect("args");
            assert_eq!(
                args.last().map(String::as_str),
                Some("/tmp/Mis Videos/Grabaciones/a b.mp4")
            );
        }
    }

    #[test]
    fn error_messages_are_spanish() {
        assert!(RecordError::MicDeviceRequired
            .to_string()
            .contains("micrófono"));
        assert_eq!(
            RecordWarning::SystemAudioUnavailable.to_string(),
            "No se pudo capturar el audio del sistema en Windows; se graba sin él."
        );
    }

    fn win_sys(f: impl FnOnce(&mut RecordRequest)) -> RecordRequest {
        req(|r| {
            r.settings.system_audio = true;
            r.system_audio_input = Some(SystemAudioInput {
                endpoint: AudioEndpoint::Tcp(4242),
                sample_rate: 48000,
                channels: 2,
            });
            f(r);
        })
    }

    #[test]
    fn windows_system_audio_reads_the_loopback_socket() {
        let plan = build_record_plan(&win_sys(|_| {}), TargetOs::Windows).expect("plan");
        assert!(plan.warnings.is_empty());
        let a = plan.args.join(" ");
        assert!(
            a.contains("-thread_queue_size 1024 -f f32le -ar 48000 -ac 2 -i tcp://127.0.0.1:4242")
        );
        assert!(a.contains("-map 0:v -map 1:a"));
    }

    #[test]
    fn windows_mic_and_system_audio_are_mixed() {
        let plan = build_record_plan(
            &win_sys(|r| {
                r.settings.mic = true;
                r.mic_device = Some("Mic".into());
            }),
            TargetOs::Windows,
        )
        .expect("plan");
        let a = plan.args.join(" ");
        assert!(a.contains("-i audio=Mic"));
        assert!(a.contains("amix=inputs=2"));
        assert!(a.find("audio=Mic") < a.find("tcp://"));
    }

    #[test]
    fn windows_socket_is_ignored_when_system_audio_is_off() {
        let plan = build_record_plan(
            &win_sys(|r| r.settings.system_audio = false),
            TargetOs::Windows,
        )
        .expect("plan");
        assert!(!plan.args.join(" ").contains("tcp://"));
        assert!(plan.warnings.is_empty());
    }

    fn wgc_input() -> Vec<String> {
        v(&[
            "-f",
            "rawvideo",
            "-pixel_format",
            "bgra",
            "-video_size",
            "800x600",
            "-framerate",
            "30",
            "-i",
            "tcp://127.0.0.1:5151",
        ])
    }

    #[test]
    fn windows_window_with_a_video_input_replaces_gdigrab() {
        let r = req(|r| {
            r.target = Target::Window("0x000A0B2C".into());
            r.settings.mic = false;
            r.video_input = Some(wgc_input());
        });
        let args = build_ffmpeg_args(&r, TargetOs::Windows).expect("args");
        assert_eq!(&args[..10], &wgc_input()[..]);
        assert_eq!(args[10], "-an");
        assert!(!args
            .iter()
            .any(|a| a == "gdigrab" || a.starts_with("hwnd=")));
    }

    #[test]
    fn windows_video_input_keeps_audio_inputs_after_the_video() {
        let r = req(|r| {
            r.target = Target::Window("0x10".into());
            r.video_input = Some(wgc_input());
            r.settings.mic = true;
            r.mic_device = Some("Mic".into());
        });
        let a = build_ffmpeg_args(&r, TargetOs::Windows)
            .expect("args")
            .join(" ");
        assert!(a.find("tcp://127.0.0.1:5151") < a.find("audio=Mic"));
        assert!(a.contains("-map 0:v -map 1:a"));
    }

    #[test]
    fn video_input_is_ignored_unless_the_target_is_a_window_on_windows() {
        let plain = build_ffmpeg_args(&req(|r| r.settings.mic = false), TargetOs::Windows);
        let screen = req(|r| {
            r.settings.mic = false;
            r.video_input = Some(wgc_input());
        });
        assert_eq!(build_ffmpeg_args(&screen, TargetOs::Windows), plain);
        let linux = req(|r| r.target = Target::Window("0x1a00003".into()));
        let mut with = linux.clone();
        with.video_input = Some(wgc_input());
        assert_eq!(
            build_ffmpeg_args(&with, TargetOs::Linux),
            build_ffmpeg_args(&linux, TargetOs::Linux)
        );
    }

    #[test]
    fn windows_window_without_a_video_input_is_byte_for_byte_gdigrab() {
        let r = req(|r| {
            r.target = Target::Window("0x000A0B2C".into());
            r.settings.mic = false;
        });
        assert!(r.video_input.is_none());
        let args = build_ffmpeg_args(&r, TargetOs::Windows).expect("args");
        assert_eq!(
            &args[..6],
            &v(&["-f", "gdigrab", "-framerate", "30", "-i", "hwnd=0x000A0B2C"])[..]
        );
    }
}
