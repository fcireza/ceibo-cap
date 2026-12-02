//! Grabación: arranca y detiene ffmpeg, cronómetro, avisos y cambio de menú.
//! Toca procesos y ventanas reales, por eso se verifica solo en máquinas reales.

use crate::format::format_size;
use crate::menu_model::tooltip;
use crate::monitor::AlertState;
use crate::{notify, tray, AppState};
use ceibo_core::paths::{effective_save_dir, recording_file_name, Timestamp};
use ceibo_core::process;
use ceibo_core::record::{build_record_plan, RecordRequest, Target, TargetOs};
use ceibo_core::settings::Settings;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};

const CHECK_EVERY: Duration = Duration::from_secs(30);

pub struct Active {
    child: Child,
    /// Captura del audio del sistema (Windows); se suelta al terminar la grabación.
    _loopback: Option<ceibo_core::loopback::Loopback>,
    output: PathBuf,
    started: Instant,
    alerts: AlertState,
    last_check: Instant,
}

/// Estado de la grabación. `Stopping` dura hasta que ffmpeg termina de guardar.
#[derive(Debug)]
pub enum RecorderState<T> {
    Idle,
    Recording(T),
    Stopping,
}

impl<T> RecorderState<T> {
    pub fn is_idle(&self) -> bool {
        matches!(self, Self::Idle)
    }

    /// Solo se puede empezar desde reposo (no durante `Recording` ni `Stopping`).
    pub fn request_start(&self) -> bool {
        self.is_idle()
    }

    /// Un arranque exitoso pasa a `Recording`; uno fallido no llama a esto y sigue en reposo.
    pub fn start_succeeded(&mut self, active: T) {
        *self = Self::Recording(active);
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
pub fn is_idle(app: &AppHandle) -> bool {
    app.state::<AppState>()
        .recorder
        .lock()
        .map(|r| r.is_idle())
        .unwrap_or(false)
}

/// Alterna: detiene si graba; si guarda no hace nada; en reposo graba lo último elegido.
pub fn toggle(app: &AppHandle) {
    let (recording, idle) = match app.state::<AppState>().recorder.lock() {
        Ok(r) => (matches!(*r, RecorderState::Recording(_)), r.is_idle()),
        Err(_) => return,
    };
    if recording {
        stop_async(app);
    } else if idle {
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

/// La decisión pura a partir del estado del grabador (`None`: el candado está ocupado o roto y no
/// se sabe todavía; se decide en el hilo de trabajo, que sí puede esperar el candado).
fn start_decision<T>(state: Option<&RecorderState<T>>) -> StartDecision {
    match state {
        Some(s) if !s.request_start() => StartDecision::Ignore,
        _ => StartDecision::Proceed,
    }
}

/// Inicio desde el menú, el ícono o el atajo: nunca espera en el hilo de eventos. Si ya se graba
/// o se guarda, se ignora enseguida; si no, la carpeta de «Guardar en» (que puede tardar hasta
/// `SAVE_DIR_PROBE_TIMEOUT` en un montaje colgado) se resuelve y la grabación arranca en otro hilo.
/// Aquí solo se usa `try_lock`: el hilo de eventos no debe esperar a un hilo que tiene el candado
/// mientras cambia el menú (eso también pasa por el hilo de eventos).
pub fn start(app: &AppHandle, target: Target) {
    let decision = {
        let state = app.state::<AppState>();
        let guard = state.recorder.try_lock();
        start_decision(guard.as_deref().ok())
    };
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
/// «Guardar en» SIN el candado (la prueba puede tardar y no debe frenar el tick ni el detener) y
/// vuelve a comprobar con el candado tomado, porque otro inicio pudo ganar mientras tanto.
fn start_named(app: &AppHandle, target: Target, app_name: Option<&str>) {
    let state = app.state::<AppState>();
    let decision = match state.recorder.lock() {
        Ok(g) => start_decision(Some(&*g)),
        Err(_) => return,
    };
    if decision == StartDecision::Ignore {
        return;
    }
    let settings = Settings::load(&state.settings_path);
    let save = effective_save_dir(&settings.save_dir);
    let Ok(mut guard) = state.recorder.lock() else {
        return;
    };
    // Otro inicio pudo arrancar mientras se probaba la carpeta: este se descarta sin avisar.
    if !guard.request_start() {
        return;
    }
    let Some(os) = host_os() else {
        notify::error(
            app,
            "Este sistema no está soportado: usa la app de barra de menú de macOS.",
        );
        return;
    };
    if os == TargetOs::Linux {
        if let Some(reason) = ceibo_core::windows::wayland_refusal_from_env() {
            notify::error(app, reason);
            return;
        }
    }
    // «Guardar en»: una carpeta no disponible cae a la por defecto con un aviso, después de
    // aceptar el inicio (una vez por apertura de la app, ver `notify::save_dir_unavailable`).
    if let Some(notice) = &save.notice {
        notify::save_dir_unavailable(app, notice);
    }
    let output = save.dir.join(recording_file_name(Timestamp::now_local()));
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
        match ceibo_core::loopback::Loopback::start() {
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
    let plan = match build_record_plan(&req, os) {
        Ok(p) => p,
        Err(e) => {
            notify::error(
                app,
                &format!(
                    "{e} Define la variable CEIBO_MIC_DEVICE o desactiva el micrófono en Ajustes."
                ),
            );
            return;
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
            return;
        }
    }
    match process::spawn_ffmpeg(&plan.args, false) {
        Ok(child) => {
            guard.start_succeeded(Active {
                child,
                _loopback: loopback,
                output,
                started: Instant::now(),
                alerts: AlertState::default(),
                last_check: Instant::now(),
            });
            tray::show_recording(app, 0);
            drop(guard);
            if let Some(last) = last_target_to_persist(&settings.last_target, &target, app_name) {
                persist_last_target(&state.settings_path, last);
            }
            if settings.notify_start {
                notify::info(app, "Grabando", "Grabación iniciada.");
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => notify::error(
            app,
            "No se encontró ffmpeg. Instálalo (Linux: sudo apt install ffmpeg; Windows: winget install ffmpeg) y vuelve a intentar.",
        ),
        Err(e) => notify::error(app, &format!("No se pudo iniciar ffmpeg: {e}")),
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
    let taken = match state.recorder.lock() {
        Ok(mut g) => {
            let t = g.request_stop();
            if t.is_some() {
                tray::show_stopping(app);
            }
            t
        }
        Err(_) => None,
    };
    let Some(mut active) = taken else {
        return;
    };
    let result = process::stop_gracefully(&mut active.child);
    if let Ok(mut g) = state.recorder.lock() {
        g.stop_finished();
        // Con el candado tomado, para que un `tick` o un inicio no se cuelen entre medias;
        // `show_idle` no vuelve a bloquear el estado (ver su documentación).
        tray::show_idle(app);
    }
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
            notify::error(
                app,
                "ffmpeg no terminó bien; el archivo puede estar incompleto.",
            );
        }
        Err(e) => {
            eprintln!("ceibo: no se pudo detener ffmpeg: {e}");
            notify::error(
                app,
                &format!("No se pudo detener ffmpeg ({e}); el archivo puede estar incompleto."),
            );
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
    let mut ended = false;
    let mut alerts = Vec::new();
    if let Ok(mut guard) = state.recorder.lock() {
        if let RecorderState::Recording(a) = &mut *guard {
            if matches!(a.child.try_wait(), Ok(Some(_))) {
                ended = true;
            }
            let secs = a.started.elapsed().as_secs();
            // Se actualiza con el candado tomado: un stop no puede cambiar el menú en medio.
            tray::update_timer(app, secs, &tooltip(Some(secs)));
            if a.last_check.elapsed() >= CHECK_EVERY {
                a.last_check = Instant::now();
                let settings = Settings::load(&state.settings_path);
                let free = a.output.parent().and_then(|d| fs4::available_space(d).ok());
                let size = std::fs::metadata(&a.output).map(|m| m.len()).unwrap_or(0);
                alerts = a.alerts.check(&settings, free, size);
            }
        }
    }
    for alert in alerts {
        let (t, b) = alert.title_and_body();
        notify::info(app, &t, &b);
    }
    if ended {
        stop_async(app);
    }
}

/// Salir: si graba, detiene y guarda primero.
pub fn quit(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        stop_blocking(&app);
        // Si ya se estaba guardando, espera a que termine antes de salir.
        for _ in 0..300 {
            if is_idle(&app) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        app.exit(0);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn start_decision_ignores_unless_idle_and_defers_when_unknown() {
        let idle: RecorderState<u8> = RecorderState::Idle;
        assert_eq!(start_decision(Some(&idle)), StartDecision::Proceed);
        assert_eq!(
            start_decision(Some(&RecorderState::Recording(1))),
            StartDecision::Ignore
        );
        assert_eq!(
            start_decision(Some(&RecorderState::<u8>::Stopping)),
            StartDecision::Ignore
        );
        // Candado ocupado: no se sabe; el hilo de trabajo vuelve a mirar con el candado.
        assert_eq!(start_decision::<u8>(None), StartDecision::Proceed);
    }

    #[test]
    fn a_start_that_lost_the_race_is_rejected_on_the_recheck() {
        // Dos inicios pasan la primera mirada en reposo; el primero arranca y el segundo, al
        // volver a mirar con el candado tras resolver la carpeta, se descarta.
        let mut s: RecorderState<u8> = RecorderState::Idle;
        assert_eq!(start_decision(Some(&s)), StartDecision::Proceed);
        assert_eq!(start_decision(Some(&s)), StartDecision::Proceed);
        assert!(s.request_start());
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
}
