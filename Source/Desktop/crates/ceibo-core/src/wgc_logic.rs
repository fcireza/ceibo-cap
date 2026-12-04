//! Windows Graphics Capture para una ventana (experimental, nunca probado en un Windows real):
//! la parte segura y sin COM, compilada en todos los sistemas para poder probarla en CI.
//!
//! La captura (`GraphicsCaptureItem`, `Direct3D11CaptureFramePool`, D3D11) vive en `wgc.rs`
//! (solo Windows, el único archivo con `unsafe` junto a `loopback_process.rs`). Aquí están las
//! decisiones puras (cuándo usar WGC, geometría, política de cambio de tamaño, ritmo de cuadros,
//! argumentos de ffmpeg) y el servidor TCP que entrega los cuadros BGRA a ffmpeg, igual que
//! `loopback.rs` entrega el audio.
//!
//! Política de tamaño: el vídeo de ffmpeg tiene un tamaño fijo, el de la ventana al empezar
//! (redondeado a par por `yuv420p`). Si la ventana cambia de tamaño no se recrea nada: los
//! cuadros más grandes se recortan (esquina superior izquierda) y los más pequeños se rellenan de
//! negro. Ritmo: WGC solo entrega cuadros cuando la ventana cambia, y ffmpeg espera un ritmo
//! constante (`-framerate`): el servidor repite el último cuadro a `fps` desde que hay uno.

use crate::record::{is_hwnd, RecordRequest, Target};
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Build mínima de Windows 10 con Windows Graphics Capture (1803).
pub const MIN_WINDOWS_BUILD: u32 = 17_134;
/// Tamaño máximo por lado que se acepta (una textura D3D11 no pasa de 16384).
pub const MAX_SIDE: u32 = 16_384;
/// Cuánto espera `start` el formato (tamaño inicial) de la captura antes de rendirse.
pub const FORMAT_TIMEOUT: Duration = Duration::from_secs(5);
/// Cuánto espera el hilo de WGC la creación del elemento y del dispositivo. Estrictamente menor
/// que `FORMAT_TIMEOUT` (la misma lección que el loopback de proceso).
pub const SETUP_TIMEOUT: Duration = Duration::from_secs(3);
const _: () = assert!(SETUP_TIMEOUT.as_millis() < FORMAT_TIMEOUT.as_millis());
/// Cuánto espera a un hilo que debe terminar antes de soltarlo.
pub const JOIN_DEADLINE: Duration = Duration::from_secs(1);
/// Cuánto espera a que ffmpeg se conecte.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Cuadros que se escriben de golpe como máximo al ponerse al día; el resto se descarta.
const MAX_BURST: u64 = 4;
/// Cuadros que ffmpeg pone en cola de lectura (`-thread_queue_size`).
const QUEUE_SIZE: u32 = 16;

/// De dónde sale el vídeo de una ventana en Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoSource {
    /// `gdigrab`: lo de siempre.
    Gdigrab,
    /// Windows Graphics Capture del HWND (experimental).
    Wgc(isize),
}

/// El HWND de `id` (`0x000A0B2C`), si es válido y no es cero.
pub fn parse_hwnd(id: &str) -> Option<isize> {
    if !is_hwnd(id) {
        return None;
    }
    let value = u64::from_str_radix(id.strip_prefix("0x")?, 16).ok()?;
    isize::try_from(value).ok().filter(|h| *h != 0)
}

/// WGC solo con el ajuste experimental, una sola ventana con HWND y la API disponible; en
/// cualquier otro caso `gdigrab`. El segundo valor es la línea (`ceibo:`) cuando el ajuste está
/// activo y se cae a `gdigrab`; sin el ajuste no hay nada que decir.
pub fn choose_video_source(
    experimental: bool,
    target: &Target,
    supported: bool,
) -> (VideoSource, Option<&'static str>) {
    if !experimental {
        return (VideoSource::Gdigrab, None);
    }
    let Target::Window(id) = target else {
        return (
            VideoSource::Gdigrab,
            Some("captura de ventana (experimental): solo para una ventana; se usa gdigrab"),
        );
    };
    let Some(hwnd) = parse_hwnd(id) else {
        return (
            VideoSource::Gdigrab,
            Some("captura de ventana (experimental): la ventana no tiene HWND; se usa gdigrab"),
        );
    };
    if !supported {
        return (
            VideoSource::Gdigrab,
            Some("captura de ventana (experimental): este Windows no tiene Windows Graphics Capture (build 17134 o posterior); se usa gdigrab"),
        );
    }
    (VideoSource::Wgc(hwnd), None)
}

/// Tamaño de salida: el de la ventana redondeado hacia abajo a par (`yuv420p`). Error si queda
/// vacío (ventana minimizada) o supera `MAX_SIDE`.
pub fn output_size_for(width: u32, height: u32) -> Result<(u32, u32), String> {
    if width > MAX_SIDE || height > MAX_SIDE {
        return Err(format!("la ventana es demasiado grande ({width}x{height})"));
    }
    let (w, h) = (width & !1, height & !1);
    if w == 0 || h == 0 {
        return Err(format!("la ventana no tiene tamaño ({width}x{height})"));
    }
    Ok((w, h))
}

/// Bytes por fila de un cuadro BGRA sin relleno.
pub fn bgra_row_bytes(width: u32) -> usize {
    width as usize * 4
}

/// Bytes de un cuadro BGRA sin relleno.
pub fn bgra_frame_len(width: u32, height: u32) -> usize {
    bgra_row_bytes(width) * height as usize
}

/// Región válida de un cuadro: el contenido de la ventana limitado a la textura recibida.
pub fn valid_region(content: (u32, u32), texture: (u32, u32)) -> (u32, u32) {
    (content.0.min(texture.0), content.1.min(texture.1))
}

/// Compone un cuadro BGRA de `out` a partir de la región `src_w` x `src_h` de `src` (filas de
/// `src_stride` bytes, con relleno): recorta lo que sobra y rellena de negro opaco lo que falta.
/// Si `src` es más corto de lo declarado, lo que falta también queda negro.
pub fn compose_frame(
    src: &[u8],
    src_stride: usize,
    src_w: u32,
    src_h: u32,
    out: (u32, u32),
) -> Vec<u8> {
    let (out_w, out_h) = out;
    let mut dst = vec![0u8; bgra_frame_len(out_w, out_h)];
    for px in dst.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    let copy_w = bgra_row_bytes(src_w.min(out_w));
    let rows = src_h.min(out_h) as usize;
    for y in 0..rows {
        let from = y * src_stride;
        let Some(row) = src.get(from..from + copy_w) else {
            break;
        };
        let to = y * bgra_row_bytes(out_w);
        dst[to..to + copy_w].copy_from_slice(row);
    }
    dst
}

/// Argumentos de ffmpeg para leer los cuadros: la misma forma que el audio por TCP de
/// `record.rs` (ffmpeg se conecta a `tcp://127.0.0.1:<puerto>`).
pub fn rawvideo_input_args(port: u16, width: u32, height: u32, fps: u32) -> Vec<String> {
    [
        "-thread_queue_size",
        &QUEUE_SIZE.to_string(),
        "-f",
        "rawvideo",
        "-pixel_format",
        "bgra",
        "-video_size",
        &format!("{width}x{height}"),
        "-framerate",
        &fps.to_string(),
        "-i",
        &format!("tcp://127.0.0.1:{port}"),
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect()
}

/// Cuántos cuadros escribir ahora (`write`) y cuántos descartar (`skip`) para no acumular atraso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    pub write: u64,
    pub skip: u64,
}

/// Política de ritmo: a `fps` cuadros por segundo, desde el primer cuadro, `elapsed` pide
/// `elapsed * fps` cuadros en total; `sent` ya se contaron. Se escriben hasta `max_burst`; si el
/// atraso es mayor, el resto se descarta (el vídeo no se acelera para recuperarlo).
pub fn pace(elapsed: Duration, fps: u32, sent: u64, max_burst: u64) -> Pace {
    let due = (elapsed.as_millis() as u64 * u64::from(fps) / 1000).saturating_sub(sent);
    let write = due.min(max_burst);
    Pace {
        write,
        skip: due - write,
    }
}

/// Último cuadro compuesto, compartido entre el hilo de captura (que lo escribe) y el servidor
/// (que lo repite a `fps`).
#[derive(Default)]
pub struct FrameSlot {
    state: Mutex<SlotState>,
}

#[derive(Default)]
struct SlotState {
    out: Option<(u32, u32)>,
    latest: Option<Arc<Vec<u8>>>,
}

impl FrameSlot {
    fn lock(&self) -> std::sync::MutexGuard<'_, SlotState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Fija el tamaño de salida a partir del de la ventana y lo devuelve (ver `output_size_for`).
    pub fn init(&self, width: u32, height: u32) -> Result<(u32, u32), String> {
        let out = output_size_for(width, height)?;
        self.lock().out = Some(out);
        Ok(out)
    }

    /// Entrega un cuadro BGRA (`stride` bytes por fila) con región válida `w` x `h`. Antes de
    /// `init` se descarta.
    pub fn push(&self, src: &[u8], stride: usize, w: u32, h: u32) {
        let Some(out) = self.lock().out else { return };
        let frame = compose_frame(src, stride, w, h, out);
        self.lock().latest = Some(Arc::new(frame));
    }

    pub fn latest(&self) -> Option<Arc<Vec<u8>>> {
        self.lock().latest.clone()
    }
}

/// Canal por el que la captura informa el tamaño de salida (o el fallo).
pub type FormatSender = Sender<Result<(u32, u32), String>>;

/// Plazos del arranque; inyectables en las pruebas.
#[derive(Debug, Clone, Copy)]
pub struct Timeouts {
    pub format: Duration,
    pub join: Duration,
    pub connect: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            format: FORMAT_TIMEOUT,
            join: JOIN_DEADLINE,
            connect: CONNECT_TIMEOUT,
        }
    }
}

/// Datos que ffmpeg necesita para leer el vídeo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoInput {
    pub port: u16,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

/// Una ventana capturada y servida por un socket local; al soltarla se detiene todo.
pub struct WindowCapture {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
    input: VideoInput,
    join: Duration,
}

impl WindowCapture {
    pub fn input(&self) -> VideoInput {
        self.input
    }

    /// Prepara la petición: la entrada rawvideo sustituye a gdigrab y el tamaño de salida es el
    /// de la ventana (para el escalado).
    pub fn apply(&self, req: &mut RecordRequest) {
        let i = self.input;
        req.video_input = Some(rawvideo_input_args(i.port, i.width, i.height, i.fps));
        req.screen_size = Some((i.width, i.height));
    }

    /// Empieza a capturar el HWND. Error si no hay WGC, falla la creación o la ventana no tiene
    /// tamaño (minimizada); quien llama vuelve a gdigrab.
    pub fn start(hwnd: isize, fps: u32) -> Result<WindowCapture, String> {
        Self::start_with(
            move |slot, fmt_tx, stop| platform_capture(hwnd, slot, fmt_tx, stop),
            fps,
            Timeouts::default(),
        )
    }

    /// `capture_fn` llama a `FrameSlot::init` con el tamaño de la ventana, informa el tamaño
    /// resultante por `fmt_tx` y entrega cuadros con `FrameSlot::push` hasta que `stop` se active.
    /// Si falla o no responde en `timeouts.format` se le pide detenerse y se espera (con plazo) a
    /// su hilo antes de devolver el error: nunca dos capturas vivas.
    pub fn start_with<F>(
        capture_fn: F,
        fps: u32,
        timeouts: Timeouts,
    ) -> Result<WindowCapture, String>
    where
        F: FnOnce(Arc<FrameSlot>, FormatSender, Arc<AtomicBool>) + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("no se pudo abrir el puerto local: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("no se pudo leer el puerto local: {e}"))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("no se pudo configurar el puerto local: {e}"))?;
        let stop = Arc::new(AtomicBool::new(false));
        let slot = Arc::new(FrameSlot::default());
        let (fmt_tx, fmt_rx) = mpsc::channel::<Result<(u32, u32), String>>();
        let capture = {
            let (slot, stop) = (Arc::clone(&slot), Arc::clone(&stop));
            std::thread::spawn(move || capture_fn(slot, fmt_tx, stop))
        };
        let format = fmt_rx
            .recv_timeout(timeouts.format)
            .map_err(|_| "la captura de la ventana no respondió".to_string())
            .and_then(|r| r);
        let (width, height) = match format {
            Ok(f) => f,
            Err(e) => {
                stop.store(true, Ordering::SeqCst);
                join_bounded(capture, timeouts.join);
                return Err(e);
            }
        };
        let writer = {
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || serve(&listener, &slot, fps, &stop, timeouts.connect))
        };
        Ok(WindowCapture {
            stop,
            threads: vec![capture, writer],
            input: VideoInput {
                port,
                width,
                height,
                fps,
            },
            join: timeouts.join,
        })
    }
}

impl Drop for WindowCapture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        for t in self.threads.drain(..) {
            join_bounded(t, self.join);
        }
    }
}

/// Espera como mucho `deadline` a que el hilo termine; si no, lo deja suelto y devuelve `false`.
/// Un hilo atascado en una llamada del sistema está bloqueado, no capturando, y terminará cuando
/// vuelva (`stop` ya está activo); unirlo sin límite colgaría el inicio de la grabación.
fn join_bounded(handle: JoinHandle<()>, deadline: Duration) -> bool {
    let (done_tx, done_rx) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let _ = handle.join();
        let _ = done_tx.send(());
    });
    done_rx.recv_timeout(deadline).is_ok()
}

/// Espera la conexión de ffmpeg y le escribe el último cuadro al ritmo de `pace`.
fn serve(listener: &TcpListener, slot: &FrameSlot, fps: u32, stop: &AtomicBool, connect: Duration) {
    let started = Instant::now();
    let mut stream: Option<TcpStream> = None;
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((s, _)) => {
                let _ = s.set_nodelay(true);
                // El socket aceptado no hereda el modo no bloqueante en todos los sistemas.
                let _ = s.set_nonblocking(false);
                stream = Some(s);
                break;
            }
            Err(_) if started.elapsed() > connect => return,
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    }
    let Some(mut stream) = stream else { return };
    let nap = Duration::from_millis((500 / u64::from(fps.max(1))).clamp(1, 50));
    let mut clock: Option<Instant> = None;
    let mut sent = 0u64;
    while !stop.load(Ordering::SeqCst) {
        if let Some(frame) = slot.latest() {
            let t0 = *clock.get_or_insert_with(Instant::now);
            let p = pace(t0.elapsed(), fps, sent, MAX_BURST);
            for _ in 0..p.write {
                if stream.write_all(&frame).is_err() {
                    return; // ffmpeg cerró la conexión: la grabación terminó.
                }
            }
            sent += p.write + p.skip;
        }
        std::thread::sleep(nap);
    }
}

#[cfg(windows)]
fn platform_capture(
    hwnd: isize,
    slot: Arc<FrameSlot>,
    fmt_tx: FormatSender,
    stop: Arc<AtomicBool>,
) {
    crate::wgc::capture(hwnd, &slot, &fmt_tx, &stop);
}

#[cfg(not(windows))]
fn platform_capture(
    _hwnd: isize,
    _slot: Arc<FrameSlot>,
    fmt_tx: FormatSender,
    _stop: Arc<AtomicBool>,
) {
    let _ = fmt_tx.send(Err("solo existe en Windows".into()));
}

/// `true` si este Windows tiene Windows Graphics Capture; en otros sistemas, `false`.
pub fn wgc_supported() -> bool {
    #[cfg(windows)]
    {
        crate::wgc::is_supported()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Punto de entrada de la app: decide y arranca. Devuelve la captura (si hay) y la línea para el
/// registro. Todo fallo es `None` más una línea: la grabación sigue con gdigrab.
pub fn start_window_video(
    experimental: bool,
    target: &Target,
    fps: u32,
) -> (Option<WindowCapture>, Option<String>) {
    let (source, note) = choose_video_source(experimental, target, experimental && wgc_supported());
    match source {
        VideoSource::Gdigrab => (None, note.map(str::to_string)),
        VideoSource::Wgc(hwnd) => match WindowCapture::start(hwnd, fps) {
            Ok(c) => (
                Some(c),
                Some("captura de ventana (experimental): Windows Graphics Capture".into()),
            ),
            Err(e) => (
                None,
                Some(format!(
                    "captura de ventana (experimental) no disponible ({e}); se usa gdigrab"
                )),
            ),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(id: &str) -> Target {
        Target::Window(id.into())
    }

    #[test]
    fn hwnd_parsing_accepts_only_nonzero_hex_ids() {
        assert_eq!(parse_hwnd("0x000A0B2C"), Some(0xA0B2C));
        assert_eq!(parse_hwnd("0xff"), Some(255));
        assert_eq!(parse_hwnd("0x0"), None);
        assert_eq!(parse_hwnd("0x00000000"), None);
        assert_eq!(parse_hwnd("Bloc de notas"), None);
        assert_eq!(parse_hwnd("0xZZ"), None);
        assert_eq!(parse_hwnd("0x"), None);
    }

    #[test]
    fn without_the_flag_it_is_always_gdigrab_and_silent() {
        for t in [
            Target::Screen,
            win("0x10"),
            win("title"),
            Target::AppArea(crate::windows::Rect {
                x: 0,
                y: 0,
                width: 2,
                height: 2,
            }),
        ] {
            assert_eq!(
                choose_video_source(false, &t, true),
                (VideoSource::Gdigrab, None)
            );
        }
    }

    #[test]
    fn with_the_flag_a_window_with_hwnd_uses_wgc() {
        assert_eq!(
            choose_video_source(true, &win("0x000A0B2C"), true),
            (VideoSource::Wgc(0xA0B2C), None)
        );
    }

    #[test]
    fn with_the_flag_everything_else_falls_back_with_one_line() {
        let area = Target::AppArea(crate::windows::Rect {
            x: 0,
            y: 0,
            width: 2,
            height: 2,
        });
        let cases = [
            (Target::Screen, true),
            (area, true),
            (win("Bloc de notas"), true),
            (win("0x0"), true),
            (win("0x10"), false),
        ];
        for (t, supported) in cases {
            let (src, note) = choose_video_source(true, &t, supported);
            assert_eq!(src, VideoSource::Gdigrab, "{t:?}");
            let note = note.expect("nota");
            assert!(
                note.starts_with("captura de ventana (experimental)"),
                "{note}"
            );
            assert!(note.ends_with("se usa gdigrab"), "{note}");
            assert!(!note.contains('\n'));
        }
    }

    #[test]
    fn output_size_rounds_down_to_even_and_rejects_empty_or_huge() {
        assert_eq!(output_size_for(1920, 1080), Ok((1920, 1080)));
        assert_eq!(output_size_for(801, 601), Ok((800, 600)));
        assert!(output_size_for(0, 600).is_err());
        assert!(output_size_for(1, 600).is_err());
        assert!(output_size_for(800, 0).is_err());
        assert!(output_size_for(MAX_SIDE + 2, 600).is_err());
        assert_eq!(output_size_for(MAX_SIDE, 2), Ok((MAX_SIDE, 2)));
    }

    #[test]
    fn frame_geometry_is_four_bytes_per_pixel() {
        assert_eq!(bgra_row_bytes(1920), 7680);
        assert_eq!(bgra_frame_len(4, 2), 32);
        assert_eq!(valid_region((100, 50), (80, 60)), (80, 50));
        assert_eq!(valid_region((10, 10), (80, 60)), (10, 10));
    }

    /// Píxel `n` de un cuadro de prueba: 4 bytes `n, n, n, 255`.
    fn px(n: u8) -> [u8; 4] {
        [n, n, n, 255]
    }

    fn rows(w: usize, h: usize, stride_px: usize) -> Vec<u8> {
        let mut v = Vec::new();
        for y in 0..h {
            for x in 0..stride_px {
                // Fuera del ancho útil va relleno 99 (no debe copiarse).
                v.extend_from_slice(&if x < w {
                    px((y * w + x) as u8)
                } else {
                    [99; 4]
                });
            }
        }
        v
    }

    #[test]
    fn compose_removes_the_row_padding() {
        let src = rows(2, 2, 3);
        let out = compose_frame(&src, 12, 2, 2, (2, 2));
        let want: Vec<u8> = (0..4u8).flat_map(px).collect();
        assert_eq!(out, want);
    }

    #[test]
    fn compose_crops_a_larger_window() {
        let src = rows(4, 2, 4);
        let out = compose_frame(&src, 16, 4, 2, (2, 2));
        let want: Vec<u8> = [0u8, 1, 4, 5].into_iter().flat_map(px).collect();
        assert_eq!(out, want);
    }

    #[test]
    fn compose_pads_a_smaller_window_with_opaque_black() {
        let src = rows(1, 1, 1);
        let out = compose_frame(&src, 4, 1, 1, (2, 2));
        let black = [0, 0, 0, 255];
        let want: Vec<u8> = [px(0), black, black, black].concat();
        assert_eq!(out, want);
    }

    #[test]
    fn compose_survives_a_short_source() {
        // Una fila completa y media fila: la incompleta queda negra.
        let out = compose_frame(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 9], 8, 2, 2, (2, 2));
        assert_eq!(out.len(), bgra_frame_len(2, 2));
        assert_eq!(&out[..8], &[1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(&out[8..12], &[0, 0, 0, 255]);
    }

    #[test]
    fn rawvideo_args_match_the_tcp_audio_convention() {
        assert_eq!(
            rawvideo_input_args(4242, 1280, 720, 30).join(" "),
            "-thread_queue_size 16 -f rawvideo -pixel_format bgra -video_size 1280x720 -framerate 30 -i tcp://127.0.0.1:4242"
        );
    }

    #[test]
    fn pace_writes_what_is_due_and_drops_the_excess() {
        let s = Duration::from_secs(1);
        assert_eq!(pace(Duration::ZERO, 30, 0, 4), Pace { write: 0, skip: 0 });
        assert_eq!(pace(s, 30, 30, 4), Pace { write: 0, skip: 0 });
        assert_eq!(pace(s, 30, 28, 4), Pace { write: 2, skip: 0 });
        assert_eq!(pace(s, 30, 0, 4), Pace { write: 4, skip: 26 });
        // Nunca resta si se envió de más.
        assert_eq!(pace(s, 30, 99, 4), Pace { write: 0, skip: 0 });
    }

    /// Cuadro de prueba de 4x2 con el valor `n` en todos los bytes.
    fn flat(n: u8) -> Vec<u8> {
        vec![n; bgra_frame_len(4, 2)]
    }

    const GENEROUS: Duration = Duration::from_secs(20);

    fn generous() -> Timeouts {
        Timeouts {
            format: GENEROUS,
            join: GENEROUS,
            connect: GENEROUS,
        }
    }

    #[test]
    fn a_capture_serves_the_latest_frame_repeatedly_over_tcp() {
        let alive = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let flag = Arc::clone(&alive);
        let cap = WindowCapture::start_with(
            move |slot, fmt_tx, stop| {
                flag.fetch_add(1, Ordering::SeqCst);
                let size = slot.init(4, 2);
                let _ = fmt_tx.send(size);
                slot.push(&flat(7), 16, 4, 2);
                while !stop.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(2));
                }
                flag.fetch_sub(1, Ordering::SeqCst);
            },
            200,
            generous(),
        )
        .expect("start");
        let i = cap.input();
        assert_eq!((i.width, i.height, i.fps), (4, 2, 200));
        let mut s = TcpStream::connect(("127.0.0.1", i.port)).expect("connect");
        s.set_read_timeout(Some(GENEROUS)).expect("timeout");
        let mut got = vec![0u8; bgra_frame_len(4, 2) * 3];
        std::io::Read::read_exact(&mut s, &mut got).expect("tres cuadros");
        assert!(got.iter().all(|b| *b == 7));
        drop(s);
        drop(cap);
        assert_eq!(alive.load(Ordering::SeqCst), 0, "la captura terminó");
    }

    #[test]
    fn apply_replaces_the_video_input_and_sets_the_size() {
        let cap = WindowCapture::start_with(
            |slot, fmt_tx, stop| {
                let _ = fmt_tx.send(slot.init(801, 601));
                while !stop.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(2));
                }
            },
            30,
            generous(),
        )
        .expect("start");
        let mut req = RecordRequest::new(
            Target::Window("0x10".into()),
            crate::settings::Settings::default(),
            "out.mp4".into(),
        );
        cap.apply(&mut req);
        assert_eq!(req.screen_size, Some((800, 600)));
        let args = req.video_input.expect("video");
        assert!(args.join(" ").contains("-video_size 800x600 -framerate 30"));
    }

    #[test]
    fn a_failed_capture_is_reported_and_joined_before_returning() {
        let alive = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let flag = Arc::clone(&alive);
        let r = WindowCapture::start_with(
            move |_slot, fmt_tx, _stop| {
                flag.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(30));
                let _ = fmt_tx.send(Err("sin elemento".into()));
                flag.fetch_sub(1, Ordering::SeqCst);
            },
            30,
            generous(),
        );
        assert_eq!(r.err().as_deref(), Some("sin elemento"));
        assert_eq!(alive.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_silent_capture_times_out_and_is_stopped_before_returning() {
        let alive = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let flag = Arc::clone(&alive);
        // El sujeto de la prueba es el plazo: corto el del formato, generoso el de la unión.
        let timeouts = Timeouts {
            format: Duration::from_millis(50),
            join: GENEROUS,
            connect: GENEROUS,
        };
        let r = WindowCapture::start_with(
            move |_slot, _fmt_tx, stop| {
                flag.fetch_add(1, Ordering::SeqCst);
                while !stop.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(2));
                }
                flag.fetch_sub(1, Ordering::SeqCst);
            },
            30,
            timeouts,
        );
        assert_eq!(
            r.err().as_deref(),
            Some("la captura de la ventana no respondió")
        );
        assert_eq!(alive.load(Ordering::SeqCst), 0, "nunca dos capturas vivas");
    }

    #[test]
    fn a_stuck_capture_never_blocks_past_the_join_deadline() {
        let (release_tx, release_rx) = mpsc::channel::<()>();
        let timeouts = Timeouts {
            format: Duration::from_millis(30),
            join: Duration::from_millis(30),
            connect: GENEROUS,
        };
        let started = Instant::now();
        let r = WindowCapture::start_with(
            move |_slot, _fmt_tx, _stop| {
                // Atascado e ignorando `stop` hasta que la prueba lo libere.
                let _ = release_rx.recv_timeout(Duration::from_secs(60));
            },
            30,
            timeouts,
        );
        assert!(r.is_err());
        // El hilo sigue atascado y aun así `start_with` volvió: se libera para terminar limpio.
        let _ = release_tx.send(());
        assert!(started.elapsed() < Duration::from_secs(30));
    }

    #[test]
    fn the_slot_drops_frames_before_init_and_rejects_empty_windows() {
        let slot = FrameSlot::default();
        slot.push(&flat(1), 16, 4, 2);
        assert!(slot.latest().is_none());
        assert!(slot.init(0, 0).is_err());
        assert_eq!(slot.init(4, 2), Ok((4, 2)));
        slot.push(&flat(1), 16, 4, 2);
        assert_eq!(slot.latest().expect("cuadro").len(), 32);
    }

    #[test]
    fn a_resized_window_keeps_the_initial_output_size() {
        let slot = FrameSlot::default();
        assert_eq!(slot.init(4, 2), Ok((4, 2)));
        let big: Vec<u8> = vec![9; bgra_frame_len(8, 6)];
        slot.push(&big, 32, 8, 6);
        let f = slot.latest().expect("cuadro");
        assert_eq!(f.len(), bgra_frame_len(4, 2));
        assert!(f.iter().all(|b| *b == 9));
    }

    #[test]
    fn start_window_video_without_the_flag_does_nothing() {
        let (cap, note) = start_window_video(false, &Target::Window("0x10".into()), 30);
        assert!(cap.is_none());
        assert_eq!(note, None);
    }

    #[test]
    fn start_window_video_falls_back_with_a_line_off_windows() {
        let (cap, note) = start_window_video(true, &Target::Window("0x10".into()), 30);
        assert!(cap.is_none());
        let note = note.expect("nota");
        assert!(note.ends_with("se usa gdigrab"), "{note}");
    }
}
