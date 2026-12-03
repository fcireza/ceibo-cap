//! Audio del sistema en Windows: loopback WASAPI servido a ffmpeg por un socket local.
//!
//! `Loopback::start` abre un puerto en 127.0.0.1, captura la salida de audio predeterminada
//! y, cuando ffmpeg se conecta (`-i tcp://127.0.0.1:<puerto>`), le entrega PCM `f32le`.
//! Al soltar el `Loopback` se detiene la captura. En otros sistemas devuelve un error.
//!
//! Audio por app (experimental, ajuste `experimental`, apagado por defecto): con el ajuste
//! activo y una ventana o app de proceso conocido, `Loopback::start_source` intenta el loopback
//! de proceso de WASAPI (`ActivateAudioInterfaceAsync` sobre `VAD\\Process_Loopback` con
//! `PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE`): solo el audio de ese proceso y sus hijos.
//! La versión mínima de Windows NO está confirmada (el ejemplo ApplicationLoopback de Microsoft
//! pide la build 20348; notas anteriores decían Windows 10 2004): no se comprueba la versión, se
//! detecta en tiempo de ejecución (si la activación falla se vuelve al loopback de todo el
//! sistema, con una línea en el registro). Nunca se probó en un Windows real.

use crate::record::{SystemAudioInput, Target};
use crate::windows::WindowInfo;
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Cuánto espera a que ffmpeg se conecte antes de rendirse.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

pub struct Loopback {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
    input: SystemAudioInput,
}

impl Loopback {
    /// Datos que ffmpeg necesita para leer este audio.
    pub fn input(&self) -> SystemAudioInput {
        self.input
    }

    /// Empieza a capturar. Error si no hay dispositivo de salida o no se puede abrir.
    pub fn start() -> Result<Loopback, String> {
        Self::start_with(platform::capture)
    }

    /// Solo el audio del proceso `pid` y sus hijos (experimental; ver el encabezado del módulo).
    /// Error si el sistema no lo soporta o la activación falla.
    pub fn start_process(pid: u32) -> Result<Loopback, String> {
        Self::start_with(move |tx, fmt_tx, stop| {
            platform::capture_process(pid, tx, fmt_tx, stop);
        })
    }

    /// Arranca según `source`; el audio por app que falla vuelve al del sistema. Devuelve además
    /// una línea para el registro cuando se intentó el audio por app.
    pub fn start_source(source: AudioSource) -> (Result<Loopback, String>, Option<String>) {
        start_with_fallback(source, Self::start_process, Self::start)
    }

    fn start_with<F>(capture_fn: F) -> Result<Loopback, String>
    where
        F: FnOnce(Sender<Vec<f32>>, Sender<Result<(u32, u16), String>>, Arc<AtomicBool>)
            + Send
            + 'static,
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
        let (tx, rx) = mpsc::channel::<Vec<f32>>();
        let (fmt_tx, fmt_rx) = mpsc::channel::<Result<(u32, u16), String>>();

        let capture_stop = Arc::clone(&stop);
        let capture = std::thread::spawn(move || {
            capture_fn(tx, fmt_tx, capture_stop);
        });
        let (sample_rate, channels) = fmt_rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "la captura de audio del sistema no respondió".to_string())??;

        let writer_stop = Arc::clone(&stop);
        let writer = std::thread::spawn(move || serve(&listener, &rx, &writer_stop));
        Ok(Loopback {
            stop,
            threads: vec![capture, writer],
            input: SystemAudioInput {
                port,
                sample_rate,
                channels,
            },
        })
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

/// De dónde sale el «Audio del sistema» en Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioSource {
    /// Loopback de la salida predeterminada (todo el sistema): lo de siempre.
    System,
    /// Loopback de proceso: solo ese pid y sus hijos (experimental).
    Process(u32),
}

/// Audio por app solo con el ajuste experimental y un pid válido; si no, todo el sistema.
pub fn choose_audio_source(experimental: bool, pid: Option<u32>) -> AudioSource {
    match (experimental, pid) {
        (true, Some(pid)) if pid != 0 => AudioSource::Process(pid),
        _ => AudioSource::System,
    }
}

/// Proceso dueño de lo que se graba: la ventana (por id o, como acepta gdigrab, por título) o la
/// primera ventana con pid de la app de «Todas las ventanas». Pantalla completa: ninguno.
pub fn pid_for_target(target: &Target, app: Option<&str>, windows: &[WindowInfo]) -> Option<u32> {
    match target {
        Target::Screen => None,
        Target::Window(id) => windows
            .iter()
            .find(|w| w.id.eq_ignore_ascii_case(id))
            .or_else(|| windows.iter().find(|w| w.title == *id))
            .and_then(|w| w.pid),
        Target::AppArea(_) => {
            let app = app?;
            windows.iter().filter(|w| w.app == app).find_map(|w| w.pid)
        }
    }
}

/// Intenta el audio por app y, si falla, el del sistema; nunca deja la grabación sin el audio
/// que tendría hoy. El segundo valor es la línea para el registro (solo con audio por app).
pub fn start_with_fallback<T>(
    source: AudioSource,
    process: impl FnOnce(u32) -> Result<T, String>,
    system: impl FnOnce() -> Result<T, String>,
) -> (Result<T, String>, Option<String>) {
    match source {
        AudioSource::System => (system(), None),
        AudioSource::Process(pid) => match process(pid) {
            Ok(l) => (
                Ok(l),
                Some(format!(
                    "audio por app (experimental): solo el proceso {pid} y sus hijos"
                )),
            ),
            Err(e) => (
                system(),
                Some(format!(
                    "audio por app (experimental) no disponible ({e}); se usa el audio de todo el sistema"
                )),
            ),
        },
    }
}

/// Dispositivo virtual del loopback de proceso (`VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK`).
pub const PROCESS_LOOPBACK_DEVICE: &str = "VAD\\Process_Loopback";

/// `AUDIOCLIENT_ACTIVATION_PARAMS` en bytes: `ActivationType` = `PROCESS_LOOPBACK` (1),
/// `TargetProcessId`, `ProcessLoopbackMode` = `INCLUDE_TARGET_PROCESS_TREE` (0); 3 × 32 bits LE.
pub fn process_loopback_params(pid: u32) -> [u8; 12] {
    let mut b = [0u8; 12];
    b[0..4].copy_from_slice(&1i32.to_le_bytes());
    b[4..8].copy_from_slice(&pid.to_le_bytes());
    b[8..12].copy_from_slice(&0i32.to_le_bytes());
    b
}

/// Formato PCM pedido al loopback de proceso (no admite `GetMixFormat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PcmFormat {
    pub sample_rate: u32,
    pub channels: u16,
    pub bits: u16,
}

impl PcmFormat {
    pub fn block_align(&self) -> u16 {
        self.channels * self.bits / 8
    }
    pub fn avg_bytes_per_sec(&self) -> u32 {
        self.sample_rate * u32::from(self.block_align())
    }
}

/// El mismo formato que usa el ejemplo ApplicationLoopback de Microsoft: PCM 16 bits, 44,1 kHz, estéreo.
pub const PROCESS_CAPTURE_FORMAT: PcmFormat = PcmFormat {
    sample_rate: 44_100,
    channels: 2,
    bits: 16,
};

/// PCM 16 bits LE a `f32` (lo que se sirve a ffmpeg); un byte suelto al final se ignora.
pub fn pcm16_le_to_f32(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0)
        .collect()
}

/// Cuadros de silencio a agregar para no desfasar el audio del video: el loopback de proceso
/// no entrega paquetes mientras la app no suena. Solo si el atraso supera `threshold`.
pub fn silence_frames_to_pad(
    elapsed: Duration,
    sample_rate: u32,
    frames_sent: u64,
    threshold: Duration,
) -> u64 {
    let expected = elapsed.as_millis() as u64 * u64::from(sample_rate) / 1000;
    let gap = expected.saturating_sub(frames_sent);
    let min = threshold.as_millis() as u64 * u64::from(sample_rate) / 1000;
    if gap > min {
        gap
    } else {
        0
    }
}

/// Espera la conexión de ffmpeg y le escribe las muestras. Descarta lo capturado antes de
/// conectarse para que el audio quede alineado con el video.
fn serve(listener: &TcpListener, rx: &Receiver<Vec<f32>>, stop: &AtomicBool) {
    let started = Instant::now();
    let mut stream: Option<TcpStream> = None;
    while !stop.load(Ordering::SeqCst) {
        if stream.is_none() {
            match listener.accept() {
                Ok((s, _)) => {
                    while rx.try_recv().is_ok() {}
                    let _ = s.set_nodelay(true);
                    stream = Some(s);
                }
                Err(_) if started.elapsed() > CONNECT_TIMEOUT => return,
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
            continue;
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(samples) => {
                let bytes = to_le_bytes(&samples);
                let failed = stream
                    .as_mut()
                    .is_some_and(|s| s.write_all(&bytes).is_err());
                if failed {
                    return; // ffmpeg cerró la conexión: la grabación terminó.
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// PCM `f32le`: lo que declara el comando de ffmpeg (`-f f32le`).
pub fn to_le_bytes(samples: &[f32]) -> Vec<u8> {
    samples.iter().flat_map(|s| s.to_le_bytes()).collect()
}

#[cfg(windows)]
mod platform {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{SampleFormat, StreamConfig};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::Sender;
    use std::sync::Arc;
    use std::time::Duration;

    /// Captura la salida predeterminada (loopback WASAPI) y también reproduce silencio:
    /// sin algo sonando, WASAPI no entrega paquetes y el audio se desfasaría del video.
    pub fn capture(
        tx: Sender<Vec<f32>>,
        fmt_tx: Sender<Result<(u32, u16), String>>,
        stop: Arc<AtomicBool>,
    ) {
        let host = cpal::default_host();
        let Some(device) = host.default_output_device() else {
            let _ = fmt_tx.send(Err("no hay un dispositivo de salida de audio".into()));
            return;
        };
        let supported = match device.default_output_config() {
            Ok(c) => c,
            Err(e) => {
                let _ = fmt_tx.send(Err(format!("no se pudo leer el formato de audio: {e}")));
                return;
            }
        };
        let format = supported.sample_format();
        let config: StreamConfig = supported.config();
        let err_fn = |e| eprintln!("ceibo: error de audio del sistema: {e}");
        let input = match format {
            SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _| {
                    let _ = tx.send(data.to_vec());
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &config,
                move |data: &[i16], _| {
                    let _ = tx.send(data.iter().map(|s| f32::from(*s) / 32768.0).collect());
                },
                err_fn,
                None,
            ),
            other => {
                let _ = fmt_tx.send(Err(format!("formato de audio no soportado: {other:?}")));
                return;
            }
        };
        let input = match input {
            Ok(s) => s,
            Err(e) => {
                let _ = fmt_tx.send(Err(format!(
                    "no se pudo capturar el audio del sistema: {e}"
                )));
                return;
            }
        };
        // Silencio de salida para mantener vivo el loopback; si falla, se sigue sin él.
        let silence = match format {
            SampleFormat::F32 => device.build_output_stream(
                &config,
                |data: &mut [f32], _| data.fill(0.0),
                |_| {},
                None,
            ),
            _ => device.build_output_stream(
                &config,
                |data: &mut [i16], _| data.fill(0),
                |_| {},
                None,
            ),
        };
        if let Err(e) = input.play() {
            let _ = fmt_tx.send(Err(format!("no se pudo iniciar el audio del sistema: {e}")));
            return;
        }
        if let Ok(s) = &silence {
            let _ = s.play();
        }
        let _ = fmt_tx.send(Ok((config.sample_rate.0, config.channels)));
        while !stop.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Loopback de proceso de WASAPI (experimental); ver `process_com`.
    pub fn capture_process(
        pid: u32,
        tx: Sender<Vec<f32>>,
        fmt_tx: Sender<Result<(u32, u16), String>>,
        stop: Arc<AtomicBool>,
    ) {
        super::process_com::capture(pid, tx, fmt_tx, stop);
    }
}

/// Loopback de proceso de WASAPI por COM (experimental, nunca probado en un Windows real; solo
/// verificado con `cargo check --target x86_64-pc-windows-msvc`).
///
/// Excepción deliberada y local a la política del workspace (`unsafe_code = "forbid"`): COM no se
/// puede usar sin `unsafe` y cpal 0.15 no expone el loopback de proceso. ceibo-core baja la regla a
/// "deny" y solo este módulo la permite; una prueba impide que `unsafe` aparezca en otro lugar.
/// Cualquier otro uso de `unsafe` debe pedirse aparte.
#[cfg(windows)]
#[allow(unsafe_code)]
mod process_com {
    use super::{
        pcm16_le_to_f32, process_loopback_params, silence_frames_to_pad, PROCESS_CAPTURE_FORMAT,
    };
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::mpsc::Sender;
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use windows::core::{imp, IUnknown, IUnknown_Vtbl, Interface, GUID, HRESULT, PROPVARIANT};
    use windows::Win32::Foundation::{CloseHandle, E_NOINTERFACE, HANDLE, S_OK, WAIT_OBJECT_0};
    use windows::Win32::Media::Audio::{
        ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
        IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Vtbl,
        IAudioCaptureClient, IAudioClient, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVEFORMATEX,
        WAVE_FORMAT_PCM,
    };
    use windows::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, IAgileObject, COINIT_MULTITHREADED,
    };
    use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};

    // Mismo diseño que `process_loopback_params` (probado en todos los sistemas).
    const _: () = assert!(
        std::mem::size_of::<windows::Win32::Media::Audio::AUDIOCLIENT_ACTIVATION_PARAMS>() == 12
    );

    /// Sin paquetes por más de esto (la app no suena), se rellena con silencio.
    const GAP: Duration = Duration::from_millis(100);
    const VT_BLOB: u16 = 65;

    /// Cualquier fallo antes de empezar se informa por `fmt_tx` y quien llama vuelve al loopback
    /// de todo el sistema.
    pub fn capture(
        pid: u32,
        tx: Sender<Vec<f32>>,
        fmt_tx: Sender<Result<(u32, u16), String>>,
        stop: Arc<AtomicBool>,
    ) {
        // SAFETY: inicializa COM (MTA) en este hilo propio de captura; se cierra abajo solo si
        // tuvo éxito, después de soltar todos los objetos COM creados en `open`/`pump`.
        let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        match open(pid) {
            Ok((client, capture)) => {
                let f = PROCESS_CAPTURE_FORMAT;
                let _ = fmt_tx.send(Ok((f.sample_rate, f.channels)));
                pump(&capture, &tx, &stop);
                // SAFETY: `client` es un IAudioClient válido e iniciado de este hilo.
                let _ = unsafe { client.Stop() };
            }
            Err(e) => {
                let _ = fmt_tx.send(Err(e));
            }
        }
        if com.is_ok() {
            // SAFETY: equilibra el `CoInitializeEx` exitoso; los objetos COM ya se soltaron.
            unsafe { CoUninitialize() };
        }
    }

    /// Objeto COM mínimo para `ActivateAudioInterfaceAsync`: avisa con un evento. Es ágil
    /// (`IAgileObject`), lo que la API exige. Hecho a mano para no sumar `windows-implement`.
    #[repr(C)]
    struct Handler {
        vtbl: *const IActivateAudioInterfaceCompletionHandler_Vtbl,
        refs: AtomicU32,
        event: HANDLE,
    }

    static VTBL: IActivateAudioInterfaceCompletionHandler_Vtbl =
        IActivateAudioInterfaceCompletionHandler_Vtbl {
            base__: IUnknown_Vtbl {
                QueryInterface: query_interface,
                AddRef: add_ref,
                Release: release,
            },
            ActivateCompleted: activate_completed,
        };

    // SAFETY (las cuatro funciones del vtable): COM solo las llama con `this` = el puntero de un
    // `Handler` creado con `Box::into_raw` en `open`, vivo mientras `refs` > 0; `iid` y `out`
    // vienen del que llama (se comprueba que no sean nulos).
    unsafe extern "system" fn query_interface(
        this: *mut c_void,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> HRESULT {
        if out.is_null() || iid.is_null() {
            return E_NOINTERFACE;
        }
        // SAFETY: ver arriba; `iid` no es nulo.
        let iid = unsafe { *iid };
        if iid == IUnknown::IID
            || iid == IAgileObject::IID
            || iid == IActivateAudioInterfaceCompletionHandler::IID
        {
            // SAFETY: `this` es un Handler vivo; `out` no es nulo.
            unsafe {
                add_ref(this);
                *out = this;
            }
            S_OK
        } else {
            // SAFETY: `out` no es nulo.
            unsafe { *out = std::ptr::null_mut() };
            E_NOINTERFACE
        }
    }

    unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
        // SAFETY: `this` es un Handler vivo (ver arriba).
        let h = unsafe { &*(this as *const Handler) };
        h.refs.fetch_add(1, Ordering::SeqCst) + 1
    }

    unsafe extern "system" fn release(this: *mut c_void) -> u32 {
        // SAFETY: `this` es un Handler vivo (ver arriba).
        let left = unsafe { &*(this as *const Handler) }
            .refs
            .fetch_sub(1, Ordering::SeqCst)
            - 1;
        if left == 0 {
            // SAFETY: última referencia: nadie más usa el Box; se libera una sola vez y con él
            // se cierra el evento (así un aviso tardío nunca usa un evento cerrado).
            let h = unsafe { Box::from_raw(this as *mut Handler) };
            // SAFETY: `event` lo creó `CreateEventW` en `open` y solo se cierra aquí.
            let _ = unsafe { CloseHandle(h.event) };
        }
        left
    }

    unsafe extern "system" fn activate_completed(this: *mut c_void, _op: *mut c_void) -> HRESULT {
        // SAFETY: `this` es un Handler vivo cuyo evento sigue abierto (se cierra en `release`).
        let _ = unsafe { SetEvent((*(this as *const Handler)).event) };
        S_OK
    }

    fn err(what: &str, e: windows::core::Error) -> String {
        format!("{what}: {e}")
    }

    /// Activa el cliente de audio del loopback de proceso y lo inicia. Requiere COM iniciado
    /// en el hilo (lo hace `capture`).
    fn open(pid: u32) -> Result<(IAudioClient, IAudioCaptureClient), String> {
        // SAFETY: evento anónimo de reinicio automático; su dueño pasa a ser el Handler.
        let event =
            unsafe { CreateEventW(None, false, false, None) }.map_err(|e| err("evento", e))?;
        let raw_handler = Box::into_raw(Box::new(Handler {
            vtbl: &VTBL,
            refs: AtomicU32::new(1),
            event,
        }));
        // SAFETY: `raw_handler` es un objeto COM válido (vtable estático, primer campo) con
        // una referencia que pasa a ser de `handler`; al soltarlo se llama `release`.
        let handler: IActivateAudioInterfaceCompletionHandler =
            unsafe { Interface::from_raw(raw_handler as *mut c_void) };
        let mut params = process_loopback_params(pid);
        // SAFETY: PROPVARIANT es POD; todo en cero es VT_EMPTY válido.
        let mut raw: imp::PROPVARIANT = unsafe { std::mem::zeroed() };
        raw.Anonymous.Anonymous.vt = VT_BLOB;
        raw.Anonymous.Anonymous.Anonymous.blob = imp::BLOB {
            cbSize: params.len() as u32,
            pBlobData: params.as_mut_ptr(),
        };
        // `PROPVARIANT` es `repr(transparent)` sobre `imp::PROPVARIANT`; nunca se suelta (el blob
        // vive en la pila, `PropVariantClear` no debe liberarlo).
        let pv = &raw as *const imp::PROPVARIANT as *const PROPVARIANT;
        // SAFETY: `pv` y `params` siguen vivos durante la llamada (la API copia los parámetros
        // antes de volver); `handler` es un objeto COM ágil válido.
        let op: IActivateAudioInterfaceAsyncOperation = unsafe {
            ActivateAudioInterfaceAsync(
                VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
                &IAudioClient::IID,
                Some(pv),
                &handler,
            )
        }
        .map_err(|e| err("no soportado en este Windows", e))?;
        // SAFETY: `event` sigue abierto: `handler` conserva su referencia hasta el final.
        if unsafe { WaitForSingleObject(event, 5000) } != WAIT_OBJECT_0 {
            return Err("la activación no respondió".into());
        }
        let mut hr = S_OK;
        let mut unk: Option<IUnknown> = None;
        // SAFETY: la operación terminó (evento señalado); punteros de salida válidos.
        unsafe { op.GetActivateResult(&mut hr, &mut unk) }.map_err(|e| err("activación", e))?;
        hr.ok().map_err(|e| err("activación rechazada", e))?;
        let client: IAudioClient = unk
            .ok_or("activación sin cliente de audio")?
            .cast()
            .map_err(|e| err("cliente de audio", e))?;
        let f = PROCESS_CAPTURE_FORMAT;
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: f.channels,
            nSamplesPerSec: f.sample_rate,
            nAvgBytesPerSec: f.avg_bytes_per_sec(),
            nBlockAlign: f.block_align(),
            wBitsPerSample: f.bits,
            cbSize: 0,
        };
        // SAFETY: `client` es válido; `format` vive durante la llamada. 200 ms de búfer (100 ns).
        unsafe {
            client.Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK,
                2_000_000,
                0,
                &format,
                None,
            )
        }
        .map_err(|e| err("no se pudo iniciar el loopback de proceso", e))?;
        // SAFETY: `client` inicializado.
        let capture: IAudioCaptureClient =
            unsafe { client.GetService() }.map_err(|e| err("servicio de captura", e))?;
        // SAFETY: `client` inicializado.
        unsafe { client.Start() }.map_err(|e| err("inicio", e))?;
        Ok((client, capture))
    }

    /// Lee paquetes hasta `stop`; rellena con silencio cuando la app no suena.
    fn pump(capture: &IAudioCaptureClient, tx: &Sender<Vec<f32>>, stop: &AtomicBool) {
        let f = PROCESS_CAPTURE_FORMAT;
        let block = usize::from(f.block_align());
        let channels = usize::from(f.channels);
        let started = Instant::now();
        let mut sent: u64 = 0;
        while !stop.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(10));
            let mut got = false;
            // SAFETY: `capture` es válido mientras el cliente está iniciado (este hilo).
            while let Ok(n) = unsafe { capture.GetNextPacketSize() } {
                if n == 0 {
                    break;
                }
                let mut data: *mut u8 = std::ptr::null_mut();
                let mut frames = 0u32;
                let mut flags = 0u32;
                // SAFETY: punteros de salida válidos; el búfer se libera con `ReleaseBuffer`.
                if unsafe { capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None) }
                    .is_err()
                {
                    break;
                }
                let silent = flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0;
                let samples = if silent || data.is_null() {
                    vec![0.0; frames as usize * channels]
                } else {
                    // SAFETY: WASAPI entrega `frames` cuadros de `block` bytes en el formato
                    // pedido; el puntero es válido hasta `ReleaseBuffer`, y se copia antes.
                    let bytes =
                        unsafe { std::slice::from_raw_parts(data, frames as usize * block) };
                    pcm16_le_to_f32(bytes)
                };
                // SAFETY: libera el búfer obtenido arriba con la misma cantidad de cuadros.
                let _ = unsafe { capture.ReleaseBuffer(frames) };
                sent += u64::from(frames);
                got = true;
                let _ = tx.send(samples);
            }
            if !got {
                let pad = silence_frames_to_pad(started.elapsed(), f.sample_rate, sent, GAP);
                if pad > 0 {
                    sent += pad;
                    let _ = tx.send(vec![0.0; pad as usize * channels]);
                }
            }
        }
    }
}
// fin de process_com

#[cfg(not(windows))]
mod platform {
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::Sender;
    use std::sync::Arc;

    pub fn capture(
        _tx: Sender<Vec<f32>>,
        fmt_tx: Sender<Result<(u32, u16), String>>,
        _stop: Arc<AtomicBool>,
    ) {
        let _ = fmt_tx.send(Err(
            "el audio del sistema por loopback es solo de Windows".into()
        ));
    }

    pub fn capture_process(
        _pid: u32,
        tx: Sender<Vec<f32>>,
        fmt_tx: Sender<Result<(u32, u16), String>>,
        stop: Arc<AtomicBool>,
    ) {
        capture(tx, fmt_tx, stop);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    use crate::record::Target;
    use crate::windows::WindowInfo;

    fn win(id: &str, app: &str, title: &str, pid: Option<u32>) -> WindowInfo {
        WindowInfo {
            id: id.into(),
            app: app.into(),
            title: title.into(),
            geometry: None,
            pid,
        }
    }

    #[test]
    fn flag_off_always_uses_the_system_loopback() {
        assert_eq!(choose_audio_source(false, Some(42)), AudioSource::System);
        assert_eq!(choose_audio_source(false, None), AudioSource::System);
    }

    #[test]
    fn unknown_or_invalid_pid_uses_the_system_loopback() {
        assert_eq!(choose_audio_source(true, None), AudioSource::System);
        assert_eq!(choose_audio_source(true, Some(0)), AudioSource::System);
    }

    #[test]
    fn flag_and_pid_use_the_process_loopback() {
        assert_eq!(
            choose_audio_source(true, Some(42)),
            AudioSource::Process(42)
        );
    }

    #[test]
    fn pid_comes_from_the_recorded_window_or_app() {
        let list = [
            win("0x000A0B2C", "Firefox", "Docs", Some(7)),
            win("0x000A0B2D", "Notas", "Hoja", None),
            win("0x000A0B2E", "Firefox", "Otra", Some(8)),
        ];
        let w = |id: &str| Target::Window(id.into());
        assert_eq!(pid_for_target(&w("0x000A0B2C"), None, &list), Some(7));
        // gdigrab también acepta el título como destino.
        assert_eq!(pid_for_target(&w("Otra"), None, &list), Some(8));
        assert_eq!(pid_for_target(&w("0x000A0B2D"), None, &list), None);
        assert_eq!(pid_for_target(&w("0xDEAD"), None, &list), None);
        let area = Target::AppArea(crate::windows::Rect {
            x: 0,
            y: 0,
            width: 2,
            height: 2,
        });
        assert_eq!(pid_for_target(&area, Some("Firefox"), &list), Some(7));
        assert_eq!(pid_for_target(&area, Some("Notas"), &list), None);
        assert_eq!(pid_for_target(&area, None, &list), None);
        assert_eq!(
            pid_for_target(&Target::Screen, Some("Firefox"), &list),
            None
        );
    }

    #[test]
    fn system_source_never_tries_the_process_loopback() {
        let (r, note) = start_with_fallback(
            AudioSource::System,
            |_| -> Result<&str, String> { panic!("no process loopback") },
            || Ok("system"),
        );
        assert_eq!(r, Ok("system"));
        assert_eq!(note, None);
    }

    #[test]
    fn process_source_uses_the_process_loopback_when_it_works() {
        let (r, note) =
            start_with_fallback(AudioSource::Process(42), Ok, || -> Result<u32, String> {
                panic!("no system")
            });
        assert_eq!(r, Ok(42));
        assert_eq!(
            note.as_deref(),
            Some("audio por app (experimental): solo el proceso 42 y sus hijos")
        );
    }

    #[test]
    fn unsupported_process_loopback_falls_back_to_the_system_loopback() {
        let (r, note) = start_with_fallback(
            AudioSource::Process(42),
            |_| -> Result<&str, String> { Err("no soportado".into()) },
            || Ok("system"),
        );
        assert_eq!(r, Ok("system"));
        assert_eq!(
            note.as_deref(),
            Some("audio por app (experimental) no disponible (no soportado); se usa el audio de todo el sistema")
        );
        // Si también falla el del sistema, el error es el del sistema (como hoy).
        let (r, _) = start_with_fallback(
            AudioSource::Process(42),
            |_| -> Result<(), String> { Err("x".into()) },
            || Err("sin salida".into()),
        );
        assert_eq!(r, Err("sin salida".to_string()));
    }

    #[test]
    fn activation_params_match_the_windows_layout() {
        // AUDIOCLIENT_ACTIVATION_PARAMS: ActivationType (PROCESS_LOOPBACK = 1), TargetProcessId,
        // ProcessLoopbackMode (INCLUDE_TARGET_PROCESS_TREE = 0), little-endian, 12 bytes.
        assert_eq!(
            process_loopback_params(0x0102_0304),
            [1, 0, 0, 0, 4, 3, 2, 1, 0, 0, 0, 0]
        );
        assert_eq!(PROCESS_LOOPBACK_DEVICE, "VAD\\Process_Loopback");
    }

    #[test]
    fn capture_format_is_16_bit_pcm_like_the_microsoft_sample() {
        let f = PROCESS_CAPTURE_FORMAT;
        assert_eq!((f.sample_rate, f.channels, f.bits), (44_100, 2, 16));
        assert_eq!(f.block_align(), 4);
        assert_eq!(f.avg_bytes_per_sec(), 176_400);
    }

    #[test]
    fn pcm16_bytes_become_f32_samples() {
        assert_eq!(
            pcm16_le_to_f32(&[0x00, 0x80, 0x00, 0x40, 0xff, 0x7f, 0x00, 0x00, 0x01]),
            vec![-1.0, 0.5, 32767.0 / 32768.0, 0.0]
        );
    }

    #[test]
    fn silence_pads_only_a_real_gap() {
        let ms = Duration::from_millis;
        // 1 s a 1000 Hz con 990 cuadros enviados: 10 ms de atraso, menos que el umbral.
        assert_eq!(silence_frames_to_pad(ms(1000), 1000, 990, ms(100)), 0);
        // Sin paquetes (app en silencio): rellena todo el atraso.
        assert_eq!(silence_frames_to_pad(ms(1000), 1000, 500, ms(100)), 500);
        // Adelantado: nada.
        assert_eq!(silence_frames_to_pad(ms(100), 1000, 500, ms(100)), 0);
    }

    /// `unsafe` solo dentro de `process_com` (excepción local a `forbid`); en ningún otro
    /// archivo de ceibo-core, fuera de comentarios `//`.
    #[test]
    fn unsafe_only_in_the_process_loopback_module() {
        let needle = concat!("un", "safe");
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut stack = vec![src];
        let mut bad = Vec::new();
        while let Some(dir) = stack.pop() {
            for e in std::fs::read_dir(&dir).expect("dir").flatten() {
                let path = e.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().and_then(|x| x.to_str()) != Some("rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).expect("read");
                let is_loopback = path.file_name().and_then(|n| n.to_str()) == Some("loopback.rs");
                let mut inside = false;
                for (i, line) in text.lines().enumerate() {
                    if is_loopback && line.starts_with("mod process_com {") {
                        inside = true;
                    }
                    if is_loopback && line == "// fin de process_com" {
                        inside = false;
                    }
                    let code = line.split("//").next().unwrap_or("");
                    let word = code.match_indices(needle).any(|(at, _)| {
                        let ident = |c: char| c.is_alphanumeric() || c == '_';
                        let before = code[..at].chars().next_back().is_some_and(ident);
                        let after = code[at + needle.len()..].chars().next().is_some_and(ident);
                        !before && !after
                    });
                    if word && !inside {
                        bad.push(format!("{}:{}", path.display(), i + 1));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:?}");
    }

    #[cfg(not(windows))]
    #[test]
    fn process_source_outside_windows_falls_back_and_keeps_todays_error() {
        let (r, note) = Loopback::start_source(AudioSource::Process(42));
        assert!(r.err().expect("error").contains("solo de Windows"));
        assert!(note
            .expect("nota")
            .contains("se usa el audio de todo el sistema"));
        let (r, note) = Loopback::start_source(AudioSource::System);
        assert!(r.err().expect("error").contains("solo de Windows"));
        assert_eq!(note, None);
    }

    #[test]
    fn samples_are_little_endian_f32() {
        assert_eq!(to_le_bytes(&[1.0, -0.5]), [0, 0, 128, 63, 0, 0, 0, 191]);
    }

    #[cfg(not(windows))]
    #[test]
    fn start_reports_an_error_outside_windows() {
        let e = Loopback::start().err().expect("error");
        assert!(e.contains("solo de Windows"), "{e}");
    }

    #[test]
    fn serve_streams_samples_after_connect_and_drops_the_backlog() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        listener.set_nonblocking(true).expect("nb");
        let port = listener.local_addr().expect("addr").port();
        let (tx, rx) = mpsc::channel::<Vec<f32>>();
        let stop = Arc::new(AtomicBool::new(false));
        tx.send(vec![9.0]).expect("backlog");
        let s2 = Arc::clone(&stop);
        let t = std::thread::spawn(move || serve(&listener, &rx, &s2));
        let mut conn = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        std::thread::sleep(Duration::from_millis(150));
        tx.send(vec![1.0]).expect("send");
        let mut buf = [0u8; 4];
        conn.set_read_timeout(Some(Duration::from_secs(3)))
            .expect("rt");
        conn.read_exact(&mut buf).expect("read");
        assert_eq!(buf, 1.0f32.to_le_bytes());
        stop.store(true, Ordering::SeqCst);
        t.join().expect("join");
    }
}
