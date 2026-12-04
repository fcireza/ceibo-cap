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
use std::sync::{Arc, Mutex};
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

    pub fn is_cancelled(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// Época de cancelación: cada arranque (`claim`) recibe un `CancelToken` NUEVO que pasa a ser el
/// vigente, y `cancel` solo cancela el vigente. Así una cancelación pedida justo después de
/// reservar el arranque (antes de que empiece el flujo) se respeta, y una cancelación de un
/// arranque anterior nunca alcanza a uno posterior (no hay bandera que reiniciar).
#[derive(Debug, Default)]
pub struct CancelHub {
    current: Mutex<CancelToken>,
}

impl CancelHub {
    /// Abre una época nueva. Llamarla al reservar `Starting`, antes de que la fase sea visible.
    pub fn claim(&self) -> CancelToken {
        let fresh = CancelToken::default();
        if let Ok(mut cur) = self.current.lock() {
            *cur = fresh.clone();
        }
        fresh
    }

    /// Cancela la época vigente (la del arranque en curso, si lo hay).
    pub fn cancel(&self) {
        if let Ok(cur) = self.current.lock() {
            cur.cancel();
        }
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
    /// El dueño del servicio del portal ya no es el que había al conectar (se reinició o
    /// desapareció): ninguna respuesta posterior es de fiar.
    PortalChanged,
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
            Self::PortalChanged => f.write_str(
                "El portal de captura se reinició o cambió durante la grabación (el servicio D-Bus \
                 tiene otro propietario): se descarta su respuesta. Vuelve a intentarlo.",
            ),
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

/// Señal `Response(u code, a{sv} results)` de un `Request`, con la ruta del objeto y el nombre
/// único del remitente tal como los vio el bus (el bus pone el remitente: no se puede falsear
/// desde otro proceso, a diferencia de la ruta, que cualquiera puede adivinar).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub path: String,
    pub sender: Option<String>,
    pub code: u32,
    pub results: Value,
}

/// Decisión sobre una `Response` recibida (ver `accept_response`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Accept,
    /// Es de otro `Request`.
    WrongPath,
    /// La señal no trae remitente (o viene vacío).
    MissingSender,
    /// Otro remitente que el dueño del portal: falsa, o el portal cambió de dueño (el llamador
    /// lo distingue preguntando por el dueño actual).
    SenderMismatch,
    /// No hay dueño conocido del portal: no se acepta nada.
    NoOwner,
}

/// Una `Response` solo vale si viene del dueño de `org.freedesktop.portal.Desktop` (`owner`,
/// su nombre único al conectar) y de la ruta esperada. Pura: no consulta el bus.
pub fn accept_response(
    owner: Option<&str>,
    sender: Option<&str>,
    path: &str,
    expected_path: &str,
) -> Verdict {
    let Some(owner) = owner.filter(|o| !o.is_empty()) else {
        return Verdict::NoOwner;
    };
    if path != expected_path {
        return Verdict::WrongPath;
    }
    match sender.filter(|s| !s.is_empty()) {
        None => Verdict::MissingSender,
        Some(s) if s == owner => Verdict::Accept,
        Some(_) => Verdict::SenderMismatch,
    }
}

/// `Ok` si el dueño actual del portal sigue siendo el de la conexión; si no (otro, o nadie),
/// `PortalChanged`.
pub fn check_owner(connected: &str, current: Option<&str>) -> Result<(), WaylandError> {
    match current {
        Some(c) if c == connected => Ok(()),
        _ => Err(WaylandError::PortalChanged),
    }
}

/// Cada cuántos trozos de espera vacíos se vuelve a preguntar por el dueño del portal.
const OWNER_CHECK_EVERY: u32 = 25;

/// El cliente D-Bus del portal. Quien lo implemente debe retener TODA señal `Response` que
/// llegue desde su creación (suscripción previa a las llamadas, sin carreras) y entregarla
/// solo a quien espere esa ruta exacta, con su `path` y `sender` (el flujo decide con
/// `accept_response`; el bus no filtra por remitente).
pub trait PortalBus: Send {
    /// Nombre único que era dueño de `org.freedesktop.portal.Desktop` al conectar.
    fn portal_owner(&self) -> &str;
    /// Dueño ACTUAL (`org.freedesktop.DBus.GetNameOwner`); `None` si nadie lo tiene.
    fn current_portal_owner(&mut self) -> Result<Option<String>, WaylandError>;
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
///
/// Solo devuelve una `Response` aceptada por `accept_response` (remitente = `owner`). Una
/// ignorada (falsa, sin remitente) gasta un trozo del plazo, así que inundar no puede alargar
/// la espera; si el dueño del portal cambió, falla con `PortalChanged`.
fn wait_cancellable(
    bus: &mut dyn PortalBus,
    path: &str,
    timeout: Duration,
    cancel: &CancelToken,
    poll: Duration,
    owner: &str,
) -> Result<Option<Response>, WaylandError> {
    // El plazo se cuenta con los trozos ya esperados (cada `None` agotó su trozo), no con el
    // reloj: así no depende de cuánto tarde en correr el hilo.
    let mut waited = Duration::ZERO;
    let mut idle = 0u32;
    check_owner(owner, bus.current_portal_owner()?.as_deref())?;
    loop {
        if cancel.is_cancelled() {
            return Err(WaylandError::Cancelled);
        }
        let left = timeout.saturating_sub(waited);
        if left.is_zero() {
            return Ok(None);
        }
        let slice = left.min(poll.max(Duration::from_millis(1)));
        match bus.wait_response(path, slice)? {
            Some(r) => match accept_response(Some(owner), r.sender.as_deref(), &r.path, path) {
                Verdict::Accept => return Ok(Some(r)),
                Verdict::SenderMismatch => {
                    // ¿Falsa, o el portal cambió de dueño? Solo el bus lo sabe.
                    check_owner(owner, bus.current_portal_owner()?.as_deref())?;
                    waited += slice;
                }
                Verdict::WrongPath | Verdict::MissingSender | Verdict::NoOwner => waited += slice,
            },
            None => {
                waited += slice;
                idle += 1;
                if idle.is_multiple_of(OWNER_CHECK_EVERY) {
                    check_owner(owner, bus.current_portal_owner()?.as_deref())?;
                }
            }
        }
    }
}

struct Ctl<'a> {
    timeouts: Timeouts,
    cancel: &'a CancelToken,
    /// Dueño del portal al conectar: el único remitente cuyas `Response` valen.
    owner: &'a str,
}

fn wait_ok(
    bus: &mut dyn PortalBus,
    path: &str,
    timeout: Duration,
    ctl: &Ctl,
    stage: &'static str,
) -> Result<Value, WaylandError> {
    let Some(resp) =
        wait_cancellable(bus, path, timeout, ctl.cancel, ctl.timeouts.poll, ctl.owner)?
    else {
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
    let owner = bus.portal_owner().to_string();
    let ctl = Ctl {
        timeouts,
        cancel,
        owner: &owner,
    };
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
        ctl.owner,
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

/// Elementos de GStreamer que usa el pipeline (`gst_normalized_args`), con el paquete Debian
/// que los trae: `pipewiresrc` (plugin de PipeWire) y `videoconvert`, `videorate` y
/// `compositor` (gst-plugins-base en una instalación normal). `fdsink` es de GStreamer mismo.
pub const REQUIRED_GST_ELEMENTS: [(&str, &str); 4] = [
    ("pipewiresrc", "gstreamer1.0-pipewire"),
    ("videoconvert", "gstreamer1.0-plugins-base"),
    ("videorate", "gstreamer1.0-plugins-base"),
    ("compositor", "gstreamer1.0-plugins-base"),
];

/// Antes de abrir el selector: que existan `gst-launch-1.0` y cada elemento de
/// `REQUIRED_GST_ELEMENTS` (`gst_inspect(nombre)` es el comando que lo comprueba).
pub fn preflight_with(
    gst_launch: Command,
    gst_inspect: impl Fn(&str) -> Command,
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
    for (element, package) in REQUIRED_GST_ELEMENTS {
        match run_with_deadline(gst_inspect(element), timeout) {
            Ok(true) => {}
            Err(e) if e.kind() == io::ErrorKind::TimedOut => {
                return Err(WaylandError::Timeout(match element {
                    "pipewiresrc" => "gst-inspect-1.0 pipewiresrc",
                    "videoconvert" => "gst-inspect-1.0 videoconvert",
                    "videorate" => "gst-inspect-1.0 videorate",
                    _ => "gst-inspect-1.0 compositor",
                }))
            }
            _ if element == "pipewiresrc" => {
                return Err(WaylandError::Missing(
                    "Falta el plugin de PipeWire para GStreamer (pipewiresrc). Instálalo \
                     (Debian/Ubuntu: gstreamer1.0-pipewire; Fedora: gstreamer1-plugin-pipewire; \
                     Arch: gst-plugin-pipewire)."
                        .into(),
                ))
            }
            _ => {
                return Err(WaylandError::Missing(format!(
                    "Falta el elemento de GStreamer «{element}» (gst-plugins-base) para grabar en \
                     Wayland. Instálalo (Debian/Ubuntu: {package}; Fedora: \
                     gstreamer1-plugins-base; Arch: gst-plugins-base)."
                )))
            }
        }
    }
    Ok(())
}

pub fn preflight() -> Result<(), WaylandError> {
    let mut launch = Command::new("gst-launch-1.0");
    launch.arg("--version");
    preflight_with(
        launch,
        |element| {
            let mut inspect = Command::new("gst-inspect-1.0");
            inspect.arg(element);
            inspect
        },
        PREFLIGHT_TIMEOUT,
    )
}

/// Lado máximo aceptado (x264 y los búferes de GStreamer no están pensados para más).
pub const MAX_DIMENSION: i32 = 16384;

/// Tamaño de salida: el del primer stream, redondeado HACIA ABAJO a par (libx264 en yuv420p
/// exige ancho y alto pares; se pierde como mucho 1 píxel por lado, sin deformar). Error
/// (`NoSize`) si algún lado queda menor que 2 (cero, negativo o 1) o mayor que `MAX_DIMENSION`.
pub fn even_size(width: i32, height: i32) -> Result<(i32, i32), WaylandError> {
    let even = |v: i32| v & !1;
    let (w, h) = (even(width), even(height));
    if w < 2 || h < 2 || w > MAX_DIMENSION || h > MAX_DIMENSION {
        return Err(WaylandError::NoSize);
    }
    Ok((w, h))
}

/// Argumentos de `gst-launch-1.0`: leen el nodo PipeWire por el fd heredado y escriben BGRx
/// crudo de `size` (par, ver `even_size`) por stdout, a `fps` cuadros por segundo.
///
/// Política de tamaño (la misma que la captura de Windows): el tamaño de salida es el PRIMER
/// tamaño negociado redondeado a par y no cambia nunca; la grabación no se reinicia. Un
/// cuadro mayor (una ventana que crece, o el píxel impar de más) se recorta por abajo y a la
/// derecha; uno menor se completa con negro opaco por abajo y a la derecha. Lo hace
/// `compositor` (gst-plugins-base) con UN solo pad de entrada en (0,0) sin escalar —su tamaño
/// de salida lo fija el filtro de caps de aguas abajo y el fondo es `black`—. Sirve igual para
/// el píxel impar que para el redimensionado, a diferencia de `videocrop`/`videobox`, cuyos
/// valores son fijos y no se adaptan al tamaño que llegue. Nunca se usa `videoscale`: no
/// deforma el contenido. Sin verificar contra PipeWire real.
pub fn gst_normalized_args(
    pipewire_fd: i32,
    node_id: u32,
    fps: u32,
    size: (i32, i32),
) -> Result<Vec<String>, WaylandError> {
    let (w, h) = size;
    if even_size(w, h)? != (w, h) {
        return Err(WaylandError::NoSize);
    }
    if fps == 0 {
        return Err(WaylandError::Malformed("fps cero".into()));
    }
    Ok([
        "-q".to_string(),
        "compositor".into(),
        "name=mix".into(),
        "background=black".into(),
        "!".into(),
        format!("video/x-raw,format=BGRx,width={w},height={h},framerate={fps}/1"),
        "!".into(),
        "fdsink".into(),
        "fd=1".into(),
        "pipewiresrc".into(),
        format!("fd={pipewire_fd}"),
        format!("path={node_id}"),
        "do-timestamp=true".into(),
        "!".into(),
        "videoconvert".into(),
        "!".into(),
        "videorate".into(),
        "!".into(),
        format!("video/x-raw,format=BGRx,framerate={fps}/1"),
        "!".into(),
        "mix.".into(),
    ]
    .to_vec())
}

/// `gst-launch-1.0` leyendo el nodo `node_id` por el fd heredado, con salida de `size` (par).
pub fn gst_command(
    fd: &PipeFd,
    node_id: u32,
    fps: u32,
    size: (i32, i32),
    verbose: bool,
) -> Result<Command, WaylandError> {
    let mut cmd = Command::new("gst-launch-1.0");
    cmd.args(gst_normalized_args(fd.raw(), node_id, fps, size)?)
        .stdin(Stdio::null())
        .stderr(if verbose {
            Stdio::inherit()
        } else {
            Stdio::null()
        });
    #[cfg(unix)]
    crate::fd_inherit::inherit_in_child(&mut cmd, fd.raw());
    Ok(cmd)
}

/// `ffmpeg` con stdin en una tubería (la llena GStreamer).
pub fn ffmpeg_command(args: &[String], verbose: bool) -> Command {
    let mut cmd = Command::new("ffmpeg");
    // Sin banner ni cinta de progreso: la salida de error solo lleva avisos y errores (se registra).
    cmd.args(["-hide_banner", "-nostats", "-loglevel", "warning"])
        .args(args)
        .stdout(Stdio::null())
        .stderr(if verbose {
            Stdio::inherit()
        } else {
            Stdio::null()
        });
    cmd
}

/// El proceso de GStreamer de una grabación en curso.
pub struct Gst {
    child: Child,
    /// Estado con el que GStreamer ya había terminado POR SU CUENTA cuando se lo fue a detener.
    early_exit: Option<std::process::ExitStatus>,
}

impl Gst {
    fn new(child: Child) -> Self {
        Self {
            child,
            early_exit: None,
        }
    }

    /// Lo detiene: al cerrarse su stdout, ffmpeg ve el fin de la entrada y cierra el archivo.
    pub fn stop(&mut self) {
        if self.early_exit.is_none() {
            if let Ok(Some(status)) = self.child.try_wait() {
                self.early_exit = Some(status);
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// `Some(estado)` si terminó con error antes de que se lo detuviera (tras `stop`).
    pub fn failed_early(&self) -> Option<std::process::ExitStatus> {
        self.early_exit.filter(|s| !s.success())
    }
}

impl Drop for Gst {
    fn drop(&mut self) {
        self.stop();
    }
}

// ---------------------------------------------------------------- registro de errores

/// Nombre del registro (junto al archivo de ajustes): se trunca en cada arranque.
pub const LOG_FILE: &str = "wayland-last.log";
/// Lo que se conserva en memoria de la salida de error de cada proceso.
pub const TAIL_BYTES: usize = 4096;
/// Tope del archivo de registro (no crece sin límite si ffmpeg es muy hablador).
const LOG_MAX_BYTES: usize = 256 * 1024;

pub fn log_path(settings_path: &Path) -> PathBuf {
    settings_path.with_file_name(LOG_FILE)
}

/// Cola acotada (últimos `TAIL_BYTES`) de las líneas de un proceso.
#[derive(Default)]
struct Tail(Vec<u8>);

impl Tail {
    fn push_line(&mut self, line: &str) {
        self.0.extend_from_slice(line.as_bytes());
        self.0.push(b'\n');
        if self.0.len() > TAIL_BYTES {
            let cut = self.0.len() - TAIL_BYTES;
            self.0.drain(..cut);
        }
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0).trim().to_string()
    }
}

/// Nada que pueda delatar el `restore_token` llega al registro: ese nombre nunca se escribe.
fn sanitize(line: &str) -> String {
    if line.to_ascii_lowercase().contains("restore_token") {
        "[línea omitida: menciona restore_token]".into()
    } else {
        line.to_string()
    }
}

/// La salida de error de GStreamer y de ffmpeg de una grabación, en memoria (cola) y en
/// `wayland-last.log` (permisos 0600). Es solo diagnóstico: si el archivo no se puede crear
/// se sigue sin él.
pub struct PipeLog {
    path: PathBuf,
    file: Mutex<Option<std::fs::File>>,
    gst: Mutex<Tail>,
    ffmpeg: Mutex<Tail>,
    readers: Mutex<Vec<std::thread::JoinHandle<()>>>,
}

#[derive(Clone, Copy)]
enum Source {
    Gst,
    Ffmpeg,
}

impl PipeLog {
    /// Crea (o trunca) el registro.
    pub fn open(path: &Path) -> Arc<Self> {
        let file = open_private(path).ok();
        Arc::new(Self {
            path: path.to_path_buf(),
            file: Mutex::new(file),
            gst: Mutex::default(),
            ffmpeg: Mutex::default(),
            readers: Mutex::default(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn write_line(&self, tag: &str, line: &str) {
        use std::io::Write;
        if let Ok(mut f) = self.file.lock() {
            if let Some(file) = f.as_mut() {
                let over = file.metadata().map(|m| m.len() as usize).unwrap_or(0) > LOG_MAX_BYTES;
                if !over {
                    let _ = writeln!(file, "[{tag}] {line}");
                }
            }
        }
    }

    /// Una nota nuestra (error del portal, comando lanzado…).
    pub fn note(&self, line: &str) {
        self.write_line("ceibo", &sanitize(line));
    }

    fn pump<R: io::Read + Send + 'static>(self: &Arc<Self>, src: Source, mut r: R, tee: bool) {
        let me = self.clone();
        let handle = std::thread::spawn(move || {
            let tag = match src {
                Source::Gst => "gst",
                Source::Ffmpeg => "ffmpeg",
            };
            let mut buf = [0u8; 1024];
            let mut line = Vec::new();
            let flush = |line: &mut Vec<u8>| {
                if line.is_empty() {
                    return;
                }
                let text = sanitize(&String::from_utf8_lossy(line));
                line.clear();
                me.write_line(tag, &text);
                if let Ok(mut t) = match src {
                    Source::Gst => me.gst.lock(),
                    Source::Ffmpeg => me.ffmpeg.lock(),
                } {
                    t.push_line(&text);
                }
                if tee {
                    eprintln!("{text}");
                }
            };
            while let Ok(n) = r.read(&mut buf) {
                if n == 0 {
                    break;
                }
                for &b in &buf[..n] {
                    // ffmpeg separa sus avisos de progreso con `\r`.
                    if b == b'\n' || b == b'\r' {
                        flush(&mut line);
                    } else if line.len() < 4096 {
                        line.push(b);
                    }
                }
            }
            flush(&mut line);
        });
        if let Ok(mut r) = self.readers.lock() {
            r.push(handle);
        }
    }

    /// Espera (acotado) a que los lectores lleguen al fin de la salida; ya no hay procesos vivos.
    pub fn settle(&self, bound: Duration) {
        let handles = self
            .readers
            .lock()
            .map(|mut r| std::mem::take(&mut *r))
            .unwrap_or_default();
        let deadline = Instant::now() + bound;
        for h in handles {
            while !h.is_finished() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(5));
            }
            if h.is_finished() {
                let _ = h.join();
            }
        }
    }

    /// Últimas líneas de cada proceso: (gst, ffmpeg).
    pub fn tails(&self) -> (String, String) {
        let t = |m: &Mutex<Tail>| m.lock().map(|t| t.text()).unwrap_or_default();
        (t(&self.gst), t(&self.ffmpeg))
    }

    /// Mensaje corto para una notificación: el motivo y dónde está el registro.
    pub fn short_message(&self, what: &str) -> String {
        format!("{what} Detalles en {}.", self.path.display())
    }

    /// Mensaje para la terminal: el motivo, la ruta del registro y la cola de cada proceso.
    pub fn long_message(&self, what: &str) -> String {
        let (gst, ffmpeg) = self.tails();
        let mut m = format!("{what} Registro: {}", self.path.display());
        for (name, text) in [("gst-launch-1.0", gst), ("ffmpeg", ffmpeg)] {
            if !text.is_empty() {
                m.push_str(&format!("\n--- {name} (últimas líneas) ---\n{text}"));
            }
        }
        m
    }
}

#[cfg(unix)]
fn open_private(path: &Path) -> io::Result<std::fs::File> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    // Un archivo que ya existía conserva sus permisos: se fuerzan.
    f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    Ok(f)
}

#[cfg(not(unix))]
fn open_private(path: &Path) -> io::Result<std::fs::File> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::File::create(path)
}

/// Como `spawn_pipeline`, capturando la salida de error de ambos procesos en `log`
/// (`tee_gst`: además la repite en stderr al instante, el sentido de `verbose`).
pub fn spawn_pipeline_logged(
    mut gst: Command,
    mut ffmpeg: Command,
    log: &Arc<PipeLog>,
    tee_gst: bool,
) -> io::Result<(Child, Gst)> {
    gst.stderr(Stdio::piped());
    ffmpeg.stderr(Stdio::piped());
    let (mut child, mut g) = spawn_pipeline(gst, ffmpeg)?;
    if let Some(e) = g.child.stderr.take() {
        log.pump(Source::Gst, e, tee_gst);
    }
    if let Some(e) = child.stderr.take() {
        log.pump(Source::Ffmpeg, e, false);
    }
    Ok((child, g))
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
        Ok(f) => Ok((f, Gst::new(gst_child))),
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
    pub log: Arc<PipeLog>,
    pub _session: Held,
}

impl WaylandHold {
    /// Tras `finish_recording`: si GStreamer murió solo con error, el motivo; `None` si no.
    pub fn gst_failure(&self) -> Option<String> {
        self.gst.failed_early().map(|st| match st.code() {
            Some(c) => format!("GStreamer (gst-launch-1.0) terminó con error (código {c})."),
            None => "GStreamer (gst-launch-1.0) terminó con error.".to_string(),
        })
    }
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
    // El primer tamaño negociado, a par: es el de todo el archivo (ver `gst_normalized_args`).
    let (w, h) = even_size(capture.size.0, capture.size.1)?;
    let input = portal::ffmpeg_rawvideo_input_args(w, h, req.settings.fps)?;
    let screen = (
        u32::try_from(w).map_err(|_| WaylandError::NoSize)?,
        u32::try_from(h).map_err(|_| WaylandError::NoSize)?,
    );
    req.video_input = Some(input);
    req.screen_size = Some(screen);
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
    log: &Arc<PipeLog>,
) -> Result<(Child, WaylandHold), WaylandError> {
    let size = even_size(capture.size.0, capture.size.1)?;
    let gst = gst_command(&capture.fd, capture.node_id, fps, size, verbose)?;
    let ffmpeg = ffmpeg_command(ffmpeg_args, false);
    log.note(&format!(
        "lanzando gst-launch-1.0 (nodo {}) y ffmpeg ({} argumentos)",
        capture.node_id,
        ffmpeg_args.len()
    ));
    let (child, gst) = spawn_pipeline_logged(gst, ffmpeg, log, verbose).map_err(|e| {
        log.note(&format!("no se pudo lanzar: {e}"));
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
            log: log.clone(),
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
        /// Nombre único dueño de `DEST` al conectar: el único remitente cuyas `Response` valen.
        owner: String,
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

    /// `org.freedesktop.DBus.GetNameOwner(DEST)`: `None` si nadie tiene el nombre.
    fn name_owner(conn: &Connection) -> Result<Option<String>, WaylandError> {
        match conn.call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "GetNameOwner",
            &(DEST,),
        ) {
            Ok(reply) => reply
                .body()
                .deserialize::<String>()
                .map(Some)
                .map_err(|e| WaylandError::Malformed(e.to_string())),
            Err(zbus::Error::MethodError(name, _, _))
                if name.as_str().ends_with("NameHasNoOwner") =>
            {
                Ok(None)
            }
            Err(e) => Err(map_err(e)),
        }
    }

    /// Dueño del portal; si aún no corre se lo activa por D-Bus (`StartServiceByName`), como
    /// haría la primera llamada de `CreateSession`.
    fn resolve_owner(conn: &Connection) -> Result<String, WaylandError> {
        if let Some(o) = name_owner(conn)? {
            return Ok(o);
        }
        let _ = conn.call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "StartServiceByName",
            &(DEST, 0u32),
        );
        name_owner(conn)?.ok_or_else(|| WaylandError::NoPortal(format!("{DEST} no tiene dueño")))
    }

    impl RealBus {
        pub fn connect() -> Result<Self, WaylandError> {
            let conn = Connection::session().map_err(|e| WaylandError::NoPortal(e.to_string()))?;
            // Antes de suscribirse: si falla no queda ningún hilo oyente que parar.
            let owner = resolve_owner(&conn)?;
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
                let header = msg.header();
                let Some(path) = header.path().map(|p| p.to_string()) else {
                    return true;
                };
                // El remitente lo pone el bus; el flujo lo compara con el dueño del portal.
                let sender = header.sender().map(|s| s.to_string());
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
                    path: path.clone(),
                    sender,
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
                owner,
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
        fn portal_owner(&self) -> &str {
            &self.owner
        }

        fn current_portal_owner(&mut self) -> Result<Option<String>, WaylandError> {
            name_owner(&self.conn)
        }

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
        fn portal_owner(&self) -> &str {
            ""
        }
        fn current_portal_owner(&mut self) -> Result<Option<String>, WaylandError> {
            Ok(None)
        }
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

    /// Dueño del servicio del portal al «conectar» (`PortalBus::portal_owner`).
    const OWNER: &str = ":1.10";

    struct Mock {
        log: Arc<Mutex<Log>>,
        create: VecDeque<Step>,
        select: VecDeque<Step>,
        start: VecDeque<Step>,
        open: VecDeque<Result<(), WaylandError>>,
        inbox: Vec<(String, Response)>,
        /// Dueño actual del nombre (`None` = nadie); lo que contestaría `GetNameOwner` ahora.
        current: Option<String>,
        /// Al recibir esta llamada el dueño actual pasa a ser el indicado (el portal se reinicia).
        switch_at: Option<(&'static str, Option<String>)>,
    }

    impl Default for Mock {
        fn default() -> Self {
            Self {
                log: Arc::default(),
                create: VecDeque::new(),
                select: VecDeque::new(),
                start: VecDeque::new(),
                open: VecDeque::new(),
                inbox: Vec::new(),
                current: Some(OWNER.into()),
                switch_at: None,
            }
        }
    }

    /// `Response` de la ruta `path` enviada por `sender`.
    fn signal(path: &str, sender: Option<&str>, code: u32, results: Value) -> (String, Response) {
        (
            path.to_string(),
            Response {
                path: path.to_string(),
                sender: sender.map(str::to_string),
                code,
                results,
            },
        )
    }

    /// Ruta del primer `Request` del flujo (`ceibo_req_1`, enviado desde `:1.42`).
    const FIRST_REQUEST: &str = "/org/freedesktop/portal/desktop/request/1_42/ceibo_req_1";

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
            if let Some((at, new)) = &self.switch_at {
                if *at == method {
                    self.current = new.clone();
                }
            }
            step.call?;
            let path = handle(options);
            if let Some((code, results)) = step.response {
                let on = step.on_path.unwrap_or_else(|| path.clone());
                self.inbox.push(signal(&on, Some(OWNER), code, results));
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
        fn portal_owner(&self) -> &str {
            OWNER
        }
        fn current_portal_owner(&mut self) -> Result<Option<String>, WaylandError> {
            Ok(self.current.clone())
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

    // ---- remitente de las `Response` (solo vale la del dueño del portal)

    const FORGER: &str = ":1.66";
    const EXPECTED: &str = "/org/freedesktop/portal/desktop/request/1_42/ceibo_req_1";

    #[test]
    fn accept_response_only_accepts_the_owner_on_the_expected_path() {
        use Verdict::*;
        let o = Some(OWNER);
        let cases = [
            // (owner, sender, path, esperado)
            (o, Some(OWNER), EXPECTED, Accept),
            (o, Some(FORGER), EXPECTED, SenderMismatch),
            (o, Some(OWNER), "/otra/ruta", WrongPath),
            (o, Some(FORGER), "/otra/ruta", WrongPath),
            (o, None, EXPECTED, MissingSender),
            (o, Some(""), EXPECTED, MissingSender),
            // El dueño cambió (el portal se reinició): el remitente nuevo ya no es el de antes.
            (o, Some(":1.77"), EXPECTED, SenderMismatch),
            // Sin dueño conocido nada se acepta, ni siquiera un remitente que «coincide».
            (None, Some(OWNER), EXPECTED, NoOwner),
            (Some(""), Some(""), EXPECTED, NoOwner),
            (None, None, EXPECTED, NoOwner),
            // Comparación exacta: ni prefijos ni mayúsculas.
            (o, Some(":1.1"), EXPECTED, SenderMismatch),
            (o, Some(":1.100"), EXPECTED, SenderMismatch),
        ];
        for (owner, sender, path, want) in cases {
            assert_eq!(
                accept_response(owner, sender, path, EXPECTED),
                want,
                "{owner:?} {sender:?} {path}"
            );
        }
    }

    #[test]
    fn check_owner_flags_a_restart_or_a_vanished_portal_with_a_spanish_message() {
        assert_eq!(check_owner(OWNER, Some(OWNER)), Ok(()));
        for current in [Some(":1.77"), Some(""), None] {
            let e = check_owner(OWNER, current).expect_err("cambió el dueño");
            assert_eq!(e, WaylandError::PortalChanged, "{current:?}");
        }
        assert_eq!(
            WaylandError::PortalChanged.to_string(),
            "El portal de captura se reinició o cambió durante la grabación (el servicio D-Bus \
             tiene otro propietario): se descarta su respuesta. Vuelve a intentarlo."
        );
    }

    #[test]
    fn a_response_from_another_sender_is_ignored_until_the_deadline() {
        let mut m = happy();
        m.create = VecDeque::from([Step {
            call: Ok(()),
            response: None,
            on_path: None,
        }]);
        m.inbox.push(signal(
            FIRST_REQUEST,
            Some(FORGER),
            0,
            session("/evil/session"),
        ));
        assert_eq!(
            err(open_capture(&mut m, None, T)),
            WaylandError::Timeout("CreateSession")
        );
        // Se siguió esperando después de la falsa: hubo al menos una espera más.
        assert!(m.log.lock().expect("log").waits.len() >= 2);
        assert_eq!(calls(&m), ["CreateSession"]);
    }

    #[test]
    fn a_response_without_a_sender_is_ignored_too() {
        let mut m = happy();
        m.create = VecDeque::from([Step {
            call: Ok(()),
            response: None,
            on_path: None,
        }]);
        m.inbox
            .push(signal(FIRST_REQUEST, None, 0, session("/evil/session")));
        assert_eq!(
            err(open_capture(&mut m, None, T)),
            WaylandError::Timeout("CreateSession")
        );
    }

    #[test]
    fn a_forged_response_does_not_hide_the_real_one() {
        let mut m = happy();
        m.inbox.push(signal(
            FIRST_REQUEST,
            Some(FORGER),
            0,
            session("/evil/session"),
        ));
        let c = open_capture(&mut m, None, T).expect("capture");
        assert_eq!(c.session, SESSION);
        assert_eq!(c.node_id, 57);
    }

    #[test]
    fn a_forged_cancel_or_failure_code_does_not_abort_the_flow() {
        for code in [1, 2] {
            let mut m = happy();
            m.inbox
                .push(signal(FIRST_REQUEST, Some(FORGER), code, dict(vec![])));
            assert!(open_capture(&mut m, None, T).is_ok(), "código {code}");
        }
    }

    #[test]
    fn a_portal_that_changed_owner_is_a_failure_not_a_response() {
        let mut m = happy();
        m.current = Some(":1.77".into());
        let e = err(open_capture(&mut m, None, T));
        assert_eq!(e, WaylandError::PortalChanged);
        assert_eq!(calls(&m), ["CreateSession"], "no hay sesión que cerrar");
        let mut m = happy();
        m.current = None;
        assert_eq!(
            err(open_capture(&mut m, None, T)),
            WaylandError::PortalChanged
        );
    }

    #[test]
    fn an_owner_change_mid_session_closes_the_session_and_never_opens_the_fd() {
        let mut m = happy();
        m.switch_at = Some(("Start", Some(":1.77".into())));
        let e = err(open_capture(&mut m, None, T));
        assert_eq!(e, WaylandError::PortalChanged);
        let c = calls(&m);
        assert!(c.contains(&format!("Close {SESSION}")), "{c:?}");
        assert!(!c.contains(&"OpenPipeWireRemote".to_string()), "{c:?}");
        // Un cambio de dueño no se reintenta sin token como si fuera un rechazo del token.
        assert_eq!(c.iter().filter(|x| *x == "CreateSession").count(), 1);
    }

    #[test]
    fn the_new_owner_answering_is_not_accepted_either() {
        // El portal se reinició y el dueño nuevo contesta con la ruta correcta: fallo claro.
        let mut m = happy();
        m.create = VecDeque::from([Step {
            call: Ok(()),
            response: None,
            on_path: None,
        }]);
        m.switch_at = Some(("CreateSession", Some(":1.77".into())));
        m.inbox
            .push(signal(FIRST_REQUEST, Some(":1.77"), 0, session(SESSION)));
        assert_eq!(
            err(open_capture(&mut m, None, T)),
            WaylandError::PortalChanged
        );
    }

    // ---- tamaños pares y política de tamaño

    #[test]
    fn even_size_rounds_down_to_even_and_rejects_the_unusable() {
        for (w, h, want) in [
            (1920, 1080, (1920, 1080)),
            (1921, 1080, (1920, 1080)),
            (1920, 1081, (1920, 1080)),
            (1921, 1081, (1920, 1080)),
            (2, 2, (2, 2)),
            (3, 3, (2, 2)),
            (1366, 768, (1366, 768)),
            (1365, 767, (1364, 766)),
            (MAX_DIMENSION, MAX_DIMENSION, (MAX_DIMENSION, MAX_DIMENSION)),
            (MAX_DIMENSION + 1, 2, (MAX_DIMENSION, 2)),
        ] {
            assert_eq!(even_size(w, h), Ok(want), "{w}x{h}");
            let (ew, eh) = want;
            assert!(ew % 2 == 0 && eh % 2 == 0 && w - ew <= 1 && h - eh <= 1);
        }
        for (w, h) in [
            (0, 0),
            (0, 1080),
            (1920, 0),
            (1, 1080),
            (1920, 1),
            (1, 1),
            (-2, 1080),
            (1920, -1),
            (i32::MIN, i32::MIN),
            (i32::MAX, 1080),
            (1080, i32::MAX),
            (MAX_DIMENSION + 2, 2),
            (2, MAX_DIMENSION + 2),
        ] {
            assert_eq!(even_size(w, h), Err(WaylandError::NoSize), "{w}x{h}");
        }
    }

    fn strs(a: &[&str]) -> Vec<String> {
        a.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn the_pipeline_pads_or_crops_every_frame_to_the_fixed_output_size() {
        assert_eq!(
            gst_normalized_args(7, 57, 30, (1920, 1080)).expect("args"),
            strs(&[
                "-q",
                "compositor",
                "name=mix",
                "background=black",
                "!",
                "video/x-raw,format=BGRx,width=1920,height=1080,framerate=30/1",
                "!",
                "fdsink",
                "fd=1",
                "pipewiresrc",
                "fd=7",
                "path=57",
                "do-timestamp=true",
                "!",
                "videoconvert",
                "!",
                "videorate",
                "!",
                "video/x-raw,format=BGRx,framerate=30/1",
                "!",
                "mix.",
            ])
        );
    }

    #[test]
    fn the_pipeline_never_scales_so_content_is_not_distorted() {
        let args = gst_normalized_args(7, 57, 60, (1280, 720)).expect("args");
        let joined = args.join(" ");
        assert!(!joined.contains("videoscale"), "{joined}");
        // El tamaño de salida solo aparece en las capas de salida, nunca en el pad de entrada.
        assert!(!joined.contains("sink_0::width"), "{joined}");
        assert!(!joined.contains("sink_0::height"), "{joined}");
        assert_eq!(joined.matches("width=1280").count(), 1);
        assert!(joined.contains("framerate=60/1"));
    }

    #[test]
    fn the_pipeline_builder_refuses_odd_or_invalid_sizes_and_zero_fps() {
        for size in [(1921, 1080), (1920, 1081), (0, 0), (-2, 2), (2, -2), (1, 2)] {
            assert_eq!(
                gst_normalized_args(7, 57, 30, size),
                Err(WaylandError::NoSize),
                "{size:?}"
            );
        }
        assert!(matches!(
            gst_normalized_args(7, 57, 0, (1920, 1080)),
            Err(WaylandError::Malformed(_))
        ));
    }

    #[test]
    fn every_element_of_the_pipeline_is_checked_by_the_preflight() {
        let args = gst_normalized_args(7, 57, 30, (1920, 1080)).expect("args");
        let known: Vec<&str> = REQUIRED_GST_ELEMENTS
            .iter()
            .map(|(n, _)| *n)
            .chain(["fdsink"]) // coreelements: viene con GStreamer
            .collect();
        for a in &args {
            let is_element = !a.starts_with('-')
                && a != "!"
                && !a.contains('=')
                && !a.contains('/')
                && !a.ends_with('.');
            if is_element {
                assert!(known.contains(&a.as_str()), "{a} no está en el preflight");
            }
        }
    }

    #[test]
    fn apply_capture_uses_the_even_size_of_the_first_negotiated_size() {
        let mut m = happy();
        m.start = VecDeque::from([ok(started(57, Some((1921, 1081)), None))]);
        let c = open_capture(&mut m, None, T).expect("capture");
        assert_eq!(
            c.size,
            (1921, 1081),
            "la captura conserva lo que informó el portal"
        );
        let mut req = ceibo_core::record::RecordRequest::new(
            ceibo_core::record::Target::Screen,
            ceibo_core::settings::Settings::default(),
            "out.mp4".into(),
        );
        apply_capture(&mut req, &c).expect("apply");
        assert_eq!(req.screen_size, Some((1920, 1080)));
        assert_eq!(
            req.video_input.expect("input"),
            portal::ffmpeg_rawvideo_input_args(1920, 1080, 30).expect("args")
        );
    }

    #[test]
    fn apply_capture_rejects_a_size_that_cannot_be_encoded() {
        let mut m = happy();
        m.start = VecDeque::from([ok(started(57, Some((1, 1080)), None))]);
        let c = open_capture(&mut m, None, T).expect("capture");
        let mut req = ceibo_core::record::RecordRequest::new(
            ceibo_core::record::Target::Screen,
            ceibo_core::settings::Settings::default(),
            "out.mp4".into(),
        );
        assert_eq!(apply_capture(&mut req, &c), Err(WaylandError::NoSize));
        assert!(req.video_input.is_none() && req.screen_size.is_none());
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
        let cmd = gst_command(&fd, 57, 30, (1920, 1080), false).expect("cmd");
        assert_eq!(cmd.get_program(), "gst-launch-1.0");
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            gst_normalized_args(fd.raw(), 57, 30, (1920, 1080)).expect("args")
        );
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

    // ---- épocas de cancelación

    #[test]
    fn a_cancel_right_after_the_claim_is_honoured_by_the_flow() {
        let hub = CancelHub::default();
        let token = hub.claim();
        // Pedida antes de que el flujo empiece: no hay nada que reiniciar que la borre.
        hub.cancel();
        let mut m = happy();
        assert_eq!(
            err(open_capture_cancellable(&mut m, None, T, &token)),
            WaylandError::Cancelled
        );
    }

    #[test]
    fn a_cancel_for_one_epoch_never_reaches_the_next() {
        let hub = CancelHub::default();
        let first = hub.claim();
        hub.cancel();
        let second = hub.claim();
        assert!(first.is_cancelled());
        assert!(
            !second.is_cancelled(),
            "una cancelación vieja no cancela el arranque nuevo"
        );
        let mut m = happy();
        assert!(open_capture_cancellable(&mut m, None, T, &second).is_ok());
        hub.cancel();
        assert!(second.is_cancelled());
        // Sin época abierta no pasa nada.
        CancelHub::default().cancel();
    }

    // ---- registro de errores

    fn wait_until_exited(g: &mut Gst) {
        let deadline = Instant::now() + Duration::from_secs(120);
        while g.child.try_wait().expect("try_wait").is_none() {
            assert!(Instant::now() < deadline, "GStreamer no terminó");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_failing_gst_and_ffmpeg_leave_their_error_lines_in_the_log_and_the_message() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("tmp");
        let path = log_path(&dir.path().join("settings.json"));
        assert_eq!(path, dir.path().join("wayland-last.log"));
        let log = PipeLog::open(&path);
        let (mut ffmpeg, mut gst) = spawn_pipeline_logged(
            sh("echo 'no element pipewiresrc' >&2; exit 3"),
            sh("cat > /dev/null; echo 'Invalid data found' >&2; exit 1"),
            &log,
            false,
        )
        .expect("spawn");
        wait_until_exited(&mut gst);
        let r = finish_recording(Ok(()), &mut gst, &mut ffmpeg).expect("stop");
        assert!(!r, "ffmpeg salió con error");
        log.settle(Duration::from_secs(120));
        assert_eq!(gst.failed_early().and_then(|s| s.code()), Some(3));

        let (g, f) = log.tails();
        assert_eq!(
            (g.as_str(), f.as_str()),
            ("no element pipewiresrc", "Invalid data found")
        );
        let file = std::fs::read_to_string(&path).expect("log");
        assert!(file.contains("[gst] no element pipewiresrc"), "{file}");
        assert!(file.contains("[ffmpeg] Invalid data found"), "{file}");
        assert_eq!(
            std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777,
            0o600
        );

        let long = log.long_message("GStreamer terminó con error.");
        assert!(long.contains(&path.display().to_string()));
        assert!(long.contains("no element pipewiresrc") && long.contains("Invalid data found"));
        let short = log.short_message("GStreamer terminó con error.");
        assert_eq!(
            short,
            format!(
                "GStreamer terminó con error. Detalles en {}.",
                path.display()
            )
        );
    }

    #[test]
    fn the_log_is_truncated_and_made_private_on_every_start() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("tmp");
        let path = dir.path().join("wayland-last.log");
        std::fs::write(&path, "viejo\n").expect("write");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).expect("chmod");
        let log = PipeLog::open(&path);
        log.note("nuevo");
        assert_eq!(
            std::fs::read_to_string(&path).expect("read"),
            "[ceibo] nuevo\n"
        );
        assert_eq!(
            std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777,
            0o600
        );
        drop(log);
        let _again = PipeLog::open(&path);
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "");
    }

    #[test]
    fn the_restore_token_never_reaches_the_log_or_the_tails() {
        let dir = tempfile::tempdir().expect("tmp");
        let path = dir.path().join("wayland-last.log");
        let log = PipeLog::open(&path);
        log.note("restore_token=SECRETO-123");
        let (mut ffmpeg, mut gst) = spawn_pipeline_logged(
            sh("echo 'usando restore_token SECRETO-456' >&2; echo visible >&2; exec sleep 300"),
            sh("cat > /dev/null"),
            &log,
            false,
        )
        .expect("spawn");
        // Espera (tope generoso) a que la línea inocente haya llegado.
        let deadline = Instant::now() + Duration::from_secs(120);
        while !log.tails().0.contains("visible") {
            assert!(Instant::now() < deadline, "no llegó la salida de gst");
            std::thread::sleep(Duration::from_millis(5));
        }
        let _ = finish_recording(Ok(()), &mut gst, &mut ffmpeg);
        log.settle(Duration::from_secs(120));
        let all = format!(
            "{}{}{}",
            std::fs::read_to_string(&path).expect("read"),
            log.tails().0,
            log.long_message("x")
        );
        assert!(!all.contains("SECRETO"), "{all}");
        assert!(all.contains("visible"));
    }

    #[test]
    fn the_in_memory_tail_keeps_only_the_last_bytes() {
        let mut t = Tail::default();
        for i in 0..2000 {
            t.push_line(&format!("línea {i}"));
        }
        assert!(t.0.len() <= TAIL_BYTES);
        assert!(t.text().ends_with("línea 1999"));
        assert!(!t.text().contains("línea 0\n"));
    }

    #[test]
    fn ffmpeg_runs_quiet_so_stderr_only_carries_warnings_and_errors() {
        let cmd = ffmpeg_command(&["-i".to_string(), "-".to_string()], false);
        let args: Vec<String> = cmd
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            &args[..4],
            ["-hide_banner", "-nostats", "-loglevel", "warning"]
        );
        assert_eq!(&args[4..], ["-i", "-"]);
    }

    // ---- comprobaciones previas

    #[test]
    fn preflight_passes_when_both_tools_succeed() {
        assert_eq!(
            preflight_with(sh("exit 0"), |_| sh("exit 0"), Duration::from_secs(120)),
            Ok(())
        );
    }

    #[test]
    fn preflight_names_a_missing_gst_launch_or_plugin() {
        let long = Duration::from_secs(120);
        let e = preflight_with(Command::new("/ceibo-no-such-gst"), |_| sh("exit 0"), long)
            .expect_err("debe fallar");
        assert!(e.to_string().contains("gst-launch-1.0"), "{e}");
        let e = preflight_with(sh("exit 0"), |_| sh("exit 1"), long).expect_err("debe fallar");
        assert!(e.to_string().contains("pipewiresrc"), "{e}");
        let e = preflight_with(
            sh("exit 0"),
            |_| Command::new("/ceibo-no-such-inspect"),
            long,
        )
        .expect_err("debe fallar");
        assert!(e.to_string().contains("pipewiresrc"), "{e}");
    }

    #[test]
    fn preflight_checks_every_element_the_pipeline_uses_and_names_the_missing_one() {
        let long = Duration::from_secs(120);
        for (element, package) in [
            ("videoconvert", "gst-plugins-base"),
            ("videorate", "gst-plugins-base"),
            ("compositor", "gst-plugins-base"),
        ] {
            let e = preflight_with(
                sh("exit 0"),
                |name| sh(if name == element { "exit 1" } else { "exit 0" }),
                long,
            )
            .expect_err("debe fallar");
            let text = e.to_string();
            assert!(text.contains(&format!("«{element}»")), "{text}");
            assert!(text.contains(package), "{text}");
            assert!(!text.contains("pipewiresrc"), "{text}");
        }
        // Cada elemento del pipeline está en la lista que se comprueba.
        let asked = std::cell::RefCell::new(Vec::new());
        preflight_with(
            sh("exit 0"),
            |name| {
                asked.borrow_mut().push(name.to_string());
                sh("exit 0")
            },
            long,
        )
        .expect("ok");
        assert_eq!(
            asked.into_inner(),
            ["pipewiresrc", "videoconvert", "videorate", "compositor"]
        );
        assert_eq!(
            REQUIRED_GST_ELEMENTS.map(|(n, _)| n),
            ["pipewiresrc", "videoconvert", "videorate", "compositor"]
        );
    }

    #[test]
    fn preflight_has_a_deadline() {
        // El tema de la prueba es el plazo: el proceso nunca termina solo.
        let short = Duration::from_millis(100);
        assert_eq!(
            preflight_with(sh("sleep 300"), |_| sh("exit 0"), short),
            Err(WaylandError::Timeout("gst-launch-1.0 --version"))
        );
        assert_eq!(
            preflight_with(sh("exit 0"), |_| sh("sleep 300"), short),
            Err(WaylandError::Timeout("gst-inspect-1.0 pipewiresrc"))
        );
        assert_eq!(
            preflight_with(
                sh("exit 0"),
                |name| sh(if name == "compositor" {
                    "sleep 300"
                } else {
                    "exit 0"
                }),
                short
            ),
            Err(WaylandError::Timeout("gst-inspect-1.0 compositor"))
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
        fn portal_owner(&self) -> &str {
            self.inner.portal_owner()
        }
        fn current_portal_owner(&mut self) -> Result<Option<String>, WaylandError> {
            self.inner.current_portal_owner()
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
    fn a_token_cancelled_before_the_first_wait_ends_as_cancelled() {
        let cancel = CancelToken::default();
        cancel.cancel();
        let mut m = happy();
        assert_eq!(
            err(open_capture_cancellable(&mut m, None, T, &cancel)),
            WaylandError::Cancelled
        );
        assert!(open_capture_cancellable(&mut happy(), None, T, &CancelToken::default()).is_ok());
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
