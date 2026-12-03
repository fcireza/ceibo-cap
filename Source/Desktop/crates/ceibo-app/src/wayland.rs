//! Captura en Wayland vía xdg-desktop-portal ScreenCast + PipeWire (EXPERIMENTAL, solo con el
//! ajuste `experimental`; diseño en `docs/wayland-capture-design.md`).
//!
//! NO verificado en una sesión real de Wayland: el comportamiento del portal sale de su
//! documentación y de un portal simulado en las pruebas (`PortalBus`); ni el paso del fd ni el
//! pipeline de GStreamer se han ejecutado contra PipeWire.
//!
//! El cliente D-Bus (`bus::RealBus`) está detrás del trait `PortalBus`: el flujo
//! (`open_capture`), la persistencia del `restore_token` y el pipeline son comprobables sin bus.

use ceibo_core::portal::{
    self, CreateSessionOptions, SelectSourcesOptions, StartOptions, StartOutcome, Value,
};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Plazo de la respuesta de `CreateSession` y `SelectSources` (no hay interacción del usuario).
pub const RESPONSE_TIMEOUT: Duration = Duration::from_secs(20);
/// Plazo de la respuesta de `Start`: incluye el selector del sistema, que espera a una persona.
pub const PICKER_TIMEOUT: Duration = Duration::from_secs(600);
/// Plazo de cada comprobación previa (`gst-launch-1.0`, plugin `pipewiresrc`).
pub const PREFLIGHT_TIMEOUT: Duration = Duration::from_secs(10);
/// Cada espera de una `Response` se parte en trozos de este largo para mirar si se canceló.
pub const CANCEL_POLL: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    pub response: Duration,
    pub picker: Duration,
    /// Intervalo de las esperas cancelables (ver `CancelToken`).
    pub poll: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            response: RESPONSE_TIMEOUT,
            picker: PICKER_TIMEOUT,
            poll: CANCEL_POLL,
        }
    }
}

/// Pedido de cancelar el arranque (salir de la app o una segunda pulsación del atajo mientras
/// el selector del sistema está abierto). Se comparte entre hilos; la espera lo mira cada `poll`.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl CancelToken {
    pub fn cancel(&self) {
        self.0.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn reset(&self) {
        self.0.store(false, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaylandError {
    /// No hay bus de sesión o el servicio del portal no existe.
    NoPortal(String),
    /// El portal contestó a una llamada con un error de D-Bus.
    Method(String),
    /// La persona cerró el selector (código 1): no es un fallo.
    Cancelled,
    /// Código de `Response` distinto de 0 y 1.
    Failed(u32),
    Malformed(String),
    NoSize,
    /// Venció el plazo de la etapa nombrada.
    Timeout(&'static str),
    /// Falta una herramienta o plugin (el texto ya es el mensaje).
    Missing(String),
    Io(String),
}

impl fmt::Display for WaylandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoPortal(d) => write!(
                f,
                "No se pudo conectar con el portal de escritorio (xdg-desktop-portal): {d}. \
                 Instala xdg-desktop-portal y el backend de tu escritorio."
            ),
            Self::Method(d) => write!(f, "El portal de captura rechazó la solicitud: {d}."),
            Self::Cancelled => {
                f.write_str("Grabación cancelada: no se eligió qué pantalla o ventana grabar.")
            }
            Self::Failed(n) => write!(f, "El portal de captura terminó con error (código {n})."),
            Self::Malformed(d) => write!(f, "El portal respondió con datos inesperados ({d})."),
            Self::NoSize => {
                f.write_str("El portal no informó el tamaño de la pantalla o ventana elegida.")
            }
            Self::Timeout(stage) => write!(f, "El portal no respondió a tiempo ({stage})."),
            Self::Missing(m) | Self::Io(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for WaylandError {}

impl From<portal::PortalError> for WaylandError {
    fn from(e: portal::PortalError) -> Self {
        Self::Malformed(format!("{e:?}"))
    }
}

// ---------------------------------------------------------------- descriptor de PipeWire

/// El fd de PipeWire que entrega `OpenPipeWireRemote`.
#[cfg(unix)]
pub struct PipeFd(pub std::os::fd::OwnedFd);
#[cfg(not(unix))]
pub struct PipeFd;

impl PipeFd {
    pub fn raw(&self) -> i32 {
        #[cfg(unix)]
        {
            std::os::fd::AsRawFd::as_raw_fd(&self.0)
        }
        #[cfg(not(unix))]
        {
            -1
        }
    }
}

// ---------------------------------------------------------------- el cliente D-Bus

/// Señal `Response(u code, a{sv} results)` de un `Request`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub code: u32,
    pub results: Value,
}

/// El cliente D-Bus del portal. Quien lo implemente debe retener TODA señal `Response` que
/// llegue desde su creación (suscripción previa a las llamadas, sin carreras) y entregarla
/// solo a quien espere esa ruta exacta.
pub trait PortalBus: Send {
    /// Cada llamada devuelve la ruta del `Request` creado.
    fn create_session(&mut self, options: Vec<(String, Value)>) -> Result<String, WaylandError>;
    fn select_sources(
        &mut self,
        session: &str,
        options: Vec<(String, Value)>,
    ) -> Result<String, WaylandError>;
    fn start(
        &mut self,
        session: &str,
        options: Vec<(String, Value)>,
    ) -> Result<String, WaylandError>;
    /// Espera la `Response` del `Request` en `request_path`; `Ok(None)` si vence `timeout`.
    fn wait_response(
        &mut self,
        request_path: &str,
        timeout: Duration,
    ) -> Result<Option<Response>, WaylandError>;
    fn open_pipewire_remote(&mut self, session: &str) -> Result<PipeFd, WaylandError>;
    /// `org.freedesktop.portal.Session.Close`.
    fn close_session(&mut self, session: &str) -> Result<(), WaylandError>;
}

/// Lo que devuelve el flujo del portal: el nodo de PipeWire a leer y su fd.
pub struct Capture {
    pub session: String,
    pub node_id: u32,
    pub size: (i32, i32),
    pub fd: PipeFd,
    /// El `restore_token` NUEVO de `Start` (reemplaza al guardado), si vino.
    pub restore_token: Option<String>,
}

struct Tokens(u64);

impl Tokens {
    fn next(&mut self, prefix: &str) -> Result<String, WaylandError> {
        self.0 += 1;
        Ok(portal::handle_token(prefix, self.0)?)
    }
}

/// Como `PortalBus::wait_response` pero en trozos de `poll` que miran `cancel` (`Cancelled`) y
/// con el plazo total `timeout`; `Ok(None)` si vence.
fn wait_cancellable(
    bus: &mut dyn PortalBus,
    path: &str,
    timeout: Duration,
    cancel: &CancelToken,
    poll: Duration,
) -> Result<Option<Response>, WaylandError> {
    // El plazo se cuenta con los trozos ya esperados (cada `None` agotó su trozo), no con el
    // reloj: así no depende de cuánto tarde en correr el hilo.
    let mut waited = Duration::ZERO;
    loop {
        if cancel.is_cancelled() {
            return Err(WaylandError::Cancelled);
        }
        let left = timeout.saturating_sub(waited);
        if left.is_zero() {
            return Ok(None);
        }
        let slice = left.min(poll.max(Duration::from_millis(1)));
        if let Some(r) = bus.wait_response(path, slice)? {
            return Ok(Some(r));
        }
        waited += slice;
    }
}

struct Ctl<'a> {
    timeouts: Timeouts,
    cancel: &'a CancelToken,
}

fn wait_ok(
    bus: &mut dyn PortalBus,
    path: &str,
    timeout: Duration,
    ctl: &Ctl,
    stage: &'static str,
) -> Result<Value, WaylandError> {
    let Some(resp) = wait_cancellable(bus, path, timeout, ctl.cancel, ctl.timeouts.poll)? else {
        return Err(WaylandError::Timeout(stage));
    };
    match portal::ResponseCode::from_u32(resp.code) {
        portal::ResponseCode::Success => Ok(resp.results),
        portal::ResponseCode::Cancelled => Err(WaylandError::Cancelled),
        portal::ResponseCode::Other(n) => Err(WaylandError::Failed(n)),
    }
}

/// CreateSession → SelectSources → Start → OpenPipeWireRemote. Si `restore_token` es rechazado
/// (el portal responde con error en vez de ignorarlo) se repite UNA vez sin token, o sea con el
/// selector. Cualquier fallo tras crear la sesión la cierra.
#[cfg(test)]
pub fn open_capture(
    bus: &mut dyn PortalBus,
    restore_token: Option<&str>,
    timeouts: Timeouts,
) -> Result<Capture, WaylandError> {
    open_capture_cancellable(bus, restore_token, timeouts, &CancelToken::default())
}

/// Como `open_capture`; `cancel` aborta la espera (también la del selector) con `Cancelled` y
/// cierra la sesión.
pub fn open_capture_cancellable(
    bus: &mut dyn PortalBus,
    restore_token: Option<&str>,
    timeouts: Timeouts,
    cancel: &CancelToken,
) -> Result<Capture, WaylandError> {
    let ctl = Ctl { timeouts, cancel };
    let mut tokens = Tokens(0);
    let token = restore_token.filter(|t| portal::validate_restore_token(t).is_ok());
    match open_once(bus, token, &mut tokens, &ctl) {
        Err(WaylandError::Failed(_) | WaylandError::Method(_)) if token.is_some() => {
            open_once(bus, None, &mut tokens, &ctl)
        }
        other => other,
    }
}

fn open_once(
    bus: &mut dyn PortalBus,
    token: Option<&str>,
    tokens: &mut Tokens,
    ctl: &Ctl,
) -> Result<Capture, WaylandError> {
    let create =
        CreateSessionOptions::new(&tokens.next("ceibo_req")?, &tokens.next("ceibo_session")?)?;
    let path = bus.create_session(create.to_entries())?;
    let results = wait_ok(bus, &path, ctl.timeouts.response, ctl, "CreateSession")?;
    let session = match results.get("session_handle") {
        Some(Value::Str(s) | Value::ObjectPath(s)) if s.starts_with('/') => s.clone(),
        _ => return Err(WaylandError::Malformed("falta session_handle".into())),
    };
    match steps_after_session(bus, &session, token, tokens, ctl) {
        Ok(c) => Ok(c),
        Err(e) => {
            let _ = bus.close_session(&session);
            Err(e)
        }
    }
}

fn steps_after_session(
    bus: &mut dyn PortalBus,
    session: &str,
    token: Option<&str>,
    tokens: &mut Tokens,
    ctl: &Ctl,
) -> Result<Capture, WaylandError> {
    let select = SelectSourcesOptions::ceibo_default(&tokens.next("ceibo_req")?, token)?;
    let path = bus.select_sources(session, select.to_entries())?;
    wait_ok(bus, &path, ctl.timeouts.response, ctl, "SelectSources")?;

    let start = StartOptions::new(&tokens.next("ceibo_req")?)?;
    let path = bus.start(session, start.to_entries())?;
    let Some(resp) = wait_cancellable(
        bus,
        &path,
        ctl.timeouts.picker,
        ctl.cancel,
        ctl.timeouts.poll,
    )?
    else {
        return Err(WaylandError::Timeout("Start: el selector no se resolvió"));
    };
    let (streams, restore_token) = match portal::parse_start_response(resp.code, &resp.results)? {
        StartOutcome::Cancelled => return Err(WaylandError::Cancelled),
        StartOutcome::Failed(n) => return Err(WaylandError::Failed(n)),
        StartOutcome::Started {
            streams,
            restore_token,
        } => (streams, restore_token),
    };
    // `multiple = false`: un solo stream; si el portal manda más se usa el primero.
    let stream = &streams[0];
    let size = stream.size.ok_or(WaylandError::NoSize)?;
    let fd = bus.open_pipewire_remote(session)?;
    Ok(Capture {
        session: session.to_string(),
        node_id: stream.node_id,
        size,
        fd,
        restore_token,
    })
}

// ---------------------------------------------------------------- restore_token en disco

/// `wayland-portal.json` junto al archivo de ajustes.
pub fn token_path(settings_path: &Path) -> PathBuf {
    settings_path.with_file_name(portal::RESTORE_TOKEN_FILE)
}

/// Un archivo ausente o ilegible es «sin token» (el portal muestra el selector), nunca un error.
pub fn load_token(path: &Path) -> Option<String> {
    portal::parse_restore_token(&std::fs::read_to_string(path).ok()?).ok()
}

/// Reemplaza el token guardado (escritura a un temporal y renombre).
pub fn save_token(path: &Path, token: &str) -> io::Result<()> {
    let text = portal::serialize_restore_token(token)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, format!("{e:?}")))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

// ---------------------------------------------------------------- procesos

/// Ejecuta `cmd` con plazo: `Ok(true)` si sale con éxito, `Ok(false)` si falla, error si no
/// existe o vence `timeout` (se lo mata).
fn run_with_deadline(mut cmd: Command, timeout: Duration) -> io::Result<bool> {
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status.success());
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(io::ErrorKind::TimedOut, "plazo vencido"));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Antes de abrir el selector: que existan `gst-launch-1.0` y el plugin `pipewiresrc`.
pub fn preflight_with(
    gst_launch: Command,
    gst_inspect: Command,
    timeout: Duration,
) -> Result<(), WaylandError> {
    let missing_gst = || {
        WaylandError::Missing(
            "Falta GStreamer (gst-launch-1.0) para grabar en Wayland. Instálalo \
             (Debian/Ubuntu: sudo apt install gstreamer1.0-tools gstreamer1.0-pipewire)."
                .into(),
        )
    };
    match run_with_deadline(gst_launch, timeout) {
        Ok(true) => {}
        Ok(false) => return Err(missing_gst()),
        Err(e) if e.kind() == io::ErrorKind::TimedOut => {
            return Err(WaylandError::Timeout("gst-launch-1.0 --version"))
        }
        Err(_) => return Err(missing_gst()),
    }
    match run_with_deadline(gst_inspect, timeout) {
        Ok(true) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::TimedOut => {
            Err(WaylandError::Timeout("gst-inspect-1.0 pipewiresrc"))
        }
        _ => Err(WaylandError::Missing(
            "Falta el plugin de PipeWire para GStreamer (pipewiresrc). Instálalo \
             (Debian/Ubuntu: gstreamer1.0-pipewire; Fedora: gstreamer1-plugin-pipewire; \
             Arch: gst-plugin-pipewire)."
                .into(),
        )),
    }
}

pub fn preflight() -> Result<(), WaylandError> {
    let mut launch = Command::new("gst-launch-1.0");
    launch.arg("--version");
    let mut inspect = Command::new("gst-inspect-1.0");
    inspect.arg("pipewiresrc");
    preflight_with(launch, inspect, PREFLIGHT_TIMEOUT)
}

/// `gst-launch-1.0` leyendo el nodo `node_id` por el fd heredado.
pub fn gst_command(fd: &PipeFd, node_id: u32, fps: u32, verbose: bool) -> Command {
    let mut cmd = Command::new("gst-launch-1.0");
    cmd.args(portal::gst_pipeline_args(fd.raw(), node_id, fps))
        .stdin(Stdio::null())
        .stderr(if verbose {
            Stdio::inherit()
        } else {
            Stdio::null()
        });
    #[cfg(unix)]
    crate::fd_inherit::inherit_in_child(&mut cmd, fd.raw());
    cmd
}

/// `ffmpeg` con stdin en una tubería (la llena GStreamer).
pub fn ffmpeg_command(args: &[String], verbose: bool) -> Command {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(args).stdout(Stdio::null()).stderr(if verbose {
        Stdio::inherit()
    } else {
        Stdio::null()
    });
    cmd
}

/// El proceso de GStreamer de una grabación en curso.
pub struct Gst(Child);

impl Gst {
    /// Lo detiene: al cerrarse su stdout, ffmpeg ve el fin de la entrada y cierra el archivo.
    pub fn stop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Drop for Gst {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Lanza `gst` y `ffmpeg` unidos por una tubería; devuelve (ffmpeg, gst).
pub fn spawn_pipeline(mut gst: Command, mut ffmpeg: Command) -> io::Result<(Child, Gst)> {
    let mut gst_child = gst.stdout(Stdio::piped()).spawn()?;
    let Some(out) = gst_child.stdout.take() else {
        let _ = gst_child.kill();
        let _ = gst_child.wait();
        return Err(io::Error::other("gst-launch-1.0 sin stdout"));
    };
    match ffmpeg.stdin(Stdio::from(out)).spawn() {
        Ok(f) => Ok((f, Gst(gst_child))),
        Err(e) => {
            let _ = gst_child.kill();
            let _ = gst_child.wait();
            Err(e)
        }
    }
}

/// Termina una grabación en TODOS los caminos: para GStreamer (ffmpeg ve el fin de su entrada),
/// detiene ffmpeg con gracia y lo recoge, aunque la espera previa (`waited`) haya fallado; solo
/// después devuelve el primer error (el de la espera, si lo hubo). `Ok(true)` = ffmpeg salió bien.
pub fn finish_recording(
    waited: io::Result<()>,
    gst: &mut Gst,
    ffmpeg: &mut Child,
) -> io::Result<bool> {
    gst.stop();
    let stopped = ceibo_core::process::stop_gracefully(ffmpeg);
    waited?;
    stopped
}

/// La sesión del portal abierta: se cierra (`Session.Close`) al soltarla, también si falla algo.
pub struct Held {
    bus: Box<dyn PortalBus>,
    session: String,
}

impl Held {
    pub fn new(bus: Box<dyn PortalBus>, session: String) -> Self {
        Self { bus, session }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        let _ = self.bus.close_session(&self.session);
    }
}

/// Lo que mantiene viva una grabación de Wayland (GStreamer y la sesión del portal).
/// El orden de los campos importa: primero se para GStreamer y luego se cierra la sesión.
pub struct WaylandHold {
    pub gst: Gst,
    pub _session: Held,
}

/// Todo el arranque: comprobaciones previas, portal (selector la primera vez) y token nuevo.
/// Devuelve la captura y la sesión abierta; `launch` arma los procesos.
pub fn begin(
    bus: Box<dyn PortalBus>,
    settings_path: &Path,
    timeouts: Timeouts,
) -> Result<(Capture, Held), WaylandError> {
    begin_cancellable(bus, settings_path, timeouts, &CancelToken::default())
}

/// Como `begin`, cancelable (ver `CancelToken`).
pub fn begin_cancellable(
    bus: Box<dyn PortalBus>,
    settings_path: &Path,
    timeouts: Timeouts,
    cancel: &CancelToken,
) -> Result<(Capture, Held), WaylandError> {
    let tpath = token_path(settings_path);
    let mut bus = bus;
    let capture = open_capture_cancellable(
        bus.as_mut(),
        load_token(&tpath).as_deref(),
        timeouts,
        cancel,
    )?;
    let held = Held::new(bus, capture.session.clone());
    if let Some(t) = &capture.restore_token {
        // Un token que no se pudo guardar solo significa un selector más la próxima vez.
        let _ = save_token(&tpath, t);
    }
    Ok((capture, held))
}

/// Entrada de ffmpeg (rawvideo por stdin) y tamaño de origen a partir de la captura.
pub fn apply_capture(
    req: &mut ceibo_core::record::RecordRequest,
    capture: &Capture,
) -> Result<(), WaylandError> {
    let (w, h) = capture.size;
    req.video_input = Some(portal::ffmpeg_rawvideo_input_args(w, h, req.settings.fps)?);
    req.screen_size = Some((
        u32::try_from(w).map_err(|_| WaylandError::NoSize)?,
        u32::try_from(h).map_err(|_| WaylandError::NoSize)?,
    ));
    Ok(())
}

/// Lanza GStreamer + ffmpeg con la captura (el fd se hereda solo en GStreamer) y entrega la
/// sesión del portal a `WaylandHold`. Si falla, la sesión se cierra al soltar `held`.
pub fn launch(
    capture: Capture,
    held: Held,
    fps: u32,
    ffmpeg_args: &[String],
    verbose: bool,
) -> Result<(Child, WaylandHold), WaylandError> {
    let gst = gst_command(&capture.fd, capture.node_id, fps, verbose);
    let ffmpeg = ffmpeg_command(ffmpeg_args, false);
    let (child, gst) = spawn_pipeline(gst, ffmpeg).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            WaylandError::Missing(
                "No se encontró gst-launch-1.0 o ffmpeg. Instálalos y vuelve a intentar.".into(),
            )
        } else {
            WaylandError::Io(format!("No se pudo iniciar la captura: {e}"))
        }
    })?;
    // `capture.fd` se suelta aquí: el hijo ya tiene su propia copia.
    drop(capture);
    Ok((
        child,
        WaylandHold {
            gst,
            _session: held,
        },
    ))
}

/// Conecta con el bus real de sesión.
pub fn connect() -> Result<Box<dyn PortalBus>, WaylandError> {
    bus::RealBus::connect().map(|b| Box::new(b) as Box<dyn PortalBus>)
}

// ---------------------------------------------------------------- bus real (zbus)

/// Cliente D-Bus real. Sin verificar contra un portal real (ver el comentario del módulo).
#[cfg(unix)]
mod bus {
    use super::{PipeFd, PortalBus, Response, WaylandError};
    use ceibo_core::portal::Value;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{mpsc, Arc};
    use std::time::{Duration, Instant};
    use zbus::blocking::{Connection, MessageIterator};
    use zbus::message::Type;
    use zbus::zvariant::{self, OwnedValue};
    use zbus::MatchRule;

    const DEST: &str = "org.freedesktop.portal.Desktop";
    const PATH: &str = "/org/freedesktop/portal/desktop";
    const SCREENCAST: &str = "org.freedesktop.portal.ScreenCast";

    /// Ruta (dentro del espacio de nombres de la regla) de la señal con la que `RealBus` se
    /// despierta a sí mismo al cerrarse.
    const SHUTDOWN_PATH: &str = "/org/freedesktop/portal/desktop/request/ceibo_shutdown/stop";
    /// Cuánto espera `Drop` a que el oyente termine antes de soltarlo (acota la fuga).
    const JOIN_BOUND: Duration = Duration::from_secs(2);

    /// Hilo que reenvía mensajes de un iterador BLOQUEANTE. Soltarlo lo detiene: pone la bandera,
    /// llama a `wake` (que debe hacer que el iterador entregue algo o termine) y espera con un
    /// tope a que el hilo acabe; pasado el tope lo suelta sin esperar (única fuga posible: un
    /// hilo parado en un iterador que nunca despierta). `live` cuenta los hilos vivos.
    pub struct Listener {
        stop: Arc<AtomicBool>,
        wake: Box<dyn Fn() + Send>,
        handle: Option<std::thread::JoinHandle<()>>,
        join_bound: Duration,
    }

    struct LiveGuard(Arc<AtomicUsize>);

    impl Drop for LiveGuard {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }

    impl Listener {
        pub fn spawn<I, F>(
            iter: I,
            mut forward: F,
            wake: Box<dyn Fn() + Send>,
            live: Arc<AtomicUsize>,
            join_bound: Duration,
        ) -> Self
        where
            I: Iterator + Send + 'static,
            F: FnMut(I::Item) -> bool + Send + 'static,
        {
            let stop = Arc::new(AtomicBool::new(false));
            let flag = stop.clone();
            live.fetch_add(1, Ordering::SeqCst);
            let guard = LiveGuard(live);
            let handle = std::thread::spawn(move || {
                let _guard = guard;
                for item in iter {
                    if flag.load(Ordering::SeqCst) || !forward(item) {
                        break;
                    }
                }
            });
            Self {
                stop,
                wake,
                handle: Some(handle),
                join_bound,
            }
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::SeqCst);
            (self.wake)();
            let Some(handle) = self.handle.take() else {
                return;
            };
            let deadline = Instant::now() + self.join_bound;
            while !handle.is_finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(5));
            }
            if handle.is_finished() {
                let _ = handle.join();
            }
        }
    }

    pub struct RealBus {
        conn: Connection,
        rx: mpsc::Receiver<(String, Response)>,
        /// Se detiene y se espera (acotado) al soltar el bus.
        _listener: Listener,
        /// Respuestas ya llegadas que nadie ha pedido todavía (o que son de otra ruta).
        pending: Vec<(String, Response)>,
    }

    fn map_err(e: zbus::Error) -> WaylandError {
        if let zbus::Error::MethodError(name, desc, _) = &e {
            let n = name.as_str();
            if n.ends_with("ServiceUnknown") || n.ends_with("NameHasNoOwner") {
                return WaylandError::NoPortal(n.to_string());
            }
            return WaylandError::Method(format!("{n}: {}", desc.as_deref().unwrap_or("")));
        }
        WaylandError::Method(e.to_string())
    }

    pub fn to_variant(v: &Value) -> Option<zvariant::Value<'static>> {
        Some(match v {
            Value::Bool(b) => zvariant::Value::from(*b),
            Value::U32(n) => zvariant::Value::from(*n),
            Value::I32(n) => zvariant::Value::from(*n),
            Value::Str(s) => zvariant::Value::from(s.clone()),
            // Las opciones de Ceibo solo llevan escalares.
            _ => return None,
        })
    }

    fn options(
        entries: Vec<(String, Value)>,
    ) -> Result<HashMap<String, zvariant::Value<'static>>, WaylandError> {
        entries
            .into_iter()
            .map(|(k, v)| {
                to_variant(&v)
                    .map(|zv| (k, zv))
                    .ok_or_else(|| WaylandError::Malformed("opción no escalar".into()))
            })
            .collect()
    }

    /// Valor de zvariant → valor neutral. `None` si es un tipo que el portal no usa aquí.
    pub fn from_variant(v: &zvariant::Value<'_>) -> Option<Value> {
        use zvariant::Value as Z;
        Some(match v {
            Z::Bool(b) => Value::Bool(*b),
            Z::U32(n) => Value::U32(*n),
            Z::I32(n) => Value::I32(*n),
            Z::Str(s) => Value::Str(s.to_string()),
            Z::ObjectPath(p) => Value::ObjectPath(p.to_string()),
            Z::Value(inner) => return from_variant(inner),
            Z::Array(a) => Value::Array(a.iter().map(from_variant).collect::<Option<Vec<_>>>()?),
            Z::Structure(s) => Value::Struct(
                s.fields()
                    .iter()
                    .map(from_variant)
                    .collect::<Option<Vec<_>>>()?,
            ),
            Z::Dict(d) => Value::Dict(
                d.iter()
                    .map(|(k, v)| {
                        let key = match from_variant(k)? {
                            Value::Str(s) => s,
                            _ => return None,
                        };
                        Some((key, from_variant(v)?))
                    })
                    .collect::<Option<Vec<_>>>()?,
            ),
            _ => return None,
        })
    }

    impl RealBus {
        pub fn connect() -> Result<Self, WaylandError> {
            let conn = Connection::session().map_err(|e| WaylandError::NoPortal(e.to_string()))?;
            // Suscripción ANTES de cualquier llamada: ninguna `Response` se pierde.
            let rule = MatchRule::builder()
                .msg_type(Type::Signal)
                .interface("org.freedesktop.portal.Request")
                .and_then(|b| b.member("Response"))
                .and_then(|b| b.path_namespace("/org/freedesktop/portal/desktop/request"))
                .map(|b| b.build())
                .map_err(|e| WaylandError::NoPortal(e.to_string()))?;
            let iter = MessageIterator::for_match_rule(rule, &conn, Some(64))
                .map_err(|e| WaylandError::NoPortal(e.to_string()))?;
            let (tx, rx) = mpsc::channel();
            let forward = move |msg: zbus::Message| {
                let Some(path) = msg.header().path().map(|p| p.to_string()) else {
                    return true;
                };
                let Ok((code, results)) = msg
                    .body()
                    .deserialize::<(u32, HashMap<String, OwnedValue>)>()
                else {
                    return true;
                };
                let entries = results
                    .iter()
                    .filter_map(|(k, v)| Some((k.clone(), from_variant(v)?)))
                    .collect();
                let resp = Response {
                    code,
                    results: Value::Dict(entries),
                };
                tx.send((path, resp)).is_ok()
            };
            // Para parar al oyente se emite, desde la propia conexión, una señal que casa con la
            // regla: el iterador bloqueado la recibe, ve la bandera y termina (ver `Listener`).
            let waker = conn.clone();
            let wake = Box::new(move || {
                let none: HashMap<String, zvariant::Value<'static>> = HashMap::new();
                let _ = waker.emit_signal(
                    None::<&str>,
                    SHUTDOWN_PATH,
                    "org.freedesktop.portal.Request",
                    "Response",
                    &(0u32, none),
                );
            });
            let listener = Listener::spawn(
                iter.flatten(),
                forward,
                wake,
                Arc::new(AtomicUsize::new(0)),
                JOIN_BOUND,
            );
            Ok(Self {
                conn,
                rx,
                pending: Vec::new(),
                _listener: listener,
            })
        }

        fn request_path(reply: &zbus::Message) -> Result<String, WaylandError> {
            reply
                .body()
                .deserialize::<zvariant::OwnedObjectPath>()
                .map(|p| p.to_string())
                .map_err(|e| WaylandError::Malformed(e.to_string()))
        }
    }

    impl PortalBus for RealBus {
        fn create_session(&mut self, o: Vec<(String, Value)>) -> Result<String, WaylandError> {
            let reply = self
                .conn
                .call_method(
                    Some(DEST),
                    PATH,
                    Some(SCREENCAST),
                    "CreateSession",
                    &(options(o)?,),
                )
                .map_err(map_err)?;
            Self::request_path(&reply)
        }

        fn select_sources(
            &mut self,
            session: &str,
            o: Vec<(String, Value)>,
        ) -> Result<String, WaylandError> {
            let session = zvariant::ObjectPath::try_from(session)
                .map_err(|e| WaylandError::Malformed(e.to_string()))?;
            let reply = self
                .conn
                .call_method(
                    Some(DEST),
                    PATH,
                    Some(SCREENCAST),
                    "SelectSources",
                    &(session, options(o)?),
                )
                .map_err(map_err)?;
            Self::request_path(&reply)
        }

        fn start(
            &mut self,
            session: &str,
            o: Vec<(String, Value)>,
        ) -> Result<String, WaylandError> {
            let session = zvariant::ObjectPath::try_from(session)
                .map_err(|e| WaylandError::Malformed(e.to_string()))?;
            let reply = self
                .conn
                .call_method(
                    Some(DEST),
                    PATH,
                    Some(SCREENCAST),
                    "Start",
                    &(session, "", options(o)?),
                )
                .map_err(map_err)?;
            Self::request_path(&reply)
        }

        fn wait_response(
            &mut self,
            request_path: &str,
            timeout: Duration,
        ) -> Result<Option<Response>, WaylandError> {
            let deadline = Instant::now() + timeout;
            loop {
                if let Some(i) = self.pending.iter().position(|(p, _)| p == request_path) {
                    return Ok(Some(self.pending.remove(i).1));
                }
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Ok(None);
                }
                match self.rx.recv_timeout(left) {
                    Ok(item) => self.pending.push(item),
                    Err(mpsc::RecvTimeoutError::Timeout) => return Ok(None),
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        return Err(WaylandError::NoPortal(
                            "se perdió la conexión con el bus".into(),
                        ))
                    }
                }
            }
        }

        fn open_pipewire_remote(&mut self, session: &str) -> Result<PipeFd, WaylandError> {
            let session = zvariant::ObjectPath::try_from(session)
                .map_err(|e| WaylandError::Malformed(e.to_string()))?;
            let empty: HashMap<String, zvariant::Value<'static>> = HashMap::new();
            let reply = self
                .conn
                .call_method(
                    Some(DEST),
                    PATH,
                    Some(SCREENCAST),
                    "OpenPipeWireRemote",
                    &(session, empty),
                )
                .map_err(map_err)?;
            let fd: zvariant::OwnedFd = reply
                .body()
                .deserialize()
                .map_err(|e| WaylandError::Malformed(e.to_string()))?;
            Ok(PipeFd(fd.into()))
        }

        fn close_session(&mut self, session: &str) -> Result<(), WaylandError> {
            self.conn
                .call_method(
                    Some(DEST),
                    session,
                    Some("org.freedesktop.portal.Session"),
                    "Close",
                    &(),
                )
                .map(|_| ())
                .map_err(map_err)
        }
    }
}

#[cfg(not(unix))]
mod bus {
    use super::{PortalBus, WaylandError};

    pub struct RealBus;

    impl RealBus {
        pub fn connect() -> Result<Self, WaylandError> {
            Err(WaylandError::NoPortal(
                "la captura de Wayland solo existe en Linux".into(),
            ))
        }
    }

    impl PortalBus for RealBus {
        fn create_session(
            &mut self,
            _: Vec<(String, super::Value)>,
        ) -> Result<String, WaylandError> {
            Err(WaylandError::NoPortal(String::new()))
        }
        fn select_sources(
            &mut self,
            _: &str,
            _: Vec<(String, super::Value)>,
        ) -> Result<String, WaylandError> {
            Err(WaylandError::NoPortal(String::new()))
        }
        fn start(
            &mut self,
            _: &str,
            _: Vec<(String, super::Value)>,
        ) -> Result<String, WaylandError> {
            Err(WaylandError::NoPortal(String::new()))
        }
        fn wait_response(
            &mut self,
            _: &str,
            _: std::time::Duration,
        ) -> Result<Option<super::Response>, WaylandError> {
            Ok(None)
        }
        fn open_pipewire_remote(&mut self, _: &str) -> Result<super::PipeFd, WaylandError> {
            Err(WaylandError::NoPortal(String::new()))
        }
        fn close_session(&mut self, _: &str) -> Result<(), WaylandError> {
            Ok(())
        }
    }
}

// ---------------------------------------------------------------- pruebas (portal simulado)

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    /// Plazos generosos para las pruebas que esperan una respuesta: el portal simulado contesta
    /// al instante o nunca (no hay espera real), así que ningún valor depende del reloj.
    const RESP: Duration = Duration::from_secs(7);
    const PICKER: Duration = Duration::from_secs(11);
    const T: Timeouts = Timeouts {
        response: RESP,
        picker: PICKER,
        poll: Duration::from_millis(5),
    };

    #[derive(Default)]
    struct Log {
        calls: Vec<String>,
        select_options: Vec<Vec<(String, Value)>>,
        waits: Vec<(String, Duration)>,
    }

    /// Un paso del guion: qué devuelve la llamada y qué `Response` emite (si alguna) y por
    /// qué ruta (`None` = la del `Request` creado).
    struct Step {
        call: Result<(), WaylandError>,
        response: Option<(u32, Value)>,
        on_path: Option<String>,
    }

    fn reply(code: u32, results: Value) -> Step {
        Step {
            call: Ok(()),
            response: Some((code, results)),
            on_path: None,
        }
    }

    fn ok(results: Value) -> Step {
        reply(0, results)
    }

    #[derive(Default)]
    struct Mock {
        log: Arc<Mutex<Log>>,
        create: VecDeque<Step>,
        select: VecDeque<Step>,
        start: VecDeque<Step>,
        open: VecDeque<Result<(), WaylandError>>,
        inbox: Vec<(String, Response)>,
    }

    fn dict(items: Vec<(&str, Value)>) -> Value {
        Value::Dict(items.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn session(path: &str) -> Value {
        dict(vec![("session_handle", Value::Str(path.into()))])
    }

    fn started(node: u32, size: Option<(i32, i32)>, token: Option<&str>) -> Value {
        let mut props = vec![("source_type", Value::U32(1))];
        if let Some((w, h)) = size {
            props.push(("size", Value::Struct(vec![Value::I32(w), Value::I32(h)])));
        }
        let mut items = vec![(
            "streams",
            Value::Array(vec![Value::Struct(vec![Value::U32(node), dict(props)])]),
        )];
        if let Some(t) = token {
            items.push(("restore_token", Value::Str(t.into())));
        }
        dict(items)
    }

    fn handle(options: &[(String, Value)]) -> String {
        match options.iter().find(|(k, _)| k == "handle_token") {
            Some((_, Value::Str(t))) => {
                portal::request_path(":1.42", t).expect("handle_token válido")
            }
            _ => panic!("sin handle_token"),
        }
    }

    impl Mock {
        fn step(
            &mut self,
            method: &str,
            options: &[(String, Value)],
            step: Step,
        ) -> Result<String, WaylandError> {
            self.log.lock().expect("log").calls.push(method.to_string());
            step.call?;
            let path = handle(options);
            if let Some((code, results)) = step.response {
                let on = step.on_path.unwrap_or_else(|| path.clone());
                self.inbox.push((on, Response { code, results }));
            }
            Ok(path)
        }
    }

    impl PortalBus for Mock {
        fn create_session(&mut self, o: Vec<(String, Value)>) -> Result<String, WaylandError> {
            let s = self.create.pop_front().expect("CreateSession sin guion");
            self.step("CreateSession", &o, s)
        }
        fn select_sources(
            &mut self,
            _s: &str,
            o: Vec<(String, Value)>,
        ) -> Result<String, WaylandError> {
            self.log.lock().expect("log").select_options.push(o.clone());
            let s = self.select.pop_front().expect("SelectSources sin guion");
            self.step("SelectSources", &o, s)
        }
        fn start(&mut self, _s: &str, o: Vec<(String, Value)>) -> Result<String, WaylandError> {
            let s = self.start.pop_front().expect("Start sin guion");
            self.step("Start", &o, s)
        }
        fn wait_response(
            &mut self,
            path: &str,
            timeout: Duration,
        ) -> Result<Option<Response>, WaylandError> {
            self.log
                .lock()
                .expect("log")
                .waits
                .push((path.to_string(), timeout));
            Ok(self
                .inbox
                .iter()
                .position(|(p, _)| p == path)
                .map(|i| self.inbox.remove(i).1))
        }
        fn open_pipewire_remote(&mut self, _s: &str) -> Result<PipeFd, WaylandError> {
            self.log
                .lock()
                .expect("log")
                .calls
                .push("OpenPipeWireRemote".into());
            self.open
                .pop_front()
                .expect("OpenPipeWireRemote sin guion")?;
            Ok(PipeFd(std::fs::File::open("/dev/null").expect("fd").into()))
        }
        fn close_session(&mut self, s: &str) -> Result<(), WaylandError> {
            self.log
                .lock()
                .expect("log")
                .calls
                .push(format!("Close {s}"));
            Ok(())
        }
    }

    const SESSION: &str = "/org/freedesktop/portal/desktop/session/1_42/ceibo_session_2";

    fn happy() -> Mock {
        let mut m = Mock::default();
        m.create.push_back(ok(session(SESSION)));
        m.select.push_back(ok(dict(vec![])));
        m.start
            .push_back(ok(started(57, Some((1920, 1080)), Some("nuevo-token"))));
        m.open.push_back(Ok(()));
        m
    }

    fn calls(m: &Mock) -> Vec<String> {
        m.log.lock().expect("log").calls.clone()
    }

    fn err<T>(r: Result<T, WaylandError>) -> WaylandError {
        match r {
            Ok(_) => panic!("se esperaba un error"),
            Err(e) => e,
        }
    }

    #[test]
    fn success_with_one_stream_returns_node_size_and_the_new_token() {
        let mut m = happy();
        let c = open_capture(&mut m, None, T).expect("capture");
        assert_eq!(
            (c.session.as_str(), c.node_id, c.size),
            (SESSION, 57, (1920, 1080))
        );
        assert_eq!(c.restore_token.as_deref(), Some("nuevo-token"));
        assert_eq!(
            calls(&m),
            [
                "CreateSession",
                "SelectSources",
                "Start",
                "OpenPipeWireRemote"
            ]
        );
        // Sin token guardado, SelectSources no manda `restore_token`; el resto es lo de Ceibo.
        let log = m.log.lock().expect("log");
        let opts = &log.select_options[0];
        let get = |k: &str| opts.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
        assert_eq!(get("types"), Some(Value::U32(3)));
        assert_eq!(get("cursor_mode"), Some(Value::U32(2)));
        assert_eq!(get("persist_mode"), Some(Value::U32(2)));
        assert_eq!(get("multiple"), Some(Value::Bool(false)));
        assert_eq!(get("restore_token"), None);
    }

    #[test]
    fn waits_use_the_response_deadline_except_start_which_gets_the_picker_one() {
        let mut m = happy();
        // `poll` mayor que los plazos: cada espera es de un solo trozo.
        let one_slice = Timeouts {
            poll: Duration::from_secs(1000),
            ..T
        };
        open_capture(&mut m, None, one_slice).expect("capture");
        let waits: Vec<Duration> = m
            .log
            .lock()
            .expect("log")
            .waits
            .iter()
            .map(|w| w.1)
            .collect();
        assert_eq!(waits, [RESP, RESP, PICKER]);
        assert!(RESPONSE_TIMEOUT < PICKER_TIMEOUT);
        assert!(PICKER_TIMEOUT >= Duration::from_secs(60));
    }

    #[test]
    fn every_request_gets_a_distinct_valid_handle_token() {
        let mut m = happy();
        open_capture(&mut m, None, T).expect("capture");
        let log = m.log.lock().expect("log");
        let paths: Vec<&String> = log.waits.iter().map(|w| &w.0).collect();
        assert_eq!(paths.len(), 3);
        assert!(paths
            .iter()
            .all(|p| p.starts_with("/org/freedesktop/portal/desktop/request/1_42/ceibo_req_")));
        assert!(paths[0] != paths[1] && paths[1] != paths[2] && paths[0] != paths[2]);
    }

    #[test]
    fn a_stored_token_goes_to_select_sources() {
        let mut m = happy();
        open_capture(&mut m, Some("guardado-1"), T).expect("capture");
        let log = m.log.lock().expect("log");
        let rt = log.select_options[0]
            .iter()
            .find(|(k, _)| k == "restore_token");
        assert_eq!(
            rt.map(|e| e.1.clone()),
            Some(Value::Str("guardado-1".into()))
        );
    }

    #[test]
    fn an_invalid_stored_token_is_not_sent() {
        let mut m = happy();
        open_capture(&mut m, Some("con espacio"), T).expect("capture");
        let log = m.log.lock().expect("log");
        assert!(log.select_options[0]
            .iter()
            .all(|(k, _)| k != "restore_token"));
    }

    #[test]
    fn cancelled_picker_is_cancelled_closes_the_session_and_never_opens_the_fd() {
        let mut m = happy();
        m.start = VecDeque::from([reply(1, dict(vec![]))]);
        let e = err(open_capture(&mut m, None, T));
        assert_eq!(e, WaylandError::Cancelled);
        assert_eq!(
            calls(&m),
            [
                "CreateSession",
                "SelectSources",
                "Start",
                &format!("Close {SESSION}")
            ]
        );
        assert_eq!(
            e.to_string(),
            "Grabación cancelada: no se eligió qué pantalla o ventana grabar."
        );
    }

    #[test]
    fn cancelled_with_a_stored_token_is_not_retried() {
        let mut m = happy();
        m.start = VecDeque::from([reply(1, dict(vec![]))]);
        assert_eq!(
            err(open_capture(&mut m, Some("t"), T)),
            WaylandError::Cancelled
        );
        assert_eq!(
            calls(&m).iter().filter(|c| *c == "CreateSession").count(),
            1
        );
    }

    #[test]
    fn error_code_is_reported_without_retry_when_there_was_no_token() {
        let mut m = happy();
        m.start = VecDeque::from([reply(2, dict(vec![]))]);
        let e = err(open_capture(&mut m, None, T));
        assert_eq!(e, WaylandError::Failed(2));
        assert!(e.to_string().contains("código 2"));
        assert_eq!(
            calls(&m).last().map(String::as_str),
            Some(&*format!("Close {SESSION}"))
        );
    }

    #[test]
    fn malformed_start_data_is_an_error_and_closes_the_session() {
        for bad in [
            dict(vec![]),
            dict(vec![("streams", Value::Array(vec![]))]),
            dict(vec![("streams", Value::Str("x".into()))]),
            Value::Str("no es un diccionario".into()),
        ] {
            let mut m = happy();
            m.start = VecDeque::from([ok(bad)]);
            let e = err(open_capture(&mut m, None, T));
            assert!(matches!(e, WaylandError::Malformed(_)), "{e:?}");
            assert!(e
                .to_string()
                .starts_with("El portal respondió con datos inesperados"));
            assert!(calls(&m).contains(&format!("Close {SESSION}")));
            assert!(!calls(&m).contains(&"OpenPipeWireRemote".to_string()));
        }
    }

    #[test]
    fn a_missing_session_handle_is_malformed() {
        let mut m = happy();
        m.create = VecDeque::from([ok(dict(vec![]))]);
        assert!(matches!(
            err(open_capture(&mut m, None, T)),
            WaylandError::Malformed(_)
        ));
        assert_eq!(calls(&m), ["CreateSession"]);
    }

    #[test]
    fn a_stream_without_size_is_an_error() {
        let mut m = happy();
        m.start = VecDeque::from([ok(started(57, None, None))]);
        assert_eq!(err(open_capture(&mut m, None, T)), WaylandError::NoSize);
        assert!(calls(&m).contains(&format!("Close {SESSION}")));
    }

    #[test]
    fn a_rejected_token_retries_once_without_it_and_shows_the_picker() {
        for rejection in [0, 1] {
            let mut m = Mock::default();
            m.create.push_back(ok(session(SESSION)));
            m.create.push_back(ok(session(SESSION)));
            if rejection == 0 {
                // El portal responde con error al SelectSources que lleva el token.
                m.select.push_back(reply(2, dict(vec![])));
                m.select.push_back(ok(dict(vec![])));
                m.start
                    .push_back(ok(started(9, Some((800, 600)), Some("otro"))));
            } else {
                // O falla el método con un error D-Bus.
                m.select.push_back(Step {
                    call: Err(WaylandError::Method("InvalidArgument".into())),
                    response: None,
                    on_path: None,
                });
                m.select.push_back(ok(dict(vec![])));
                m.start
                    .push_back(ok(started(9, Some((800, 600)), Some("otro"))));
            }
            m.open.push_back(Ok(()));
            let c = open_capture(&mut m, Some("viejo"), T).expect("capture tras el reintento");
            assert_eq!((c.node_id, c.restore_token.as_deref()), (9, Some("otro")));
            let log = m.log.lock().expect("log");
            assert_eq!(
                log.calls.iter().filter(|c| *c == "CreateSession").count(),
                2
            );
            assert!(log.select_options[0]
                .iter()
                .any(|(k, _)| k == "restore_token"));
            assert!(log.select_options[1]
                .iter()
                .all(|(k, _)| k != "restore_token"));
        }
    }

    #[test]
    fn a_failing_retry_without_token_gives_up() {
        let mut m = Mock::default();
        for _ in 0..2 {
            m.create.push_back(ok(session(SESSION)));
            m.select.push_back(reply(2, dict(vec![])));
        }
        assert_eq!(
            err(open_capture(&mut m, Some("viejo"), T)),
            WaylandError::Failed(2)
        );
        assert_eq!(
            calls(&m).iter().filter(|c| *c == "CreateSession").count(),
            2
        );
    }

    #[test]
    fn silence_times_out_per_stage_instead_of_hanging() {
        let silent = || Step {
            call: Ok(()),
            response: None,
            on_path: None,
        };
        let mut m = happy();
        m.create = VecDeque::from([silent()]);
        assert_eq!(
            err(open_capture(&mut m, None, T)),
            WaylandError::Timeout("CreateSession")
        );
        let mut m = happy();
        m.select = VecDeque::from([silent()]);
        assert_eq!(
            err(open_capture(&mut m, None, T)),
            WaylandError::Timeout("SelectSources")
        );
        assert!(calls(&m).contains(&format!("Close {SESSION}")));
        let mut m = happy();
        m.start = VecDeque::from([silent()]);
        let e = err(open_capture(&mut m, None, T));
        assert!(
            matches!(e, WaylandError::Timeout(s) if s.starts_with("Start")),
            "{e:?}"
        );
        assert!(e.to_string().starts_with("El portal no respondió a tiempo"));
    }

    #[test]
    fn a_response_on_another_request_path_is_ignored() {
        let mut m = happy();
        m.create = VecDeque::from([Step {
            call: Ok(()),
            response: Some((0, session(SESSION))),
            on_path: Some("/org/freedesktop/portal/desktop/request/1_99/ceibo_req_1".into()),
        }]);
        assert_eq!(
            err(open_capture(&mut m, None, T)),
            WaylandError::Timeout("CreateSession")
        );
    }

    #[test]
    fn open_pipewire_failure_closes_the_session() {
        let mut m = happy();
        m.open = VecDeque::from([Err(WaylandError::Method("sin fd".into()))]);
        assert_eq!(
            err(open_capture(&mut m, None, T)),
            WaylandError::Method("sin fd".into())
        );
        assert!(calls(&m).contains(&format!("Close {SESSION}")));
    }

    #[test]
    fn no_portal_is_reported_and_there_is_nothing_to_close() {
        let mut m = happy();
        m.create = VecDeque::from([Step {
            call: Err(WaylandError::NoPortal("ServiceUnknown".into())),
            response: None,
            on_path: None,
        }]);
        let e = err(open_capture(&mut m, None, T));
        assert!(e.to_string().contains("xdg-desktop-portal"));
        assert_eq!(calls(&m), ["CreateSession"]);
    }

    // ---- token en disco y begin

    #[test]
    fn token_file_roundtrip_garbage_and_missing() {
        let dir = tempfile::tempdir().expect("tmp");
        let p = token_path(&dir.path().join("settings.json"));
        assert_eq!(p, dir.path().join("wayland-portal.json"));
        assert_eq!(load_token(&p), None);
        save_token(&p, "abc-1").expect("save");
        assert_eq!(load_token(&p).as_deref(), Some("abc-1"));
        save_token(&p, "abc-2").expect("save");
        assert_eq!(load_token(&p).as_deref(), Some("abc-2"));
        std::fs::write(&p, "{basura").expect("write");
        assert_eq!(load_token(&p), None);
        assert!(save_token(&p, "con espacio").is_err());
        assert_eq!(std::fs::read_to_string(&p).expect("read"), "{basura");
    }

    #[test]
    fn begin_loads_the_stored_token_saves_the_new_one_and_closing_ends_the_session() {
        let dir = tempfile::tempdir().expect("tmp");
        let settings = dir.path().join("s.json");
        save_token(&token_path(&settings), "guardado").expect("save");
        let m = happy();
        let log = m.log.clone();
        let (capture, held) = begin(Box::new(m), &settings, T).expect("begin");
        assert_eq!(capture.node_id, 57);
        assert_eq!(
            load_token(&token_path(&settings)).as_deref(),
            Some("nuevo-token")
        );
        {
            let l = log.lock().expect("log");
            let sent = l.select_options[0]
                .iter()
                .find(|(k, _)| k == "restore_token");
            assert_eq!(
                sent.map(|e| e.1.clone()),
                Some(Value::Str("guardado".into()))
            );
            assert!(!l.calls.iter().any(|c| c.starts_with("Close")));
        }
        drop(held);
        assert_eq!(
            log.lock().expect("log").calls.last().map(String::as_str),
            Some(&*format!("Close {SESSION}"))
        );
    }

    #[test]
    fn begin_keeps_the_stored_token_when_the_portal_sends_no_new_one_or_cancels() {
        let dir = tempfile::tempdir().expect("tmp");
        let settings = dir.path().join("s.json");
        save_token(&token_path(&settings), "guardado").expect("save");
        let mut m = happy();
        m.start = VecDeque::from([ok(started(1, Some((10, 10)), None))]);
        begin(Box::new(m), &settings, T).map(|_| ()).expect("begin");
        assert_eq!(
            load_token(&token_path(&settings)).as_deref(),
            Some("guardado")
        );
        let mut m = happy();
        m.start = VecDeque::from([reply(1, dict(vec![]))]);
        assert!(begin(Box::new(m), &settings, T).is_err());
        assert_eq!(
            load_token(&token_path(&settings)).as_deref(),
            Some("guardado")
        );
    }

    #[test]
    fn apply_capture_builds_the_rawvideo_input_from_the_stream_size() {
        let mut m = happy();
        let c = open_capture(&mut m, None, T).expect("capture");
        let mut req = ceibo_core::record::RecordRequest::new(
            ceibo_core::record::Target::Screen,
            ceibo_core::settings::Settings::default(),
            "out.mp4".into(),
        );
        apply_capture(&mut req, &c).expect("apply");
        assert_eq!(req.screen_size, Some((1920, 1080)));
        let input = req.video_input.expect("input");
        assert_eq!(
            input,
            portal::ffmpeg_rawvideo_input_args(1920, 1080, 30).expect("args")
        );
    }

    // ---- procesos (sin reloj: los plazos largos solo son un tope)

    fn sh(script: &str) -> Command {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", script]);
        c
    }

    #[test]
    fn stopping_gstreamer_ends_ffmpegs_input_so_it_finishes_the_file() {
        let dir = tempfile::tempdir().expect("tmp");
        let out = dir.path().join("frames.bin");
        let (mut ffmpeg, mut gst) = spawn_pipeline(
            sh("printf hola; exec sleep 300"),
            sh(&format!("cat > '{}'", out.display())),
        )
        .expect("spawn");
        // Espera (con un tope generoso) a que el dato haya cruzado la tubería.
        let deadline = Instant::now() + Duration::from_secs(120);
        while std::fs::read_to_string(&out).unwrap_or_default() != "hola" {
            assert!(Instant::now() < deadline, "el dato no llegó a ffmpeg");
            std::thread::sleep(Duration::from_millis(20));
        }
        gst.stop();
        assert!(ceibo_core::process::stop_gracefully(&mut ffmpeg).expect("stop"));
        assert_eq!(std::fs::read_to_string(&out).expect("read"), "hola");
    }

    #[test]
    fn a_missing_gst_or_ffmpeg_fails_to_spawn_without_leaving_a_gst_behind() {
        let r = spawn_pipeline(sh("sleep 300"), Command::new("/ceibo-no-such-ffmpeg"));
        assert!(r.is_err());
        assert!(spawn_pipeline(Command::new("/ceibo-no-such-gst"), sh("true")).is_err());
    }

    #[test]
    fn gst_command_uses_the_pipewire_fd_and_node() {
        let fd = PipeFd(std::fs::File::open("/dev/null").expect("fd").into());
        let cmd = gst_command(&fd, 57, 30, false);
        assert_eq!(cmd.get_program(), "gst-launch-1.0");
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(args, portal::gst_pipeline_args(fd.raw(), 57, 30));
        assert!(
            args.contains(&format!("fd={}", fd.raw())) && args.contains(&"path=57".to_string())
        );
    }

    #[test]
    fn the_pipewire_fd_is_inherited_only_by_the_command_that_asks_for_it() {
        let dir = tempfile::tempdir().expect("tmp");
        let file = dir.path().join("data.txt");
        std::fs::write(&file, "por-el-fd").expect("write");
        // `File::open` abre con FD_CLOEXEC: sin `inherit_in_child` el hijo no lo ve.
        let fd = std::fs::File::open(&file).expect("open");
        let n = std::os::fd::AsRawFd::as_raw_fd(&fd);
        let read = |inherit: bool| {
            let mut c = sh(&format!("cat <&{n}"));
            c.stdout(Stdio::piped()).stderr(Stdio::null());
            if inherit {
                crate::fd_inherit::inherit_in_child(&mut c, n);
            }
            c.output().expect("run")
        };
        let with = read(true);
        assert!(with.status.success());
        assert_eq!(String::from_utf8_lossy(&with.stdout), "por-el-fd");
        assert!(!read(false).status.success());
    }

    #[test]
    fn finish_recording_finalizes_ffmpeg_even_when_the_wait_failed() {
        let dir = tempfile::tempdir().expect("tmp");
        let out = dir.path().join("frames.bin");
        let done = dir.path().join("finalized");
        // «Finalizar» = llegar al fin de la entrada y salir bien, dejando una marca.
        let (mut ffmpeg, mut gst) = spawn_pipeline(
            sh("printf hola; exec sleep 300"),
            sh(&format!(
                "cat > '{}' && : > '{}'",
                out.display(),
                done.display()
            )),
        )
        .expect("spawn");
        let deadline = Instant::now() + Duration::from_secs(120);
        while std::fs::read_to_string(&out).unwrap_or_default() != "hola" {
            assert!(Instant::now() < deadline, "el dato no llegó a ffmpeg");
            std::thread::sleep(Duration::from_millis(20));
        }
        let waited = Err(io::Error::other("falló la espera"));
        let r = finish_recording(waited, &mut gst, &mut ffmpeg);
        assert_eq!(
            r.expect_err("el error de la espera").to_string(),
            "falló la espera"
        );
        assert!(done.exists(), "ffmpeg no se finalizó");
        assert!(
            ffmpeg.try_wait().expect("try_wait").is_some(),
            "ffmpeg quedó sin recoger"
        );
    }

    #[test]
    fn finish_recording_reports_ffmpegs_result_when_the_wait_was_fine() {
        for (script, saved) in [
            ("cat > /dev/null", true),
            ("cat > /dev/null; exit 3", false),
        ] {
            let (mut ffmpeg, mut gst) =
                spawn_pipeline(sh("exec sleep 300"), sh(script)).expect("spawn");
            let r = finish_recording(Ok(()), &mut gst, &mut ffmpeg).expect("stop");
            assert_eq!(r, saved, "{script}");
        }
    }

    // ---- comprobaciones previas

    #[test]
    fn preflight_passes_when_both_tools_succeed() {
        assert_eq!(
            preflight_with(sh("exit 0"), sh("exit 0"), Duration::from_secs(120)),
            Ok(())
        );
    }

    #[test]
    fn preflight_names_a_missing_gst_launch_or_plugin() {
        let long = Duration::from_secs(120);
        let e = preflight_with(Command::new("/ceibo-no-such-gst"), sh("exit 0"), long)
            .expect_err("debe fallar");
        assert!(e.to_string().contains("gst-launch-1.0"), "{e}");
        let e = preflight_with(sh("exit 0"), sh("exit 1"), long).expect_err("debe fallar");
        assert!(e.to_string().contains("pipewiresrc"), "{e}");
        let e = preflight_with(sh("exit 0"), Command::new("/ceibo-no-such-inspect"), long)
            .expect_err("debe fallar");
        assert!(e.to_string().contains("pipewiresrc"), "{e}");
    }

    #[test]
    fn preflight_has_a_deadline() {
        // El tema de la prueba es el plazo: el proceso nunca termina solo.
        let short = Duration::from_millis(100);
        assert_eq!(
            preflight_with(sh("sleep 300"), sh("exit 0"), short),
            Err(WaylandError::Timeout("gst-launch-1.0 --version"))
        );
        assert_eq!(
            preflight_with(sh("exit 0"), sh("sleep 300"), short),
            Err(WaylandError::Timeout("gst-inspect-1.0 pipewiresrc"))
        );
    }

    // ---- cancelación del selector

    /// Portal que no contesta nunca el `Start` (selector abierto); cada espera sin respuesta
    /// cede un instante como lo haría el bus real, y `on_wait` corre en cada espera.
    struct Silent {
        inner: Mock,
        on_wait: Box<dyn FnMut(u32) + Send>,
        waits: u32,
    }

    impl PortalBus for Silent {
        fn create_session(&mut self, o: Vec<(String, Value)>) -> Result<String, WaylandError> {
            self.inner.create_session(o)
        }
        fn select_sources(
            &mut self,
            s: &str,
            o: Vec<(String, Value)>,
        ) -> Result<String, WaylandError> {
            self.inner.select_sources(s, o)
        }
        fn start(&mut self, s: &str, o: Vec<(String, Value)>) -> Result<String, WaylandError> {
            self.inner.start(s, o)
        }
        fn wait_response(
            &mut self,
            p: &str,
            t: Duration,
        ) -> Result<Option<Response>, WaylandError> {
            self.waits += 1;
            (self.on_wait)(self.waits);
            std::thread::yield_now();
            self.inner.wait_response(p, t)
        }
        fn open_pipewire_remote(&mut self, s: &str) -> Result<PipeFd, WaylandError> {
            self.inner.open_pipewire_remote(s)
        }
        fn close_session(&mut self, s: &str) -> Result<(), WaylandError> {
            self.inner.close_session(s)
        }
    }

    fn picker_never_answers() -> Mock {
        let mut m = happy();
        m.start = VecDeque::from([Step {
            call: Ok(()),
            response: None,
            on_path: None,
        }]);
        m
    }

    #[test]
    fn cancelling_while_the_picker_is_open_returns_cancelled_and_closes_the_session() {
        let cancel = CancelToken::default();
        let log = {
            let m = picker_never_answers();
            let log = m.log.clone();
            let c = cancel.clone();
            // La cancelación llega en la 5.ª espera de respuesta (la 3.ª del `Start`).
            let mut bus = Silent {
                inner: m,
                on_wait: Box::new(move |n| {
                    if n == 5 {
                        c.cancel();
                    }
                }),
                waits: 0,
            };
            // El plazo del selector es de 10 minutos: solo la cancelación puede terminar esto.
            let long = Timeouts {
                picker: Duration::from_secs(600),
                ..T
            };
            let r = open_capture_cancellable(&mut bus, None, long, &cancel);
            assert_eq!(err(r), WaylandError::Cancelled);
            log
        };
        let calls = log.lock().expect("log").calls.clone();
        assert_eq!(
            calls.last().map(String::as_str),
            Some(&*format!("Close {SESSION}"))
        );
        assert!(!calls.contains(&"OpenPipeWireRemote".to_string()));
    }

    #[test]
    fn a_cancel_from_another_thread_ends_the_picker_wait() {
        let cancel = CancelToken::default();
        let c = cancel.clone();
        let canceller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            c.cancel();
        });
        let mut bus = Silent {
            inner: picker_never_answers(),
            on_wait: Box::new(|_| std::thread::sleep(Duration::from_millis(2))),
            waits: 0,
        };
        let long = Timeouts {
            picker: Duration::from_secs(600),
            ..T
        };
        // Sin tope de reloj: terminar es la comprobación (si la cancelación no llegara, el
        // plazo de 10 minutos haría fallar la prueba por tiempo, no por una cuenta de tiempo).
        let r = open_capture_cancellable(&mut bus, None, long, &cancel);
        canceller.join().expect("join");
        assert_eq!(err(r), WaylandError::Cancelled);
    }

    #[test]
    fn a_token_cancelled_before_the_first_wait_ends_as_cancelled_and_reset_rearms_it() {
        let cancel = CancelToken::default();
        cancel.cancel();
        let mut m = happy();
        assert_eq!(
            err(open_capture_cancellable(&mut m, None, T, &cancel)),
            WaylandError::Cancelled
        );
        cancel.reset();
        assert!(!cancel.is_cancelled());
        assert!(open_capture_cancellable(&mut happy(), None, T, &cancel).is_ok());
    }

    // ---- el hilo oyente del bus real

    use super::bus::Listener;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Un oyente sobre un iterador que bloquea hasta recibir algo (como el del bus real). Con
    /// `wakes`, `wake` le manda un elemento (como la señal que `RealBus` se emite a sí mismo).
    /// Devuelve también un emisor propio, para que el iterador no termine por falta de emisores.
    fn blocking_listener(
        live: &Arc<AtomicUsize>,
        bound: Duration,
        wakes: bool,
    ) -> (Listener, std::sync::mpsc::Sender<u32>) {
        let (tx, rx) = std::sync::mpsc::channel::<u32>();
        let wake_tx = tx.clone();
        let wake: Box<dyn Fn() + Send> = if wakes {
            Box::new(move || {
                let _ = wake_tx.send(0);
            })
        } else {
            Box::new(|| {})
        };
        let l = Listener::spawn(rx.into_iter(), |_| true, wake, live.clone(), bound);
        (l, tx)
    }

    #[test]
    fn dropping_buses_leaves_no_live_listener_threads() {
        let live = Arc::new(AtomicUsize::new(0));
        let listeners: Vec<_> = (0..25)
            .map(|_| blocking_listener(&live, Duration::from_secs(120), true))
            .collect();
        assert_eq!(live.load(Ordering::SeqCst), 25);
        // Se sueltan los oyentes pero no sus emisores propios: solo `wake` puede pararlos.
        let senders: Vec<_> = listeners.into_iter().map(|(_l, tx)| tx).collect();
        // `Drop` espera a cada hilo: no hay que sondear el contador.
        assert_eq!(live.load(Ordering::SeqCst), 0);
        drop(senders);
    }

    #[test]
    fn a_listener_that_cannot_be_woken_is_released_after_the_bound_not_hung() {
        let live = Arc::new(AtomicUsize::new(0));
        // El tema de la prueba es el tope: el hilo no despierta, así que `Drop` tiene que volver
        // por el tope y dejar el hilo vivo (la fuga acotada).
        let (l, tx) = blocking_listener(&live, Duration::from_millis(100), false);
        drop(l);
        assert_eq!(live.load(Ordering::SeqCst), 1);
        // Al cerrarse el último emisor el iterador termina y el hilo sale (tope generoso).
        drop(tx);
        let deadline = Instant::now() + Duration::from_secs(120);
        while live.load(Ordering::SeqCst) != 0 {
            assert!(Instant::now() < deadline, "el hilo no terminó");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    // ---- conversión de valores de zbus

    #[test]
    fn zvariant_values_convert_to_the_neutral_ones_the_portal_parser_reads() {
        use std::collections::HashMap;
        use zbus::zvariant::Value as Z;
        let mut props: HashMap<String, Z<'static>> = HashMap::new();
        props.insert("size".into(), Z::new((1280i32, 720i32)));
        props.insert("position".into(), Z::new((0i32, 0i32)));
        props.insert("source_type".into(), Z::from(2u32));
        let streams = Z::new(vec![(42u32, props)]);
        let mut results: HashMap<String, Z<'static>> = HashMap::new();
        results.insert("streams".into(), streams);
        results.insert("restore_token".into(), Z::from("tok-9".to_string()));
        let neutral = bus::from_variant(&Z::new(results)).expect("convert");
        match portal::parse_start_response(0, &neutral).expect("parse") {
            StartOutcome::Started {
                streams,
                restore_token,
            } => {
                assert_eq!(streams[0].node_id, 42);
                assert_eq!(streams[0].size, Some((1280, 720)));
                assert_eq!(restore_token.as_deref(), Some("tok-9"));
            }
            other => panic!("{other:?}"),
        }
        assert!(bus::to_variant(&Value::Array(vec![])).is_none());
        assert_eq!(bus::to_variant(&Value::U32(3)), Some(Z::from(3u32)));
    }
}
