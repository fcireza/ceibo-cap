//! Experimental (Linux X11, flag `experimental`): audio de UNA app en vez de todo el monitor.
//!
//! Decisión (T3 de `odd/tasks/experimental-parity.md`): opción (A), captura por flujo.
//! Se busca con `pactl list sink-inputs` la entrada de sumidero (sink-input) cuyo
//! `application.process.id` es el pid de la ventana (`_NET_WM_PID`) o un descendiente suyo, se la
//! graba con `parec --monitor-stream=<índice>` y su PCM (f32le, 48 kHz, estéreo) se sirve a ffmpeg
//! por un socket Unix local. El socket vive en un directorio `0700` y es `0600`, así que solo el mismo
//! usuario puede conectarse (un puerto TCP lo vería cualquier proceso local y ffmpeg no puede
//! presentar una contraseña por TCP).
//!
//! Compromiso frente a (B) (sumidero nulo + `move-sink-input`): (A) no toca el ruteo de audio del
//! usuario, así que no hay nada que restaurar al detener ni tras un cuelgue; un `parec` huérfano
//! solo deja de leer. A cambio: la app tiene que estar sonando al empezar (si no hay flujo se graba
//! todo el monitor), un flujo que se cierra y se vuelve a abrir (otra canción en algunos
//! reproductores) no se sigue (desde ahí se graba silencio), y se toma un solo flujo por grabación.
//! `pw-record --target` no se usa: apunta a nodos de PipeWire (ids distintos de los índices de
//! Pulse) y `parec` funciona igual sobre PulseAudio y sobre PipeWire (`pipewire-pulse`), con un
//! único parser.
//!
//! Con el flag apagado, sin pid, sin flujo, sin `pactl`/`parec` o ante cualquier error, se graba
//! EXACTAMENTE como siempre (`-f pulse -i @DEFAULT_MONITOR@`) y se deja una línea de registro.
//! Nada de esto corrió en un escritorio Linux real (PulseAudio ni PipeWire); las salidas de
//! `pactl` de las pruebas están escritas a partir de la documentación, no capturadas.

#[cfg(unix)]
use crate::record::AudioEndpoint;
use crate::record::{SystemAudioInput, Target};
use crate::windows::WindowInfo;
use std::ffi::OsString;
use std::io::Read;
#[cfg(unix)]
use std::io::Write;
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
#[cfg(unix)]
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
#[cfg(unix)]
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: u16 = 2;
/// Bytes por cuadro: 2 canales × f32.
const FRAME: usize = 8;
const BYTES_PER_SEC: u64 = SAMPLE_RATE as u64 * FRAME as u64;
/// Sin datos de `parec` durante más que esto (flujo pausado o cerrado), se rellena con silencio
/// para que ffmpeg no se quede esperando el audio.
const SLACK: Duration = Duration::from_millis(200);
/// Plazo de cada escritura al socket antes de volver a mirar si hay que parar.
#[cfg(unix)]
const WRITE_SLICE: Duration = Duration::from_millis(100);
#[cfg(unix)]
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// Plazo duro de cada proceso externo del arranque (`pactl`, listado de ventanas): pasado esto se
/// mata y se graba todo el monitor, para que un PulseAudio colgado nunca impida grabar.
pub const SETUP_DEADLINE: Duration = Duration::from_secs(2);

/// Una entrada de `pactl list sink-inputs` (con `LC_ALL=C`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SinkInput {
    pub index: u32,
    pub pid: Option<u32>,
    pub corked: bool,
}

/// Lee la salida de `LC_ALL=C pactl list sink-inputs`. Cada bloque empieza con
/// `Sink Input #N` en la columna 0; `Corked: yes|no` y la propiedad
/// `application.process.id = "PID"` van indentadas. Bloques sin índice válido se omiten.
pub fn parse_sink_inputs(text: &str) -> Vec<SinkInput> {
    let mut out: Vec<SinkInput> = Vec::new();
    let mut current: Option<SinkInput> = None;
    for line in text.lines() {
        if !line.starts_with(char::is_whitespace) && !line.trim().is_empty() {
            out.extend(current.take());
            current = line
                .split_once('#')
                .and_then(|(_, n)| n.trim().parse::<u32>().ok())
                .map(|index| SinkInput {
                    index,
                    pid: None,
                    corked: false,
                });
            continue;
        }
        let Some(cur) = current.as_mut() else {
            continue;
        };
        let t = line.trim();
        if let Some(v) = t.strip_prefix("Corked:") {
            cur.corked = v.trim() == "yes";
        } else if let Some((k, v)) = t.split_once('=') {
            if k.trim() == "application.process.id" {
                cur.pid = v
                    .trim()
                    .trim_matches('"')
                    .parse::<u32>()
                    .ok()
                    .filter(|&p| p > 0);
            }
        }
    }
    out.extend(current);
    out
}

/// El padre según `/proc/PID/stat` (el cuarto campo, después del nombre entre paréntesis).
pub fn parse_stat_ppid(text: &str) -> Option<u32> {
    let rest = &text[text.rfind(')')? + 1..];
    rest.split_whitespace().nth(1)?.parse().ok()
}

/// ¿`pid` es uno de `roots` o desciende de alguno? (Navegadores: el audio sale de un proceso hijo.)
pub fn is_same_or_descendant(
    pid: u32,
    roots: &[u32],
    parent_of: impl Fn(u32) -> Option<u32>,
) -> bool {
    let mut p = pid;
    for _ in 0..64 {
        if roots.contains(&p) {
            return true;
        }
        match parent_of(p) {
            Some(pp) if pp > 1 && pp != p => p = pp,
            _ => return false,
        }
    }
    false
}

/// El flujo a grabar: el primero que suena (no pausado) de esos procesos y, si todos están
/// pausados, el primero.
pub fn choose_stream(
    inputs: &[SinkInput],
    pids: &[u32],
    parent_of: impl Fn(u32) -> Option<u32>,
) -> Option<u32> {
    let mine: Vec<&SinkInput> = inputs
        .iter()
        .filter(|s| {
            s.pid
                .is_some_and(|p| is_same_or_descendant(p, pids, &parent_of))
        })
        .collect();
    mine.iter()
        .find(|s| !s.corked)
        .or(mine.first())
        .map(|s| s.index)
}

/// Pids de las ventanas grabadas: la ventana elegida o todas las de la app (sin distinguir
/// mayúsculas). La pantalla completa no tiene app.
pub fn target_pids(windows: &[WindowInfo], target: &Target, app_name: Option<&str>) -> Vec<u32> {
    let mut out: Vec<u32> = match (target, app_name) {
        (Target::Window(id), _) => windows
            .iter()
            .filter(|w| &w.id == id)
            .filter_map(|w| w.pid)
            .collect(),
        (Target::AppArea(_), Some(name)) => windows
            .iter()
            .filter(|w| w.app.trim().eq_ignore_ascii_case(name.trim()))
            .filter_map(|w| w.pid)
            .collect(),
        _ => Vec::new(),
    };
    out.sort_unstable();
    out.dedup();
    out
}

/// Por qué se graba todo el monitor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fallback {
    FlagOff,
    NoSystemAudio,
    WholeScreen,
    NoPid,
    ToolMissing(&'static str),
    PactlFailed(String),
    PactlTimeout,
    WindowsTimeout,
    NoStream,
    CaptureFailed(String),
}

/// Lo que se decide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    AppStream(u32),
    WholeMonitor(Fallback),
}

/// La línea de registro de la decisión (`None` con el flag apagado: comportamiento de siempre).
pub fn log_line(d: &Decision) -> Option<String> {
    let why = match d {
        Decision::AppStream(i) => {
            return Some(format!(
                "Audio por app (experimental): se graba solo el flujo {i} de la app (parec --monitor-stream)."
            ))
        }
        Decision::WholeMonitor(Fallback::FlagOff | Fallback::NoSystemAudio) => return None,
        Decision::WholeMonitor(f) => match f {
            Fallback::WholeScreen => "se graba la pantalla completa".to_string(),
            Fallback::NoPid => "no se conoce el proceso de la ventana (_NET_WM_PID)".to_string(),
            Fallback::ToolMissing(t) => format!("falta {t} (paquete pulseaudio-utils)"),
            Fallback::PactlFailed(e) => format!("pactl falló: {e}"),
            Fallback::PactlTimeout => "pactl no respondió".to_string(),
            Fallback::WindowsTimeout => "el listado de ventanas no respondió".to_string(),
            Fallback::NoStream => "la app no está reproduciendo audio al empezar".to_string(),
            Fallback::CaptureFailed(e) => format!("no se pudo iniciar parec: {e}"),
            Fallback::FlagOff | Fallback::NoSystemAudio => unreachable!(),
        },
    };
    Some(format!(
        "Audio por app (experimental): {why}; se graba todo el audio del sistema."
    ))
}

/// Decisión pura previa a buscar flujos.
pub fn precheck(
    experimental: bool,
    system_audio: bool,
    target: &Target,
    pids: &[u32],
    has_tool: impl Fn(&str) -> bool,
) -> Result<(), Fallback> {
    if !experimental {
        return Err(Fallback::FlagOff);
    }
    if !system_audio {
        return Err(Fallback::NoSystemAudio);
    }
    if *target == Target::Screen {
        return Err(Fallback::WholeScreen);
    }
    if pids.is_empty() {
        return Err(Fallback::NoPid);
    }
    for t in ["pactl", "parec"] {
        if !has_tool(t) {
            return Err(Fallback::ToolMissing(t));
        }
    }
    Ok(())
}

pub fn pactl_args() -> Vec<String> {
    vec!["list".into(), "sink-inputs".into()]
}

pub fn parec_args(index: u32) -> Vec<String> {
    vec![
        format!("--monitor-stream={index}"),
        "--format=float32le".into(),
        format!("--rate={SAMPLE_RATE}"),
        format!("--channels={CHANNELS}"),
        "--raw".into(),
    ]
}

/// Bytes de silencio a enviar ahora: si lo enviado quedó más de `SLACK` detrás del reloj, lo que
/// falta, en cuadros enteros.
pub fn silence_bytes(elapsed: Duration, sent: u64) -> u64 {
    let expected = (elapsed.as_secs_f64() * BYTES_PER_SEC as f64) as u64;
    let slack = (SLACK.as_secs_f64() * BYTES_PER_SEC as f64) as u64;
    if sent + slack >= expected {
        return 0;
    }
    let missing = expected - sent;
    missing - missing % FRAME as u64
}

/// Programas que se lanzan (por nombre, en el `PATH`; las pruebas pasan rutas a binarios falsos).
#[derive(Debug, Clone)]
pub struct Tools {
    pub pactl: OsString,
    pub parec: OsString,
}

impl Tools {
    pub fn system() -> Self {
        Self {
            pactl: "pactl".into(),
            parec: "parec".into(),
        }
    }
}

enum RunError {
    Failed(String),
    Timeout,
}

/// Ejecuta `cmd` con plazo duro: al vencer lo mata y lo recoge. La lectura va en un hilo aparte
/// (si un nieto hereda la tubería, ese hilo se abandona en vez de bloquear).
fn run_with_deadline(mut cmd: Command, deadline: Duration) -> Result<String, RunError> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| RunError::Failed(e.to_string()))?;
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(RunError::Failed("sin salida".into()));
    };
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        let _ = tx.send(buf);
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunError::Timeout);
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunError::Failed(e.to_string()));
            }
        }
    };
    let left = deadline.saturating_sub(start.elapsed());
    let bytes = rx
        .recv_timeout(left.max(Duration::from_millis(100)))
        .map_err(|_| RunError::Timeout)?;
    if !status.success() {
        return Err(RunError::Failed(format!("terminó con {status}")));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn run_pactl(tools: &Tools, deadline: Duration) -> Result<String, RunError> {
    let mut cmd = Command::new(&tools.pactl);
    cmd.args(pactl_args()).env("LC_ALL", "C");
    run_with_deadline(cmd, deadline)
}

/// El listado de ventanas con el mismo plazo duro (corre en un hilo que se abandona al vencer).
fn list_with_deadline(
    list: impl FnOnce() -> Vec<WindowInfo> + Send + 'static,
    deadline: Duration,
) -> Result<Vec<WindowInfo>, Fallback> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(list());
    });
    rx.recv_timeout(deadline)
        .map_err(|_| Fallback::WindowsTimeout)
}

fn proc_parent(pid: u32) -> Option<u32> {
    parse_stat_ppid(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

/// La captura en curso: `parec` y el hilo que la sirve a ffmpeg. Al soltarla se detiene todo.
pub struct AppAudio {
    index: u32,
    input: SystemAudioInput,
    stop: Arc<AtomicBool>,
    child: Child,
    threads: Vec<std::thread::JoinHandle<()>>,
    /// Directorio privado y socket que se borran al soltar la captura.
    #[cfg(unix)]
    socket: Option<(PathBuf, PathBuf)>,
}

impl AppAudio {
    pub fn input(&self) -> SystemAudioInput {
        self.input.clone()
    }

    /// Lanza `parec` para el flujo `index` y abre el socket local para ffmpeg.
    #[cfg(not(unix))]
    pub fn start(_tools: &Tools, _index: u32) -> Result<AppAudio, String> {
        Err("el audio por app solo existe en Linux".into())
    }

    /// Lanza `parec` para el flujo `index` y abre el socket local para ffmpeg.
    #[cfg(unix)]
    pub fn start(tools: &Tools, index: u32) -> Result<AppAudio, String> {
        let (dir, path, listener) = private_socket()?;
        let mut child = Command::new(&tools.parec)
            .args(parec_args(index))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                remove_socket(&dir, &path);
                e.to_string()
            })?;
        let Some(mut stdout) = child.stdout.take() else {
            let _ = child.kill();
            let _ = child.wait();
            remove_socket(&dir, &path);
            return Err("sin salida de parec".into());
        };
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        let reader = std::thread::spawn(move || {
            // Solo cuadros enteros: el silencio intercalado nunca desalinea los canales.
            let (mut buf, mut rest) = ([0u8; 8192], Vec::new());
            while let Ok(n) = stdout.read(&mut buf) {
                if n == 0 {
                    break;
                }
                rest.extend_from_slice(&buf[..n]);
                let whole = rest.len() - rest.len() % FRAME;
                if whole > 0 && tx.send(rest.drain(..whole).collect()).is_err() {
                    break;
                }
            }
        });
        let s2 = stop.clone();
        let writer = std::thread::spawn(move || serve(&listener, &rx, &s2));
        Ok(AppAudio {
            index,
            input: SystemAudioInput {
                endpoint: AudioEndpoint::Unix(path.clone()),
                sample_rate: SAMPLE_RATE,
                channels: CHANNELS,
            },
            stop,
            child,
            threads: vec![reader, writer],
            socket: Some((dir, path)),
        })
    }
}

impl Drop for AppAudio {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.child.kill();
        let _ = self.child.wait();
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
        #[cfg(unix)]
        if let Some((dir, path)) = self.socket.take() {
            remove_socket(&dir, &path);
        }
    }
}

/// Un directorio nuevo `0700` (en `XDG_RUNTIME_DIR` si existe, si no en el temporal) con un socket
/// Unix `0600` adentro. Devuelve (directorio, ruta del socket, oyente sin bloqueo).
#[cfg(unix)]
fn private_socket() -> Result<(PathBuf, PathBuf, UnixListener), String> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_dir())
        .unwrap_or_else(std::env::temp_dir);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let dir = base.join(format!("ceibo-audio-{}-{nanos}", std::process::id()));
    // `create` (no `create_dir_all`) falla si ya existe: nadie puede haberlo preparado antes.
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&dir)
        .map_err(|e| e.to_string())?;
    let path = dir.join("a.sock");
    let made = UnixListener::bind(&path)
        .and_then(|l| {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
            l.set_nonblocking(true)?;
            Ok(l)
        })
        .map_err(|e| {
            remove_socket(&dir, &path);
            e.to_string()
        })?;
    Ok((dir, path, made))
}

#[cfg(unix)]
fn remove_socket(dir: &Path, path: &Path) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_dir(dir);
}

/// Escribe todo `bytes`; `false` si el otro lado cerró o si se pidió parar mientras esperaba.
#[cfg(unix)]
fn write_or_stop(stream: &mut UnixStream, bytes: &[u8], stop: &AtomicBool) -> bool {
    use std::io::ErrorKind::{Interrupted, TimedOut, WouldBlock};
    let mut done = 0;
    while done < bytes.len() {
        match stream.write(&bytes[done..]) {
            Ok(0) => return false,
            Ok(n) => done += n,
            Err(e) if matches!(e.kind(), WouldBlock | TimedOut | Interrupted) => {
                if stop.load(Ordering::SeqCst) {
                    return false;
                }
            }
            Err(_) => return false,
        }
    }
    true
}

#[cfg(unix)]
fn serve(listener: &UnixListener, rx: &Receiver<Vec<u8>>, stop: &AtomicBool) {
    let waiting = Instant::now();
    let mut stream: UnixStream = loop {
        if stop.load(Ordering::SeqCst) {
            return;
        }
        match listener.accept() {
            Ok((s, _)) => break s,
            Err(_) if waiting.elapsed() > CONNECT_TIMEOUT => return,
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    let _ = stream.set_nonblocking(false);
    // El búfer de un socket Unix es chico: si ffmpeg deja de leer, un `write_all` bloqueante
    // dejaría al hilo (y a `Drop`, que lo une) colgado para siempre. Con plazo corto se revisa `stop`.
    let _ = stream.set_write_timeout(Some(WRITE_SLICE));
    while rx.try_recv().is_ok() {}
    let (started, mut sent, mut open) = (Instant::now(), 0u64, true);
    while !stop.load(Ordering::SeqCst) {
        let chunk = if open {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => {
                    open = false;
                    None
                }
            }
        } else {
            std::thread::sleep(Duration::from_millis(50));
            None
        };
        let bytes =
            chunk.unwrap_or_else(|| vec![0; silence_bytes(started.elapsed(), sent) as usize]);
        if bytes.is_empty() {
            continue;
        }
        if !write_or_stop(&mut stream, &bytes, stop) {
            return; // ffmpeg cerró o se pidió parar: la grabación terminó.
        }
        sent += bytes.len() as u64;
    }
}

/// Todo el paso, para Linux: decide y, si corresponde, arranca la captura. Nunca falla: ante
/// cualquier problema devuelve `None` (se graba todo el monitor). Devuelve también la línea de
/// registro (`None` con el flag apagado o sin audio del sistema).
pub fn setup(
    experimental: bool,
    system_audio: bool,
    target: &Target,
    app_name: Option<&str>,
    tools: &Tools,
    has_tool: impl Fn(&str) -> bool,
    list_windows: impl FnOnce() -> Vec<WindowInfo> + Send + 'static,
) -> (Option<AppAudio>, Option<String>) {
    let (list, pactl) = deadlines();
    setup_inner(
        experimental,
        system_audio,
        target,
        app_name,
        tools,
        has_tool,
        list_windows,
        list,
        pactl,
    )
}

/// Los plazos de `setup` (listado de ventanas, `pactl`): `SETUP_DEADLINE` ambos. SOLO PARA
/// PRUEBAS: en compilaciones de depuración `CEIBO_TEST_APP_AUDIO_DEADLINE_MS` reemplaza los dos y
/// `CEIBO_TEST_APP_AUDIO_PACTL_DEADLINE_MS` solo el de `pactl` (mismo patrón que `CEIBO_TEST_OS`),
/// para que las pruebas no dependan de que un proceso falso arranque a tiempo con la máquina
/// cargada.
fn deadlines() -> (Duration, Duration) {
    #[allow(unused_mut)]
    let (mut list, mut pactl) = (SETUP_DEADLINE, SETUP_DEADLINE);
    #[cfg(debug_assertions)]
    {
        let ms = |k: &str| {
            std::env::var(k)
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .map(Duration::from_millis)
        };
        if let Some(d) = ms("CEIBO_TEST_APP_AUDIO_DEADLINE_MS") {
            (list, pactl) = (d, d);
        }
        if let Some(d) = ms("CEIBO_TEST_APP_AUDIO_PACTL_DEADLINE_MS") {
            pactl = d;
        }
    }
    (list, pactl)
}

/// Como `setup`, con el plazo duro de cada proceso externo como parámetro.
#[allow(clippy::too_many_arguments)]
pub fn setup_with_deadline(
    experimental: bool,
    system_audio: bool,
    target: &Target,
    app_name: Option<&str>,
    tools: &Tools,
    has_tool: impl Fn(&str) -> bool,
    list_windows: impl FnOnce() -> Vec<WindowInfo> + Send + 'static,
    deadline: Duration,
) -> (Option<AppAudio>, Option<String>) {
    setup_inner(
        experimental,
        system_audio,
        target,
        app_name,
        tools,
        has_tool,
        list_windows,
        deadline,
        deadline,
    )
}

#[allow(clippy::too_many_arguments)]
fn setup_inner(
    experimental: bool,
    system_audio: bool,
    target: &Target,
    app_name: Option<&str>,
    tools: &Tools,
    has_tool: impl Fn(&str) -> bool,
    list_windows: impl FnOnce() -> Vec<WindowInfo> + Send + 'static,
    list_deadline: Duration,
    pactl_deadline: Duration,
) -> (Option<AppAudio>, Option<String>) {
    let attempt = || -> Result<AppAudio, Fallback> {
        if !experimental || !system_audio || *target == Target::Screen {
            precheck(experimental, system_audio, target, &[0], &has_tool)?;
        }
        let pids = target_pids(
            &list_with_deadline(list_windows, list_deadline)?,
            target,
            app_name,
        );
        precheck(experimental, system_audio, target, &pids, &has_tool)?;
        let out = run_pactl(tools, pactl_deadline).map_err(|e| match e {
            RunError::Failed(m) => Fallback::PactlFailed(m),
            RunError::Timeout => Fallback::PactlTimeout,
        })?;
        let inputs = parse_sink_inputs(&out);
        let index = choose_stream(&inputs, &pids, proc_parent).ok_or(Fallback::NoStream)?;
        AppAudio::start(tools, index).map_err(Fallback::CaptureFailed)
    };
    match attempt() {
        Ok(a) => {
            let line = log_line(&Decision::AppStream(a.index));
            (Some(a), line)
        }
        Err(f) => (None, log_line(&Decision::WholeMonitor(f))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Escrito a partir de la documentación de `pactl` (no capturado de un sistema real): dos
    /// flujos de Firefox (uno pausado), uno sin `application.process.id` y otro de mpv.
    const FIXTURE: &str = "Sink Input #42
\tDriver: protocol-native.c
\tOwner Module: 10
\tClient: 77
\tSink: 0
\tSample Specification: float32le 2ch 48000Hz
\tChannel Map: front-left,front-right
\tFormat: pcm, format.sample_format = \"\\\"float32le\\\"\"  format.rate = \"48000\"
\tCorked: yes
\tMute: no
\tVolume: front-left: 65536 / 100% / 0.00 dB,   front-right: 65536 / 100% / 0.00 dB
\t        balance 0.00
\tBuffer Latency: 0 usec
\tSink Latency: 0 usec
\tResample method: n/a
\tProperties:
\t\tmedia.name = \"AudioStream\"
\t\tapplication.name = \"Firefox\"
\t\tapplication.process.id = \"1234\"
\t\tapplication.process.binary = \"firefox\"

Sink Input #43
\tDriver: protocol-native.c
\tCorked: no
\tProperties:
\t\tapplication.name = \"Firefox\"
\t\tapplication.process.id = \"1240\"

Sink Input #50
\tDriver: PipeWire
\tCorked: no
\tProperties:
\t\tmedia.name = \"loopback\"

Sink Input #51
\tCorked: no
\tProperties:
\t\tapplication.name = \"mpv\"
\t\tapplication.process.id = \"999\"
";

    #[test]
    fn parses_streams_pids_and_corked_state() {
        assert_eq!(
            parse_sink_inputs(FIXTURE),
            vec![
                SinkInput {
                    index: 42,
                    pid: Some(1234),
                    corked: true
                },
                SinkInput {
                    index: 43,
                    pid: Some(1240),
                    corked: false
                },
                SinkInput {
                    index: 50,
                    pid: None,
                    corked: false
                },
                SinkInput {
                    index: 51,
                    pid: Some(999),
                    corked: false
                },
            ]
        );
        assert!(parse_sink_inputs("").is_empty());
        assert!(parse_sink_inputs("Sink Input #x\n\tCorked: no\n").is_empty());
    }

    #[test]
    fn stat_ppid_survives_spaces_and_parens_in_the_name() {
        assert_eq!(
            parse_stat_ppid("1240 (Web Content) S 1234 1240 1"),
            Some(1234)
        );
        assert_eq!(parse_stat_ppid("7 (a) b)) R 3 7"), Some(3));
        assert_eq!(parse_stat_ppid("garbage"), None);
    }

    fn tree(p: u32) -> Option<u32> {
        match p {
            1240 => Some(1234),
            1234 => Some(1),
            _ => None,
        }
    }

    #[test]
    fn chooses_a_playing_stream_of_the_process_or_its_children() {
        let inputs = parse_sink_inputs(FIXTURE);
        // 42 es de Firefox pero está pausado; 43 es de un hijo y suena.
        assert_eq!(choose_stream(&inputs, &[1234], tree), Some(43));
        assert_eq!(choose_stream(&inputs, &[999], tree), Some(51));
        assert_eq!(choose_stream(&inputs, &[555], tree), None);
        assert_eq!(
            choose_stream(&inputs[..1], &[1234], tree),
            Some(42),
            "solo pausados: el primero"
        );
        assert!(
            !is_same_or_descendant(1234, &[1240], tree),
            "un padre no es descendiente"
        );
    }

    fn win(id: &str, app: &str, pid: Option<u32>) -> WindowInfo {
        WindowInfo {
            id: id.into(),
            app: app.into(),
            title: "t".into(),
            geometry: None,
            pid,
        }
    }

    #[test]
    fn target_pids_by_window_or_app() {
        let ws = [
            win("0x1", "Firefox", Some(5)),
            win("0x2", "firefox", Some(6)),
            win("0x3", "mpv", None),
        ];
        let area = Target::AppArea(crate::windows::Rect {
            x: 0,
            y: 0,
            width: 2,
            height: 2,
        });
        assert_eq!(target_pids(&ws, &Target::Window("0x2".into()), None), [6]);
        assert!(target_pids(&ws, &Target::Window("0x3".into()), None).is_empty());
        assert_eq!(target_pids(&ws, &area, Some("FIREFOX")), [5, 6]);
        assert!(target_pids(&ws, &area, None).is_empty());
        assert!(target_pids(&ws, &Target::Screen, Some("Firefox")).is_empty());
    }

    #[test]
    fn precheck_falls_back_in_order() {
        let w = Target::Window("0x1".into());
        let all = |_: &str| true;
        assert_eq!(precheck(false, true, &w, &[1], all), Err(Fallback::FlagOff));
        assert_eq!(
            precheck(true, false, &w, &[1], all),
            Err(Fallback::NoSystemAudio)
        );
        assert_eq!(
            precheck(true, true, &Target::Screen, &[1], all),
            Err(Fallback::WholeScreen)
        );
        assert_eq!(precheck(true, true, &w, &[], all), Err(Fallback::NoPid));
        assert_eq!(
            precheck(true, true, &w, &[1], |t| t != "parec"),
            Err(Fallback::ToolMissing("parec"))
        );
        assert_eq!(precheck(true, true, &w, &[1], all), Ok(()));
    }

    #[test]
    fn log_lines_are_silent_only_when_the_feature_does_not_apply() {
        assert_eq!(log_line(&Decision::WholeMonitor(Fallback::FlagOff)), None);
        assert_eq!(
            log_line(&Decision::WholeMonitor(Fallback::NoSystemAudio)),
            None
        );
        assert_eq!(
            log_line(&Decision::WholeMonitor(Fallback::NoStream)).as_deref(),
            Some("Audio por app (experimental): la app no está reproduciendo audio al empezar; se graba todo el audio del sistema.")
        );
        assert!(log_line(&Decision::AppStream(7))
            .expect("línea")
            .contains("flujo 7"));
    }

    #[test]
    fn helper_arguments() {
        assert_eq!(pactl_args(), ["list", "sink-inputs"]);
        assert_eq!(
            parec_args(43),
            [
                "--monitor-stream=43",
                "--format=float32le",
                "--rate=48000",
                "--channels=2",
                "--raw"
            ]
        );
    }

    #[test]
    fn silence_only_after_the_slack_and_in_whole_frames() {
        assert_eq!(silence_bytes(Duration::from_millis(100), 0), 0);
        assert_eq!(silence_bytes(Duration::from_secs(1), 384_000), 0);
        let s = silence_bytes(Duration::from_secs(1), 0);
        assert_eq!(s, 384_000);
        let s = silence_bytes(Duration::from_millis(500), 3);
        assert_eq!(s % 8, 0);
        assert!(s > 0);
    }

    #[cfg(unix)]
    fn tools(dir: &std::path::Path, pactl: &str, parec: &str) -> Tools {
        Tools {
            pactl: crate::update::tests::script(dir, "pactl", pactl),
            parec: crate::update::tests::script(dir, "parec", parec),
        }
    }

    /// Con binarios falsos: `pactl` lista el flujo, `parec` recibe sus argumentos y lo que
    /// escribe llega por el socket.
    #[cfg(unix)]
    #[test]
    fn setup_serves_the_app_stream_to_a_local_socket() {
        let d = tempfile::tempdir().expect("tmp");
        let log = d.path().join("args");
        let t = tools(
            d.path(),
            "#!/bin/sh\n[ \"$LC_ALL\" = C ] || exit 3\nprintf 'Sink Input #51\\n\\tCorked: no\\n\\tProperties:\\n\\t\\tapplication.process.id = \"999\"\\n'\n",
            &format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\nsleep 0.3\nprintf 'ABCDEFGH'\nexec sleep 30\n",
                log.display()
            ),
        );
        let (audio, line) = setup_with_deadline(
            true,
            true,
            &Target::Window("0x1".into()),
            None,
            &t,
            |_| true,
            || vec![win("0x1", "mpv", Some(999))],
            Duration::from_secs(30),
        );
        let audio = audio.expect("captura");
        assert!(line.expect("línea").contains("flujo 51"));
        let input = audio.input();
        assert_eq!((input.sample_rate, input.channels), (48_000, 2));
        let AudioEndpoint::Unix(path) = input.endpoint.clone() else {
            panic!("se esperaba un socket Unix");
        };
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).expect("meta").permissions().mode() & 0o777;
            assert_eq!(mode(&path), 0o600, "socket");
            assert_eq!(mode(path.parent().expect("dir")), 0o700, "directorio");
        }
        let mut conn = UnixStream::connect(&path).expect("connect");
        conn.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("to");
        // Antes de los datos puede llegar silencio (parec tarda 0,3 s); siempre en cuadros enteros.
        let mut frame = [0u8; 8];
        loop {
            conn.read_exact(&mut frame).expect("read");
            if frame != [0; 8] {
                break;
            }
        }
        assert_eq!(&frame, b"ABCDEFGH");
        drop(audio);
        assert!(!path.exists(), "el socket se borra al soltar la captura");
        assert!(!path.parent().expect("dir").exists(), "y su directorio");
        let args = std::fs::read_to_string(&log).expect("args");
        assert_eq!(args.lines().next(), Some("--monitor-stream=51"));
    }

    /// Regresión: ffmpeg conectado que deja de leer llena el búfer del socket; soltar la captura
    /// tiene que terminar igual (antes `write_all` bloqueaba y `Drop` esperaba para siempre).
    #[cfg(unix)]
    #[test]
    fn dropping_the_capture_does_not_hang_when_the_reader_stalls() {
        let d = tempfile::tempdir().expect("tmp");
        let t = tools(
            d.path(),
            "#!/bin/sh\nprintf 'Sink Input #51\\n\\tCorked: no\\n\\tProperties:\\n\\t\\tapplication.process.id = \"999\"\\n'\n",
            "#!/bin/sh\nexec sleep 30\n",
        );
        let (audio, _) = setup_with_deadline(
            true,
            true,
            &Target::Window("0x1".into()),
            None,
            &t,
            |_| true,
            || vec![win("0x1", "mpv", Some(999))],
            Duration::from_secs(30),
        );
        let audio = audio.expect("captura");
        let AudioEndpoint::Unix(path) = audio.input().endpoint else {
            panic!("se esperaba un socket Unix");
        };
        let _stalled = UnixStream::connect(&path).expect("connect");
        // Sin leer nada: el silencio llena el búfer y la escritura queda esperando.
        std::thread::sleep(Duration::from_millis(1500));
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            drop(audio);
            let _ = tx.send(());
        });
        assert!(
            rx.recv_timeout(Duration::from_secs(30)).is_ok(),
            "soltar la captura se colgó con el lector detenido"
        );
    }

    #[cfg(unix)]
    #[test]
    fn setup_falls_back_without_failing() {
        let d = tempfile::tempdir().expect("tmp");
        let w = Target::Window("0x1".into());
        let listed = || vec![win("0x1", "mpv", Some(999))];
        let none = "#!/bin/sh\nexit 0\n";
        let t = tools(d.path(), none, none);
        // flag apagado: ni siquiera se listan ventanas
        let (a, l) = setup_with_deadline(
            false,
            true,
            &w,
            None,
            &t,
            |_| true,
            || panic!("no se lista"),
            Duration::from_secs(30),
        );
        assert!(a.is_none() && l.is_none());
        let (a, l) = setup_with_deadline(
            true,
            true,
            &w,
            None,
            &t,
            |_| true,
            listed,
            Duration::from_secs(30),
        );
        assert!(a.is_none());
        assert!(l.expect("línea").contains("no está reproduciendo"));
        let (a, l) = setup_with_deadline(
            true,
            true,
            &w,
            None,
            &t,
            |t| t != "pactl",
            listed,
            Duration::from_secs(30),
        );
        assert!(a.is_none() && l.expect("línea").contains("falta pactl"));
        let (a, l) = setup_with_deadline(
            true,
            true,
            &w,
            None,
            &t,
            |_| true,
            || vec![win("0x1", "mpv", None)],
            Duration::from_secs(30),
        );
        assert!(a.is_none() && l.expect("línea").contains("_NET_WM_PID"));
        let bad = Tools {
            pactl: d.path().join("nope").into(),
            parec: "parec".into(),
        };
        let (a, l) = setup_with_deadline(
            true,
            true,
            &w,
            None,
            &bad,
            |_| true,
            listed,
            Duration::from_secs(30),
        );
        assert!(a.is_none() && l.expect("línea").contains("pactl falló"));
    }

    #[cfg(unix)]
    fn pid_gone(pid: &str) -> bool {
        !std::process::Command::new("kill")
            .args(["-0", pid])
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// `pactl` colgado: se mata a los ~2 s y se graba todo el monitor con el aviso.
    #[cfg(unix)]
    #[test]
    fn hung_pactl_is_killed_and_falls_back() {
        let d = tempfile::tempdir().expect("tmp");
        let pidf = d.path().join("pid");
        let t = tools(
            d.path(),
            &format!(
                "#!/bin/sh\necho $$ > '{}'\nexec sleep 1000\n",
                pidf.display()
            ),
            "#!/bin/sh\nexit 0\n",
        );
        let started = Instant::now();
        let (a, l) = setup_with_deadline(
            true,
            true,
            &Target::Window("0x1".into()),
            None,
            &t,
            |_| true,
            || vec![win("0x1", "mpv", Some(999))],
            Duration::from_millis(300),
        );
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "{:?}",
            started.elapsed()
        );
        assert!(a.is_none());
        assert_eq!(
            l.as_deref(),
            Some("Audio por app (experimental): pactl no respondió; se graba todo el audio del sistema.")
        );
        // Con la máquina cargada el plazo puede vencer antes de que el script escriba su pid:
        // entonces se lo mató antes de correr y no hay nada vivo que comprobar.
        if let Ok(pid) = std::fs::read_to_string(&pidf) {
            assert!(pid_gone(pid.trim()), "pactl sigue vivo: {pid}");
        }
    }

    /// Un `pactl` lento pero dentro del plazo sigue funcionando.
    #[cfg(unix)]
    #[test]
    fn slow_pactl_inside_the_deadline_still_works() {
        let d = tempfile::tempdir().expect("tmp");
        let t = tools(
            d.path(),
            "#!/bin/sh\nsleep 0.5\nprintf 'Sink Input #51\\n\\tCorked: no\\n\\tProperties:\\n\\t\\tapplication.process.id = \"999\"\\n'\n",
            "#!/bin/sh\nexec sleep 30\n",
        );
        let (a, l) = setup_with_deadline(
            true,
            true,
            &Target::Window("0x1".into()),
            None,
            &t,
            |_| true,
            || vec![win("0x1", "mpv", Some(999))],
            Duration::from_secs(30),
        );
        assert!(a.is_some(), "{l:?}");
        assert!(l.expect("línea").contains("flujo 51"));
    }

    #[test]
    fn hung_window_listing_falls_back() {
        let t = Tools::system();
        let started = Instant::now();
        let (a, l) = setup_with_deadline(
            true,
            true,
            &Target::Window("0x1".into()),
            None,
            &t,
            |_| true,
            || {
                std::thread::sleep(Duration::from_secs(20));
                Vec::new()
            },
            Duration::from_millis(300),
        );
        assert!(started.elapsed() < Duration::from_secs(10));
        assert!(a.is_none());
        assert!(l
            .expect("línea")
            .contains("listado de ventanas no respondió"));
    }
}
