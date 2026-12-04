//! Grabación: arranca y detiene ffmpeg, cronómetro, avisos y cambio de menú.
//! Toca procesos y ventanas reales, por eso se verifica solo en máquinas reales.

use crate::format::format_size;
use crate::menu_model::tooltip;
use crate::monitor::AlertState;
use crate::{notify, tray, AppState};
use ceibo_core::loopback::{choose_audio_source, pid_for_target, AudioSource};
use ceibo_core::paths::{effective_save_dir, recording_file_name, Timestamp};
use ceibo_core::process;
use ceibo_core::record::{build_record_plan, RecordRequest, Target, TargetOs};
use ceibo_core::settings::Settings;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, TryLockError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const CHECK_EVERY: Duration = Duration::from_secs(30);

pub struct Active {
    child: Child,
    /// Captura del audio del sistema (Windows); se suelta al terminar la grabación.
    _loopback: Option<ceibo_core::loopback::Loopback>,
    /// Wayland (experimental): GStreamer y la sesión del portal, que se cierra al soltarlo.
    #[cfg(unix)]
    wayland: Option<crate::wayland::WaylandHold>,
    /// Wayland: lo que queda tras cerrar la sesión (motivo de GStreamer y registro) para avisar.
    #[cfg(unix)]
    wayland_note: Option<WaylandNote>,
    /// Captura de la ventana con Windows Graphics Capture (Windows, experimental); se suelta al
    /// terminar la grabación.
    _window_video: Option<ceibo_core::wgc_logic::WindowCapture>,
    /// Audio de una sola app (Linux X11, experimental); se suelta al terminar la grabación.
    _app_audio: Option<ceibo_core::app_audio::AppAudio>,
    output: PathBuf,
    started: Instant,
    alerts: AlertState,
    last_check: Instant,
}

/// Diagnóstico de una grabación de Wayland ya detenida.
#[cfg(unix)]
struct WaylandNote {
    gst_failure: Option<String>,
    log: std::sync::Arc<crate::wayland::PipeLog>,
}

/// Decisión pura de Wayland al arrancar: sin `experimental` se rechaza con el texto de siempre.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WaylandGate {
    /// Linux con X11, Windows: nada cambia.
    NotWayland,
    Refuse(&'static str),
    Portal,
}

#[cfg(unix)]
fn wayland_gate(os: TargetOs, refusal: Option<&'static str>, experimental: bool) -> WaylandGate {
    match (os, refusal) {
        (TargetOs::Linux, Some(_)) if experimental => WaylandGate::Portal,
        (TargetOs::Linux, Some(reason)) => WaylandGate::Refuse(reason),
        _ => WaylandGate::NotWayland,
    }
}

/// Qué hace el atajo (o el clic del ícono) según la fase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToggleAction {
    Stop,
    /// Segunda pulsación mientras se arranca: cancela el arranque (el selector de Wayland).
    CancelStart,
    Start,
    Ignore,
}

fn toggle_action(phase: Phase) -> ToggleAction {
    match phase {
        Phase::Recording => ToggleAction::Stop,
        Phase::Starting => ToggleAction::CancelStart,
        Phase::Idle => ToggleAction::Start,
        Phase::Stopping => ToggleAction::Ignore,
    }
}

/// Un paso del bucle de «Salir» según la fase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QuitStep {
    Exit,
    StopRecording,
    /// Cancelar el arranque (selector abierto) y esperar a que termine.
    CancelStartAndWait,
    Wait,
}

fn quit_step(phase: Phase) -> QuitStep {
    match phase {
        Phase::Idle => QuitStep::Exit,
        Phase::Recording => QuitStep::StopRecording,
        Phase::Starting => QuitStep::CancelStartAndWait,
        Phase::Stopping => QuitStep::Wait,
    }
}

/// Los pasos de detener una grabación, para fijar su ORDEN: GStreamer, ffmpeg, sesión del portal.
trait StopSteps {
    fn stop_gst(&mut self);
    fn stop_ffmpeg(&mut self) -> std::io::Result<bool>;
    fn close_session(&mut self);
}

fn stop_in_order(steps: &mut impl StopSteps) -> std::io::Result<bool> {
    steps.stop_gst();
    let result = steps.stop_ffmpeg();
    steps.close_session();
    result
}

/// El aviso de una grabación que no se guardó bien: en Wayland, el motivo de GStreamer si lo hubo
/// y dónde está el registro; en el resto, el texto tal cual.
#[cfg(unix)]
fn failure_text(base: &str, note: Option<&WaylandNote>) -> String {
    match note {
        Some(n) => n
            .log
            .short_message(n.gst_failure.as_deref().unwrap_or(base)),
        None => base.to_string(),
    }
}

/// Aviso de una grabación que no se guardó bien (en Windows no hay Wayland: el texto tal cual).
fn failure_notice(base: &str, active: &Active) -> String {
    #[cfg(unix)]
    return failure_text(base, active.wayland_note.as_ref());
    #[cfg(not(unix))]
    {
        let _ = active;
        base.to_string()
    }
}

/// ¿GStreamer murió con error? (Wayland; en Windows nunca hay GStreamer.)
fn gst_failed(active: &Active) -> bool {
    #[cfg(unix)]
    return active
        .wayland_note
        .as_ref()
        .is_some_and(|n| n.gst_failure.is_some());
    #[cfg(not(unix))]
    {
        let _ = active;
        false
    }
}

/// Época de cancelación de un arranque (Wayland); en Windows no hay nada que cancelar.
#[cfg(unix)]
type CancelArg = crate::wayland::CancelToken;
#[cfg(not(unix))]
#[derive(Clone, Default)]
struct CancelArg;

/// Abre la época del arranque que acaba de reservarse.
fn claim_epoch(app: &AppHandle) -> CancelArg {
    #[cfg(unix)]
    return app.state::<AppState>().wayland_cancel.claim();
    #[cfg(not(unix))]
    {
        let _ = app;
        CancelArg
    }
}

/// Cancela el arranque en curso (el selector de Wayland); en Windows no hace nada.
fn cancel_start(app: &AppHandle) {
    #[cfg(unix)]
    app.state::<AppState>().wayland_cancel.cancel();
    #[cfg(not(unix))]
    {
        let _ = app;
    }
}

/// Una grabación con GStreamer que murió con error no es una grabación guardada.
fn saved_ok(ffmpeg_ok: bool, gst_failed: bool) -> bool {
    ffmpeg_ok && !gst_failed
}

impl StopSteps for Active {
    fn stop_gst(&mut self) {
        #[cfg(unix)]
        if let Some(w) = self.wayland.as_mut() {
            w.gst.stop();
        }
    }

    fn stop_ffmpeg(&mut self) -> std::io::Result<bool> {
        process::stop_gracefully(&mut self.child)
    }

    fn close_session(&mut self) {
        #[cfg(unix)]
        if let Some(w) = self.wayland.take() {
            // Los lectores de stderr ya llegaron al final: la cola está completa.
            w.log.settle(Duration::from_secs(2));
            self.wayland_note = Some(WaylandNote {
                gst_failure: w.gst_failure(),
                log: w.log.clone(),
            });
            drop(w); // cierra la sesión del portal
        }
    }
}

/// Estado de la grabación. `Starting` dura mientras se prepara ffmpeg (sin el candado tomado);
/// `Stopping` dura hasta que ffmpeg termina de guardar.
#[derive(Debug)]
pub enum RecorderState<T> {
    Idle,
    Starting,
    Recording(T),
    Stopping,
}

impl<T> RecorderState<T> {
    pub fn is_idle(&self) -> bool {
        matches!(self, Self::Idle)
    }

    /// Solo se puede empezar desde reposo (no durante `Starting`, `Recording` ni `Stopping`).
    pub fn request_start(&self) -> bool {
        self.is_idle()
    }

    /// Reserva el inicio: de reposo pasa a `Starting`; en cualquier otro estado no hace nada.
    pub fn claim_start(&mut self) -> bool {
        let ok = self.request_start();
        if ok {
            *self = Self::Starting;
        }
        ok
    }

    /// Un arranque exitoso pasa a `Recording`.
    pub fn start_succeeded(&mut self, active: T) {
        *self = Self::Recording(active);
    }

    /// Un arranque fallido vuelve a reposo (solo desde `Starting`).
    pub fn start_failed(&mut self) {
        if matches!(self, Self::Starting) {
            *self = Self::Idle;
        }
    }

    /// Pasa a `Stopping` y entrega la grabación; en cualquier otro estado no hace nada.
    pub fn request_stop(&mut self) -> Option<T> {
        match std::mem::replace(self, Self::Stopping) {
            Self::Recording(a) => Some(a),
            other => {
                *self = other;
                None
            }
        }
    }

    pub fn stop_finished(&mut self) {
        *self = Self::Idle;
    }

    pub fn phase(&self) -> Phase {
        match self {
            Self::Idle => Phase::Idle,
            Self::Starting => Phase::Starting,
            Self::Recording(_) => Phase::Recording,
            Self::Stopping => Phase::Stopping,
        }
    }
}

/// Copia sin datos del estado, legible sin candado (`Recorder::phase`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle = 0,
    Starting = 1,
    Recording = 2,
    Stopping = 3,
}

impl Phase {
    fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Idle,
            1 => Self::Starting,
            2 => Self::Recording,
            _ => Self::Stopping,
        }
    }
}

/// El grabador y el protocolo de candados que evita el bloqueo mutuo con el hilo principal.
///
/// Los cambios de la bandeja de tauri (`set_menu`, `set_icon`, `set_tooltip`, `set_text`), fuera
/// del hilo principal, se encargan a ese hilo y se ESPERA la respuesta (`run_item_main_thread!` en
/// tauri 2). Por eso ningún candado que el hilo principal pueda esperar se mantiene durante esos
/// cambios:
/// - `state` (el estado y la grabación) se toma solo para leer o cambiar de estado, nunca durante
///   la bandeja, los avisos, ffmpeg, dshow ni el loopback. Tras cada cambio se copia a `phase`.
/// - `phase` (atómico) es lo que miran los hilos de eventos (`is_idle`, `toggle`, `start`): nunca
///   esperan.
/// - `ui` ordena los cambios de la bandeja hechos desde hilos de trabajo (`render`): se mantiene
///   durante la bandeja, por eso el hilo de eventos solo lo intenta (`try_render`) y nunca lo espera.
///
/// Orden de candados: `state` nunca se toma junto con otro. `ui` -> `windows` / `recording_menu`
/// (estos dos se toman un instante, solo para copiar, y nunca durante la bandeja ni al revés).
pub struct Recorder<T> {
    state: Mutex<RecorderState<T>>,
    phase: AtomicU8,
    ui: Mutex<()>,
}

impl<T> Default for Recorder<T> {
    fn default() -> Self {
        Self {
            state: Mutex::new(RecorderState::Idle),
            phase: AtomicU8::new(Phase::Idle as u8),
            ui: Mutex::new(()),
        }
    }
}

impl<T> Recorder<T> {
    /// Nunca bloquea: sirve en el hilo de eventos.
    pub fn phase(&self) -> Phase {
        Phase::from_u8(self.phase.load(Ordering::SeqCst))
    }

    pub fn is_idle(&self) -> bool {
        self.phase() == Phase::Idle
    }

    /// Toma `state` un instante, aplica `f` y actualiza `phase`. No llamar a la bandeja dentro de `f`.
    pub fn transition<R>(&self, f: impl FnOnce(&mut RecorderState<T>) -> R) -> Option<R> {
        let mut guard = self.state.lock().ok()?;
        let r = f(&mut guard);
        self.phase.store(guard.phase() as u8, Ordering::SeqCst);
        Some(r)
    }

    /// Cambia la bandeja desde un hilo de trabajo según la fase que haya AL hacerlo (los cambios
    /// quedan en orden y el último refleja el último estado). Puede esperar: nunca en el hilo de eventos.
    pub fn render(&self, f: impl FnOnce(Phase)) {
        let _ui = self.ui.lock().unwrap_or_else(|e| e.into_inner());
        f(self.phase());
    }

    /// Como `render` pero sin esperar (hilo de eventos): `false` si otro hilo está cambiando la
    /// bandeja en ese momento y no se hizo nada.
    pub fn try_render(&self, f: impl FnOnce(Phase)) -> bool {
        let _ui = match self.ui.try_lock() {
            Ok(g) => g,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => return false,
        };
        f(self.phase());
        true
    }
}

/// Protocolo de inicio (genérico para probarlo): reserva `Starting`, prepara SIN candado y pasa a
/// `Recording` (o vuelve a reposo si `prepare` falla); la bandeja va después, fuera de `state`.
/// `false` si otro inicio ganó la reserva o `prepare` falló.
fn start_with<T>(
    rec: &Recorder<T>,
    on_claim: impl FnOnce(),
    prepare: impl FnOnce() -> Option<T>,
    show_recording: impl FnOnce(),
) -> bool {
    // `on_claim` corre con el candado del estado, ANTES de que `Starting` sea visible (la fase
    // se copia al salir de `transition`): quien mire `Starting` ya encuentra la época abierta.
    let claimed = rec.transition(|s| {
        let ok = s.claim_start();
        if ok {
            on_claim();
        }
        ok
    });
    if claimed != Some(true) {
        return false;
    }
    let Some(active) = prepare() else {
        rec.transition(|s| s.start_failed());
        return false;
    };
    rec.transition(|s| s.start_succeeded(active));
    rec.render(|phase| {
        // Si ya se pidió detener, el menú de «guardando» manda.
        if phase == Phase::Recording {
            show_recording();
        }
    });
    true
}

/// Protocolo de detener (genérico para probarlo): toma la grabación, muestra «guardando», espera a
/// `finish` y vuelve a reposo; ningún paso de la bandeja ni la espera tienen `state` tomado.
fn stop_with<T, R>(
    rec: &Recorder<T>,
    show_stopping: impl FnOnce(),
    finish: impl FnOnce(&mut T) -> R,
    show_idle: impl FnOnce(),
) -> Option<(T, R)> {
    let mut active = rec.transition(|s| s.request_stop()).flatten()?;
    rec.render(|phase| {
        if phase == Phase::Stopping {
            show_stopping();
        }
    });
    let result = finish(&mut active);
    rec.transition(|s| s.stop_finished());
    rec.render(|phase| {
        if phase == Phase::Idle {
            show_idle();
        }
    });
    Some((active, result))
}

/// Protocolo del cronómetro: `poll` corre con `state` tomado (rápido, sin bandeja) y `show` después.
fn tick_with<T, P>(
    rec: &Recorder<T>,
    poll: impl FnOnce(&mut T) -> P,
    show: impl FnOnce(&P),
) -> Option<P> {
    let polled = rec
        .transition(|s| match s {
            RecorderState::Recording(a) => Some(poll(a)),
            _ => None,
        })
        .flatten()?;
    rec.render(|phase| {
        if phase == Phase::Recording {
            show(&polled);
        }
    });
    Some(polled)
}

/// Menú de reposo desde el hilo de eventos: nunca espera. `Some(true)` si se rehízo, `Some(false)`
/// si no está en reposo (nada que hacer), `None` si otro hilo cambiaba la bandeja: quien llama lo
/// repite en un hilo de trabajo con `render`.
pub fn refresh_idle_with<T>(rec: &Recorder<T>, rebuild: impl FnOnce()) -> Option<bool> {
    if !rec.is_idle() {
        return Some(false);
    }
    let mut done = false;
    let rendered = rec.try_render(|phase| {
        if phase == Phase::Idle {
            rebuild();
            done = true;
        }
    });
    rendered.then_some(done)
}

/// Nuevo `last_target` a persistir tras un arranque exitoso (`None` si no cambia).
/// `app` es el nombre de la app cuando el destino es «Todas las ventanas» (se guarda `app:<app>`);
/// sin nombre un área no cambia el último destino.
fn last_target_to_persist(current: &str, target: &Target, app: Option<&str>) -> Option<String> {
    let new = match (target, app) {
        (Target::Screen, _) => "screen".to_string(),
        (Target::Window(id), _) => id.clone(),
        (Target::AppArea(_), Some(name)) => format!("{}{name}", crate::menu_model::LAST_APP_PREFIX),
        (Target::AppArea(_), None) => return None,
    };
    (new != current).then_some(new)
}

/// Carga, cambia solo `last_target` y guarda.
fn persist_last_target(path: &Path, last: String) {
    let mut s = Settings::load(path);
    s.last_target = last;
    if let Err(e) = s.save(path) {
        eprintln!("ceibo: no se pudo guardar el último destino: {e}");
    }
}

fn host_os() -> Option<TargetOs> {
    if cfg!(target_os = "linux") {
        Some(TargetOs::Linux)
    } else if cfg!(target_os = "windows") {
        Some(TargetOs::Windows)
    } else {
        None
    }
}

/// `true` solo en reposo (ni grabando ni guardando).
/// Nunca espera un candado (lee la copia atómica): se puede llamar desde el hilo de eventos.
pub fn is_idle(app: &AppHandle) -> bool {
    app.state::<AppState>().recorder.is_idle()
}

/// Alterna: detiene si graba; si guarda no hace nada; en reposo graba lo último elegido.
pub fn toggle(app: &AppHandle) {
    // Copia atómica: el hilo de eventos nunca espera al grabador (ver `Recorder`).
    let phase = app.state::<AppState>().recorder.phase();
    let action = toggle_action(phase);
    if action == ToggleAction::Stop {
        stop_async(app);
    } else if action == ToggleAction::CancelStart {
        // Una segunda pulsación mientras el selector de Wayland está abierto cancela ESE arranque
        // (la época vigente); en X11 no hay nada que cancelar y la cancelación no deja rastro.
        cancel_start(app);
    } else if action == ToggleAction::Start {
        let last = Settings::load(&app.state::<AppState>().settings_path).last_target;
        let is_app = last.starts_with(crate::menu_model::LAST_APP_PREFIX);
        let (mut groups, mut listed) = {
            let state = app.state::<AppState>();
            let cache = state.windows.lock().ok();
            (
                cache.as_ref().map(|c| c.groups.clone()).unwrap_or_default(),
                cache.as_ref().is_some_and(|c| c.last_listed.is_some()),
            )
        };
        if is_app && !listed {
            // Un área necesita la geometría de ahora: sin lista todavía se lista aquí mismo.
            groups =
                std::panic::catch_unwind(ceibo_core::windows::list_grouped).unwrap_or_default();
            listed = true;
        }
        let screen = if is_app {
            ceibo_core::windows::screen_area()
        } else {
            None
        };
        let resolved = crate::window_list::resolve_target(&last, &groups, listed, screen);
        if resolved.fell_back {
            notify::info(
                app,
                "Ceibo Cap",
                "La ventana o app que habías elegido ya no está: se graba la pantalla completa.",
            );
        }
        start(app, resolved.target);
    }
}

/// ¿Seguir con un inicio? Solo en reposo; grabando o guardando se ignora sin tocar nada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartDecision {
    Proceed,
    Ignore,
}

/// La decisión pura a partir de la fase del grabador.
fn start_decision(phase: Phase) -> StartDecision {
    if phase == Phase::Idle {
        StartDecision::Proceed
    } else {
        StartDecision::Ignore
    }
}

/// Inicio desde el menú, el ícono o el atajo: nunca espera en el hilo de eventos. Si ya se graba
/// o se guarda, se ignora enseguida; si no, la carpeta de «Guardar en» (que puede tardar hasta
/// `SAVE_DIR_PROBE_TIMEOUT` en un montaje colgado) se resuelve y la grabación arranca en otro hilo.
/// Aquí solo se lee la copia atómica: el hilo de eventos no debe esperar a un hilo que cambia el
/// menú (eso también pasa por el hilo de eventos).
pub fn start(app: &AppHandle, target: Target) {
    let decision = start_decision(app.state::<AppState>().recorder.phase());
    if decision == StartDecision::Ignore {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || start_named(&app, target, None));
}

/// «Todas las ventanas» de la app `name`: el área se calcula al hacer clic con las ventanas de la
/// caché; si la app ya no tiene ventanas visibles se avisa y no se graba. Corre en otro hilo
/// porque leer el tamaño de la pantalla lanza `xwininfo`.
pub fn start_app_area(app: &AppHandle, name: String) {
    let app = app.clone();
    std::thread::spawn(move || {
        let area = {
            let state = app.state::<AppState>();
            let groups = state
                .windows
                .lock()
                .map(|c| c.groups.clone())
                .unwrap_or_default();
            ceibo_core::windows::screen_area()
                .and_then(|screen| ceibo_core::windows::app_area(&groups, &name, screen))
        };
        match area {
            Some(area) => start_named(&app, Target::AppArea(area), Some(&name)),
            None => notify::info(
                &app,
                "Ceibo Cap",
                &format!("«{name}» ya no tiene ventanas visibles: no se graba nada."),
            ),
        }
    });
}

/// Arranca la grabación; bloquea (llamarla fuera del hilo de eventos). Primero mira el estado
/// sin probar la carpeta: un inicio que se va a rechazar no paga la prueba. Después resuelve
/// «Guardar en», reserva el inicio (`Starting`, otro inicio que ganó mientras tanto lo descarta)
/// y prepara ffmpeg SIN el candado: avisos, dshow, loopback y la bandeja van fuera de él.
fn start_named(app: &AppHandle, target: Target, app_name: Option<&str>) {
    let state = app.state::<AppState>();
    if start_decision(state.recorder.phase()) == StartDecision::Ignore {
        return;
    }
    let settings = Settings::load(&state.settings_path);
    let save = effective_save_dir(&settings.save_dir);
    // Otro inicio pudo arrancar mientras se probaba la carpeta: este se descarta sin avisar.
    let epoch: std::cell::RefCell<Option<CancelArg>> = std::cell::RefCell::new(None);
    let started = start_with(
        &state.recorder,
        || *epoch.borrow_mut() = Some(claim_epoch(app)),
        || {
            let cancel = epoch.borrow().clone().unwrap_or_default();
            prepare_and_spawn(app, &target, app_name, &settings, &save, &cancel)
        },
        || tray::show_recording(app, 0),
    );
    if started {
        if let Some(last) = last_target_to_persist(&settings.last_target, &target, app_name) {
            persist_last_target(&state.settings_path, last);
        }
        if settings.notify_start {
            notify::info(app, "Grabando", "Grabación iniciada.");
        }
    }
}

/// La parte lenta del inicio, sin ningún candado: avisa y devuelve `None` si no se pudo arrancar.
fn prepare_and_spawn(
    app: &AppHandle,
    target: &Target,
    app_name: Option<&str>,
    settings: &Settings,
    save: &ceibo_core::paths::SaveDir,
    cancel: &CancelArg,
) -> Option<Active> {
    let Some(os) = host_os() else {
        notify::error(
            app,
            "Este sistema no está soportado: usa la app de barra de menú de macOS.",
        );
        return None;
    };
    // Wayland: sin `experimental` se rechaza igual que siempre; con él se graba por el portal.
    // Sin Unix (Windows) no existe el portal: solo queda el rechazo de siempre.
    #[cfg(unix)]
    let wayland = {
        let refusal = if os == TargetOs::Linux {
            ceibo_core::windows::wayland_refusal_from_env()
        } else {
            None
        };
        match wayland_gate(os, refusal, settings.experimental) {
            WaylandGate::Refuse(reason) => {
                notify::error(app, reason);
                return None;
            }
            WaylandGate::Portal => true,
            WaylandGate::NotWayland => false,
        }
    };
    #[cfg(not(unix))]
    let wayland = {
        let _ = cancel;
        if os == TargetOs::Linux {
            if let Some(reason) = ceibo_core::windows::wayland_refusal_from_env() {
                notify::error(app, reason);
                return None;
            }
        }
        false
    };
    // «Guardar en»: una carpeta no disponible cae a la por defecto con un aviso, después de
    // aceptar el inicio (una vez por apertura de la app, ver `notify::save_dir_unavailable`).
    if let Some(notice) = &save.notice {
        notify::save_dir_unavailable(app, notice);
    }
    let output = save.dir.join(recording_file_name(Timestamp::now_local()));
    // En Wayland no hay ventanas que enumerar: siempre la pantalla o ventana que elija el selector.
    let target = if wayland { &Target::Screen } else { target };
    let mut req = RecordRequest::new(target.clone(), settings.clone(), output.clone());
    if let Ok(d) = std::env::var("DISPLAY") {
        req.display = d;
    }
    if os == TargetOs::Windows && settings.mic {
        // `CEIBO_MIC_DEVICE` manda; sin ella se toma el primer micrófono dshow que liste ffmpeg.
        let env = std::env::var("CEIBO_MIC_DEVICE").ok();
        let choice = ceibo_core::dshow::choose_mic(env.as_deref(), ceibo_core::dshow::list_output);
        req.mic_device = choice.device;
        if let Some(warning) = choice.warning {
            // Como en macOS con el micrófono no disponible: se graba sin él y se avisa.
            req.settings.mic = false;
            notify::info(app, "Ceibo Cap", warning);
        }
    }
    let mut loopback = None;
    if os == TargetOs::Windows && settings.system_audio {
        // Sin el ajuste experimental: `AudioSource::System`, el `Loopback::start()` de siempre.
        let (source, note) = system_audio_source(
            settings.experimental,
            target,
            app_name,
            ceibo_core::windows::list_windows,
        );
        if let Some(note) = note {
            eprintln!("ceibo: {note}");
        }
        let (started, note) = ceibo_core::loopback::Loopback::start_source(source);
        if let Some(note) = note {
            eprintln!("ceibo: {note}");
        }
        match started {
            Ok(l) => {
                req.system_audio_input = Some(l.input());
                loopback = Some(l);
            }
            Err(e) => notify::info(
                app,
                "Ceibo Cap",
                &format!("No se pudo capturar el audio del sistema ({e}); se graba sin él."),
            ),
        }
    }
    #[cfg(unix)]
    let mut portal_capture = None;
    #[cfg(unix)]
    let mut wayland_log = None;
    #[cfg(unix)]
    if wayland {
        let state = app.state::<AppState>();
        let log = crate::wayland::PipeLog::open(&crate::wayland::log_path(&state.settings_path));
        let begun = crate::wayland::preflight()
            .and_then(|()| crate::wayland::connect())
            .and_then(|bus| {
                crate::wayland::begin_cancellable(
                    bus,
                    &state.settings_path,
                    crate::wayland::Timeouts::default(),
                    cancel,
                )
            })
            .and_then(|(capture, held)| {
                crate::wayland::apply_capture(&mut req, &capture).map(|()| (capture, held))
            });
        match begun {
            Ok(c) => portal_capture = Some(c),
            // Cancelar el selector no es un error: no se graba ni se avisa.
            Err(crate::wayland::WaylandError::Cancelled) => return None,
            Err(e) => {
                log.note(&format!("error: {e}"));
                notify::error(app, &log.short_message(&e.to_string()));
                return None;
            }
        }
        wayland_log = Some(log);
    }
    // Windows Graphics Capture. Sin el ajuste experimental no hace nada: gdigrab, sin ninguna línea.
    let mut window_video = None;
    if os == TargetOs::Windows {
        let (capture, note) = ceibo_core::wgc_logic::start_window_video(
            settings.experimental,
            target,
            req.settings.fps,
        );
        if let Some(note) = note {
            eprintln!("ceibo: {note}");
        }
        if let Some(c) = capture {
            c.apply(&mut req);
            window_video = Some(c);
        }
    }
    // Audio por app (experimental, Linux X11, `ceibo_core::app_audio`): con el flag apagado no
    // hace nada; sin pid, flujo o pactl/parec se graba el monitor de siempre con una línea de
    // registro. Nunca impide grabar.
    let mut app_audio = None;
    if os == TargetOs::Linux && !wayland {
        let (audio, line) = ceibo_core::app_audio::setup(
            settings.experimental,
            settings.system_audio,
            target,
            app_name,
            &ceibo_core::app_audio::Tools::system(),
            ceibo_core::requirements::is_installed,
            ceibo_core::windows::list_windows,
        );
        if let Some(line) = line {
            eprintln!("{line}");
        }
        if let Some(a) = &audio {
            req.system_audio_input = Some(a.input());
        }
        app_audio = audio;
    }
    let plan = match build_record_plan(&req, os) {
        Ok(p) => p,
        Err(e) => {
            notify::error(
                app,
                &format!(
                    "{e} Define la variable CEIBO_MIC_DEVICE o desactiva el micrófono en Ajustes."
                ),
            );
            return None;
        }
    };
    for w in &plan.warnings {
        notify::info(app, "Ceibo Cap", &w.to_string());
    }
    if let Some(dir) = output.parent() {
        if let Err(e) = std::fs::create_dir_all(dir) {
            notify::error(
                app,
                &format!("No se pudo crear la carpeta de grabaciones: {e}"),
            );
            return None;
        }
    }
    #[cfg(unix)]
    if let (Some((capture, held)), Some(log)) = (portal_capture, wayland_log) {
        let fps = req.settings.fps;
        return match crate::wayland::launch(capture, held, fps, &plan.args, false, &log) {
            Ok((child, hold)) => Some(Active {
                child,
                _loopback: loopback,
                #[cfg(unix)]
                wayland: Some(hold),
                #[cfg(unix)]
                wayland_note: None,
                _window_video: None,
                _app_audio: None,
                output,
                started: Instant::now(),
                alerts: AlertState::default(),
                last_check: Instant::now(),
            }),
            Err(e) => {
                notify::error(app, &log.short_message(&e.to_string()));
                None
            }
        };
    }
    match process::spawn_ffmpeg(&plan.args, false) {
        Ok(child) => Some(Active {
            child,
            _loopback: loopback,
            #[cfg(unix)]
            wayland: None,
            #[cfg(unix)]
            wayland_note: None,
            _window_video: window_video,
            _app_audio: app_audio,
            output,
            started: Instant::now(),
            alerts: AlertState::default(),
            last_check: Instant::now(),
        }),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            notify::error(
                app,
                "No se encontró ffmpeg. Instálalo (Linux: sudo apt install ffmpeg; Windows: winget install ffmpeg) y vuelve a intentar.",
            );
            None
        }
        Err(e) => {
            notify::error(app, &format!("No se pudo iniciar ffmpeg: {e}"));
            None
        }
    }
}

/// Fuente del «Audio del sistema» en Windows: audio por app (experimental) solo con el ajuste
/// activo y el proceso de la ventana o app conocido. Sin el ajuste no lista ventanas. El segundo
/// valor es la línea para el registro cuando el ajuste está activo pero no hay proceso.
fn system_audio_source(
    experimental: bool,
    target: &Target,
    app_name: Option<&str>,
    list: impl FnOnce() -> Vec<ceibo_core::windows::WindowInfo>,
) -> (AudioSource, Option<&'static str>) {
    if !experimental || *target == Target::Screen {
        return (AudioSource::System, None);
    }
    let pid = pid_for_target(target, app_name, &list());
    match choose_audio_source(true, pid) {
        AudioSource::System => (
            AudioSource::System,
            Some("audio por app (experimental): no se conoce el proceso de lo que se graba; se usa el audio de todo el sistema"),
        ),
        source => (source, None),
    }
}

/// Detiene en otro hilo (esperar a ffmpeg puede tardar hasta 10 s).
pub fn stop_async(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || stop_blocking(&app));
}

/// Detiene ffmpeg con gracia y avisa «guardada». Queda en `Stopping` hasta que
/// ffmpeg termina; solo entonces vuelve a reposo.
pub fn stop_blocking(app: &AppHandle) {
    let state = app.state::<AppState>();
    // La bandeja va fuera del candado del estado; `render` mira la fase al cambiarla, así que un
    // `tick` o un inicio que se cuele entre medias no deja un menú viejo.
    let Some((active, result)) = stop_with(
        &state.recorder,
        || tray::show_stopping(app),
        |a: &mut Active| {
            // Wayland: GStreamer, luego ffmpeg y al final la sesión (ver `StopSteps`).
            let result = stop_in_order(a);
            let died = gst_failed(a);
            result.map(|ok| saved_ok(ok, died))
        },
        || tray::show_idle(app),
    ) else {
        return;
    };
    let size = std::fs::metadata(&active.output)
        .map(|m| m.len())
        .unwrap_or(0);
    let settings = Settings::load(&state.settings_path);
    match result {
        Ok(true) => {
            if should_reveal(settings.reveal_on_stop, true, active.output.exists()) {
                reveal_recording(&active.output);
            }
            if settings.notify_saved {
                let name = file_name(&active.output);
                notify::info(
                    app,
                    "Grabación guardada",
                    &format!("{name} · {}", format_size(size)),
                );
            }
        }
        Ok(false) => {
            eprintln!("ceibo: ffmpeg terminó con error");
            let base = "ffmpeg no terminó bien; el archivo puede estar incompleto.";
            notify::error(app, &failure_notice(base, &active));
        }
        Err(e) => {
            eprintln!("ceibo: no se pudo detener ffmpeg: {e}");
            let base =
                format!("No se pudo detener ffmpeg ({e}); el archivo puede estar incompleto.");
            notify::error(app, &failure_notice(&base, &active));
        }
    }
}

/// ¿Abrir la carpeta? Solo con la grabación guardada bien, el ajuste activo y el archivo presente.
fn should_reveal(reveal_on_stop: bool, saved_ok: bool, file_exists: bool) -> bool {
    reveal_on_stop && saved_ok && file_exists
}

/// Programa y argumentos para mostrar la grabación: Explorer selecciona el archivo (Windows);
/// en Linux se abre la carpeta que lo contiene con `xdg-open`. `None` si no aplica.
fn reveal_command(os: Option<TargetOs>, file: &Path) -> Option<(String, Vec<String>)> {
    match os? {
        TargetOs::Windows => Some((
            "explorer.exe".into(),
            // Explorer parsea su línea de comandos a mano: la ruta va entre comillas dentro del mismo argumento
            // (`/select,"C:\a b\c.mp4"`), y se pasa sin que Rust vuelva a entrecomillar (`raw_arg`).
            vec![format!("/select,\"{}\"", file.display())],
        )),
        TargetOs::Linux => {
            let dir = file.parent().filter(|d| !d.as_os_str().is_empty())?;
            Some(("xdg-open".into(), vec![dir.display().to_string()]))
        }
    }
}

/// Mejor esfuerzo: nunca falla la grabación; los errores van a stderr.
fn reveal_recording(file: &Path) {
    let Some((program, args)) = reveal_command(host_os(), file) else {
        return;
    };
    let mut command = std::process::Command::new(&program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        for arg in &args {
            command.raw_arg(arg);
        }
    }
    #[cfg(not(windows))]
    command.args(&args);
    // Explorer devuelve código 1 aunque abra bien: se ignora el estado de salida. Un hilo corto espera al
    // proceso para que no quede zombi hasta que se cierre la app.
    match command.spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => eprintln!("ceibo: no se pudo abrir la carpeta con {program}: {e}"),
    }
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Una vez por segundo: cronómetro, y cada 30 s los avisos de disco y tamaño.
pub fn tick(app: &AppHandle) {
    let state = app.state::<AppState>();
    let polled = tick_with(
        &state.recorder,
        |a: &mut Active| {
            let ended = matches!(a.child.try_wait(), Ok(Some(_)));
            let secs = a.started.elapsed().as_secs();
            let mut alerts = Vec::new();
            if a.last_check.elapsed() >= CHECK_EVERY {
                a.last_check = Instant::now();
                let settings = Settings::load(&state.settings_path);
                let free = a.output.parent().and_then(|d| fs4::available_space(d).ok());
                let size = std::fs::metadata(&a.output).map(|m| m.len()).unwrap_or(0);
                alerts = a.alerts.check(&settings, free, size);
            }
            (ended, secs, alerts)
        },
        // Fuera del candado del estado; no se muestra si ya se pidió detener.
        |(_, secs, _)| tray::update_timer(app, *secs, &tooltip(Some(*secs))),
    );
    let Some((ended, _, alerts)) = polled else {
        return;
    };
    for alert in alerts {
        let (t, b) = alert.title_and_body();
        notify::info(app, &t, &b);
    }
    if ended {
        stop_async(app);
    }
}

/// Salir: si graba, detiene y guarda primero (también si un inicio en curso termina grabando).
pub fn quit(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        // Si ya se estaba guardando o arrancando, espera a que termine antes de salir.
        for _ in 0..300 {
            match quit_step(app.state::<AppState>().recorder.phase()) {
                QuitStep::Exit => break,
                QuitStep::StopRecording => stop_blocking(&app),
                QuitStep::CancelStartAndWait => {
                    // Un selector de Wayland abierto no debe impedir salir: se cancela.
                    cancel_start(&app);
                    std::thread::sleep(Duration::from_millis(100));
                }
                QuitStep::Wait => std::thread::sleep(Duration::from_millis(100)),
            }
        }
        app.exit(0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceibo_core::loopback::AudioSource;
    use ceibo_core::windows::WindowInfo;

    fn listed(pid: Option<u32>) -> Vec<WindowInfo> {
        vec![WindowInfo {
            id: "0x000A0B2C".into(),
            app: "Firefox".into(),
            title: "Docs".into(),
            geometry: None,
            pid,
        }]
    }

    #[test]
    fn system_audio_without_the_flag_is_todays_loopback_and_lists_nothing() {
        let w = Target::Window("0x000A0B2C".into());
        let r = system_audio_source(false, &w, None, || panic!("no lista ventanas"));
        assert_eq!(r, (AudioSource::System, None));
    }

    #[test]
    fn system_audio_for_the_screen_is_the_whole_system() {
        let r = system_audio_source(true, &Target::Screen, None, || panic!("no lista"));
        assert_eq!(r, (AudioSource::System, None));
    }

    #[test]
    fn system_audio_with_the_flag_follows_the_window_process() {
        let w = Target::Window("0x000A0B2C".into());
        let r = system_audio_source(true, &w, None, || listed(Some(77)));
        assert_eq!(r, (AudioSource::Process(77), None));
        let area = Target::AppArea(ceibo_core::windows::Rect {
            x: 0,
            y: 0,
            width: 2,
            height: 2,
        });
        let r = system_audio_source(true, &area, Some("Firefox"), || listed(Some(77)));
        assert_eq!(r, (AudioSource::Process(77), None));
    }

    #[test]
    fn system_audio_with_the_flag_and_unknown_pid_falls_back_with_a_note() {
        let w = Target::Window("0x000A0B2C".into());
        let r = system_audio_source(true, &w, None, || listed(None));
        assert_eq!(
            r,
            (
                AudioSource::System,
                Some("audio por app (experimental): no se conoce el proceso de lo que se graba; se usa el audio de todo el sistema")
            )
        );
    }

    #[test]
    fn reveal_decision_needs_setting_success_and_file() {
        assert!(should_reveal(true, true, true));
        assert!(!should_reveal(false, true, true));
        assert!(!should_reveal(true, false, true));
        assert!(!should_reveal(true, true, false));
    }

    #[test]
    fn reveal_command_windows_selects_the_file() {
        let f = Path::new(r"C:\Users\a b\Videos\Ceibo\r.mp4");
        assert_eq!(
            reveal_command(Some(TargetOs::Windows), f),
            Some((
                "explorer.exe".to_string(),
                vec![r#"/select,"C:\Users\a b\Videos\Ceibo\r.mp4""#.to_string()]
            ))
        );
    }

    #[test]
    fn reveal_command_linux_opens_the_containing_folder() {
        let f = Path::new("/home/a/Videos/Ceibo/r.mp4");
        assert_eq!(
            reveal_command(Some(TargetOs::Linux), f),
            Some((
                "xdg-open".to_string(),
                vec!["/home/a/Videos/Ceibo".to_string()]
            ))
        );
        assert_eq!(
            reveal_command(Some(TargetOs::Linux), Path::new("r.mp4")),
            None
        );
    }

    #[test]
    fn reveal_command_is_none_where_not_applicable() {
        assert_eq!(reveal_command(None, Path::new("/x/r.mp4")), None);
    }

    #[test]
    fn start_is_rejected_unless_idle() {
        let mut s = RecorderState::Idle;
        assert!(s.request_start());
        s.start_succeeded(1);
        assert!(!s.request_start());
        assert_eq!(s.request_stop(), Some(1));
        assert!(!s.request_start(), "rechazado durante Stopping");
        s.stop_finished();
        assert!(s.request_start());
    }

    // ---- decisiones puras del arranque de Wayland

    #[cfg(unix)]
    #[test]
    fn wayland_gate_refuses_exactly_like_before_unless_experimental() {
        let msg = Some(ceibo_core::windows::WAYLAND_RECORDING_REFUSAL);
        assert_eq!(
            wayland_gate(TargetOs::Linux, msg, false),
            WaylandGate::Refuse(ceibo_core::windows::WAYLAND_RECORDING_REFUSAL)
        );
        assert_eq!(
            wayland_gate(TargetOs::Linux, msg, true),
            WaylandGate::Portal
        );
        for experimental in [false, true] {
            // X11 (sin rechazo) y Windows no cambian con el ajuste.
            assert_eq!(
                wayland_gate(TargetOs::Linux, None, experimental),
                WaylandGate::NotWayland
            );
            assert_eq!(
                wayland_gate(TargetOs::Windows, None, experimental),
                WaylandGate::NotWayland
            );
        }
    }

    #[test]
    fn a_second_press_while_starting_cancels_and_never_starts_again() {
        assert_eq!(toggle_action(Phase::Idle), ToggleAction::Start);
        assert_eq!(toggle_action(Phase::Starting), ToggleAction::CancelStart);
        assert_eq!(toggle_action(Phase::Recording), ToggleAction::Stop);
        assert_eq!(toggle_action(Phase::Stopping), ToggleAction::Ignore);
    }

    #[test]
    fn quit_cancels_a_starting_picker_instead_of_just_waiting() {
        assert_eq!(quit_step(Phase::Idle), QuitStep::Exit);
        assert_eq!(quit_step(Phase::Recording), QuitStep::StopRecording);
        assert_eq!(quit_step(Phase::Starting), QuitStep::CancelStartAndWait);
        assert_eq!(quit_step(Phase::Stopping), QuitStep::Wait);
    }

    struct Steps {
        log: Vec<&'static str>,
        ffmpeg: std::io::Result<bool>,
    }

    impl StopSteps for Steps {
        fn stop_gst(&mut self) {
            self.log.push("gst");
        }
        fn stop_ffmpeg(&mut self) -> std::io::Result<bool> {
            self.log.push("ffmpeg");
            std::mem::replace(&mut self.ffmpeg, Ok(false))
        }
        fn close_session(&mut self) {
            self.log.push("sesión");
        }
    }

    #[test]
    fn stopping_goes_gst_then_ffmpeg_then_session_and_always_closes_the_session() {
        let mut ok = Steps {
            log: vec![],
            ffmpeg: Ok(true),
        };
        assert!(stop_in_order(&mut ok).expect("stop"));
        assert_eq!(ok.log, ["gst", "ffmpeg", "sesión"]);
        let mut bad = Steps {
            log: vec![],
            ffmpeg: Err(std::io::Error::other("x")),
        };
        assert!(stop_in_order(&mut bad).is_err());
        assert_eq!(
            bad.log,
            ["gst", "ffmpeg", "sesión"],
            "la sesión se cierra también si ffmpeg falla"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_dead_gst_means_not_saved_and_the_notice_points_at_the_log() {
        assert!(saved_ok(true, false));
        assert!(!saved_ok(true, true));
        assert!(!saved_ok(false, false));
        assert_eq!(failure_text("base", None), "base");
        let dir = tempfile::tempdir().expect("tmp");
        let log = crate::wayland::PipeLog::open(&dir.path().join("wayland-last.log"));
        let note = WaylandNote {
            gst_failure: Some("GStreamer murió.".into()),
            log: log.clone(),
        };
        let text = failure_text("base", Some(&note));
        assert!(text.starts_with("GStreamer murió. Detalles en "), "{text}");
        assert!(text.contains("wayland-last.log"));
        let only_ffmpeg = WaylandNote {
            gst_failure: None,
            log,
        };
        assert!(failure_text("base", Some(&only_ffmpeg)).starts_with("base Detalles en "));
    }

    #[cfg(unix)]
    #[test]
    fn the_epoch_is_opened_before_starting_is_visible_and_only_by_the_winner() {
        use crate::wayland::CancelHub;
        let rec: Recorder<u8> = Recorder::default();
        let hub = CancelHub::default();
        let seen = std::cell::RefCell::new(None);
        let token = std::cell::RefCell::new(None);
        let ok = start_with(
            &rec,
            || {
                // Dentro de la reserva: la fase todavía no es `Starting` para nadie.
                *seen.borrow_mut() = Some(rec_phase_hint(&rec));
                *token.borrow_mut() = Some(hub.claim());
            },
            || {
                // Una pulsación que llega ya con `Starting` visible y antes de que el flujo
                // empiece cancela esta época.
                assert_eq!(rec.phase(), Phase::Starting);
                hub.cancel();
                let cancelled = token.borrow().as_ref().is_some_and(|t| t.is_cancelled());
                assert!(cancelled);
                None
            },
            || {},
        );
        assert!(!ok);
        assert_eq!(*seen.borrow(), Some(Phase::Idle));
        assert_eq!(rec.phase(), Phase::Idle);
        // El que pierde la reserva no abre época.
        rec.transition(|s| s.claim_start());
        let claims = std::cell::Cell::new(0);
        assert!(!start_with(
            &rec,
            || claims.set(claims.get() + 1),
            || Some(1),
            || {}
        ));
        assert_eq!(claims.get(), 0);
    }

    #[cfg(unix)]
    fn rec_phase_hint(rec: &Recorder<u8>) -> Phase {
        rec.phase()
    }

    #[test]
    fn start_decision_ignores_unless_idle() {
        assert_eq!(start_decision(Phase::Idle), StartDecision::Proceed);
        assert_eq!(start_decision(Phase::Starting), StartDecision::Ignore);
        assert_eq!(start_decision(Phase::Recording), StartDecision::Ignore);
        assert_eq!(start_decision(Phase::Stopping), StartDecision::Ignore);
    }

    #[test]
    fn a_start_that_lost_the_race_is_rejected_on_the_recheck() {
        // Dos inicios pasan la primera mirada en reposo; el primero arranca y el segundo, al
        // volver a mirar con el candado tras resolver la carpeta, se descarta.
        let mut s: RecorderState<u8> = RecorderState::Idle;
        assert_eq!(start_decision(s.phase()), StartDecision::Proceed);
        assert_eq!(start_decision(s.phase()), StartDecision::Proceed);
        assert!(s.claim_start());
        assert!(!s.claim_start(), "el segundo pierde la reserva");
        s.start_succeeded(1);
        assert!(!s.request_start());
        assert!(matches!(s, RecorderState::Recording(1)));
    }

    #[test]
    fn double_toggle_while_stopping_does_nothing() {
        let mut s = RecorderState::Recording(7);
        assert_eq!(s.request_stop(), Some(7));
        assert_eq!(s.request_stop(), None);
        assert!(matches!(s, RecorderState::Stopping));
        assert!(!s.is_idle());
    }

    #[test]
    fn failed_start_leaves_idle() {
        let mut s: RecorderState<u8> = RecorderState::Idle;
        assert!(s.request_start());
        // el arranque falla: no se llama a start_succeeded
        assert!(s.is_idle());
        assert_eq!(s.request_stop(), None);
        assert!(s.is_idle());
    }

    #[test]
    fn last_target_persisted_only_when_changed() {
        let area = Target::AppArea(ceibo_core::windows::Rect {
            x: 0,
            y: 0,
            width: 2,
            height: 2,
        });
        assert_eq!(
            last_target_to_persist("screen", &Target::Screen, None),
            None
        );
        assert_eq!(
            last_target_to_persist("screen", &Target::Window("0x1".into()), None),
            Some("0x1".into())
        );
        assert_eq!(
            last_target_to_persist("0x1", &Target::Screen, None),
            Some("screen".into())
        );
        assert_eq!(
            last_target_to_persist("screen", &area, Some("Chrome")),
            Some("app:Chrome".into())
        );
        assert_eq!(
            last_target_to_persist("app:Chrome", &area, Some("Chrome")),
            None
        );
        assert_eq!(last_target_to_persist("0x1", &area, None), None);
    }

    #[test]
    fn a_failed_start_releases_the_reservation() {
        let mut s: RecorderState<u8> = RecorderState::Idle;
        assert!(s.claim_start());
        assert_eq!(s.phase(), Phase::Starting);
        assert!(!s.is_idle());
        assert_eq!(s.request_stop(), None, "no se detiene lo que no arrancó");
        s.start_failed();
        assert!(s.is_idle());
        s.start_succeeded(1);
        s.start_failed();
        assert_eq!(
            s.phase(),
            Phase::Recording,
            "start_failed solo actúa en Starting"
        );
    }

    /// Imita a tauri 2: un cambio de la bandeja fuera del hilo principal se encarga a ese hilo y
    /// se espera la respuesta (`run_item_main_thread!`).
    mod deadlock {
        use super::super::*;
        use std::sync::mpsc::{channel, Receiver, Sender};
        use std::sync::Arc;

        type Job = Box<dyn FnOnce() + Send>;
        const LIMIT: Duration = Duration::from_secs(5);

        fn native_call(main: &Sender<Job>) {
            let (done_tx, done_rx) = channel();
            main.send(Box::new(move || {
                let _ = done_tx.send(());
            }))
            .expect("hilo principal vivo");
            done_rx.recv().expect("el hilo principal responde");
        }

        /// El «hilo principal»: antes de atender cada cambio encargado (con el hilo de trabajo
        /// esperándolo), atiende un evento que mira el grabador como hacen el menú, el atajo y
        /// los comandos (`is_idle`, `toggle`, `refresh_idle_menu`). Termina cuando `work` acaba.
        fn run_main(rec: Arc<Recorder<u8>>, jobs: Receiver<Job>, finished: Receiver<()>) -> usize {
            let mut events = 0;
            loop {
                if finished.try_recv().is_ok() {
                    return events;
                }
                let Ok(job) = jobs.recv_timeout(Duration::from_millis(10)) else {
                    continue;
                };
                let _ = rec.is_idle();
                let _ = rec.phase() == Phase::Recording;
                let _ = refresh_idle_with(&rec, || {});
                events += 1;
                job();
            }
        }

        /// Corre `work` en un hilo de trabajo frente al hilo principal falso y exige que ambos
        /// terminen antes de `LIMIT`. Devuelve los eventos atendidos durante cambios de bandeja.
        fn both_finish(
            rec: Arc<Recorder<u8>>,
            work: impl FnOnce(&Recorder<u8>, &Sender<Job>) + Send + 'static,
        ) -> usize {
            let (jobs_tx, jobs_rx) = channel::<Job>();
            let (fin_tx, fin_rx) = channel();
            let (out_tx, out_rx) = channel();
            let worker_rec = rec.clone();
            std::thread::spawn(move || {
                work(&worker_rec, &jobs_tx);
                let _ = fin_tx.send(());
            });
            std::thread::spawn(move || {
                let _ = out_tx.send(run_main(rec, jobs_rx, fin_rx));
            });
            out_rx
                .recv_timeout(LIMIT)
                .expect("bloqueo mutuo: el hilo de trabajo y el principal no terminaron")
        }

        fn recording(v: u8) -> Arc<Recorder<u8>> {
            let rec = Arc::new(Recorder::default());
            assert_eq!(rec.transition(|s| s.claim_start()), Some(true));
            rec.transition(|s| s.start_succeeded(v));
            rec
        }

        #[test]
        fn stopping_never_hangs_the_main_thread() {
            let rec = recording(7);
            let events = both_finish(rec.clone(), |rec, main| {
                let out = stop_with(rec, || native_call(main), |a| *a, || native_call(main));
                assert_eq!(out, Some((7, 7)));
            });
            assert_eq!(
                events, 2,
                "«guardando» y reposo pasan por el hilo principal"
            );
            assert!(rec.is_idle());
        }

        #[test]
        fn starting_never_hangs_the_main_thread() {
            let rec = Arc::new(Recorder::default());
            let events = both_finish(rec.clone(), |rec, main| {
                // `prepare` también puede esperar al hilo principal (avisos).
                let ok = start_with(
                    rec,
                    || {},
                    || {
                        native_call(main);
                        Some(3)
                    },
                    || native_call(main),
                );
                assert!(ok);
            });
            assert_eq!(events, 2);
            assert_eq!(rec.phase(), Phase::Recording);
        }

        #[test]
        fn the_timer_never_hangs_the_main_thread() {
            let rec = recording(1);
            let events = both_finish(rec.clone(), |rec, main| {
                let polled = tick_with(rec, |a| *a + 1, |_| native_call(main));
                assert_eq!(polled, Some(2));
            });
            assert_eq!(events, 1);
        }

        #[test]
        fn the_idle_menu_from_a_worker_never_hangs_the_main_thread() {
            // `rebuild_idle_menu_if_idle` (hilo de la lista de ventanas).
            let rec = Arc::new(Recorder::default());
            let events = both_finish(rec, |rec, main| {
                rec.render(|phase| {
                    assert_eq!(phase, Phase::Idle);
                    native_call(main);
                });
            });
            assert_eq!(events, 1);
        }

        #[test]
        fn the_event_thread_defers_the_idle_menu_while_a_worker_changes_the_tray() {
            let rec: Recorder<u8> = Recorder::default();
            assert_eq!(refresh_idle_with(&rec, || {}), Some(true));
            rec.render(|_| {
                let mut ran = false;
                assert_eq!(refresh_idle_with(&rec, || ran = true), None);
                assert!(!ran);
            });
            let busy = recording(1);
            assert_eq!(
                refresh_idle_with(&busy, || panic!("no en reposo")),
                Some(false)
            );
        }

        #[test]
        fn the_last_tray_change_reflects_the_last_state() {
            // Un cronómetro que llega tarde (ya se pidió detener) no pisa el menú de «guardando».
            let rec = recording(1);
            let polled = rec
                .transition(|s| matches!(s, RecorderState::Recording(_)))
                .expect("candado sano");
            assert!(polled);
            let _ = rec.transition(|s| s.request_stop());
            let mut shown = false;
            rec.render(|phase| shown = phase == Phase::Recording);
            assert!(!shown);
            let mut timer_shown = false;
            assert_eq!(tick_with(&rec, |a| *a, |_| timer_shown = true), None);
            assert!(!timer_shown);
        }
    }
}
