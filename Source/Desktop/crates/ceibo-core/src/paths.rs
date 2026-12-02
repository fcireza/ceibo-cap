//! Carpeta y nombre de las grabaciones.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

/// `<Videos>/Grabaciones`; si el sistema no informa Videos, `~/Videos/Grabaciones`.
pub fn recordings_dir() -> PathBuf {
    let base = dirs::video_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Videos")))
        .unwrap_or_else(|| PathBuf::from("Videos"));
    base.join("Grabaciones")
}

/// Título del aviso cuando la carpeta elegida no se puede usar (el mismo texto que la app de macOS).
pub const SAVE_DIR_UNAVAILABLE_TITLE: &str = "Carpeta no disponible";

/// Cuerpo del aviso: «La carpeta elegida no está disponible; se usa <carpeta por defecto>.»
pub fn save_dir_unavailable_body(default_dir: &Path) -> String {
    format!(
        "La carpeta elegida no está disponible; se usa {}.",
        default_dir.display()
    )
}

/// Carpeta donde se guarda y, si se cayó a la por defecto, el cuerpo del aviso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveDir {
    pub dir: PathBuf,
    pub notice: Option<String>,
}

/// ¿Ruta absoluta? Solo por el texto, igual en todos los sistemas: `/…` (Unix), `C:\…` o `C:/…`
/// (unidad de Windows) y `\\servidor\…` (UNC). Todo lo demás (`a/b`, `C:a`, `.\a`) es relativo.
fn is_absolute_text(s: &str) -> bool {
    let b = s.as_bytes();
    s.starts_with('/')
        || s.starts_with("\\\\")
        || (b.len() >= 3
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && (b[2] == b'\\' || b[2] == b'/'))
}

/// Quita los separadores finales sin tocar una raíz (`/`, `C:\`).
fn trim_trailing_separators(s: &str) -> &str {
    let mut out = s;
    while out.len() > 1 && (out.ends_with('/') || out.ends_with('\\')) {
        let shorter = &out[..out.len() - 1];
        if shorter.len() == 2 && shorter.as_bytes()[1] == b':' {
            break; // `C:\` es la raíz de la unidad
        }
        out = shorter;
    }
    out
}

/// El texto del ajuste como ruta absoluta: expande `~` y `~/…` (o `~\…`) con `home`; no expande
/// variables de entorno (`$HOME`, `%USERPROFILE%` quedan tal cual). `None` si es relativa o si
/// usa `~usuario` o `~` sin carpeta personal.
pub fn expand_save_dir(setting: &str, home: Option<&Path>) -> Option<PathBuf> {
    let s = trim_trailing_separators(setting.trim());
    if s == "~" {
        return home.map(Path::to_path_buf);
    }
    if let Some(rest) = s.strip_prefix("~/").or_else(|| s.strip_prefix("~\\")) {
        return home.map(|h| h.join(rest));
    }
    is_absolute_text(s).then(|| PathBuf::from(s))
}

/// Elige la carpeta de las grabaciones: vacío → `default_dir`; si no, la carpeta del ajuste cuando
/// `probe` dice que existe, es una carpeta y se puede escribir. Si no se puede usar (también si es
/// relativa) se usa `default_dir` con el aviso. Pura: `probe` y `home` vienen de afuera.
pub fn resolve_save_dir_with_home(
    setting: &str,
    default_dir: &Path,
    home: Option<&Path>,
    probe: impl Fn(&Path) -> bool,
) -> SaveDir {
    if setting.trim().is_empty() {
        return SaveDir {
            dir: default_dir.to_path_buf(),
            notice: None,
        };
    }
    match expand_save_dir(setting, home) {
        Some(dir) if probe(&dir) => SaveDir { dir, notice: None },
        _ => SaveDir {
            dir: default_dir.to_path_buf(),
            notice: Some(save_dir_unavailable_body(default_dir)),
        },
    }
}

/// `resolve_save_dir_with_home` con la carpeta personal del sistema.
pub fn resolve_save_dir(
    setting: &str,
    default_dir: &Path,
    probe: impl Fn(&Path) -> bool,
) -> SaveDir {
    resolve_save_dir_with_home(setting, default_dir, dirs::home_dir().as_deref(), probe)
}

/// Prueba real: existe, es una carpeta y se puede escribir (crea y borra un archivo temporal).
pub fn is_writable_dir(dir: &Path) -> bool {
    if !std::fs::metadata(dir).is_ok_and(|m| m.is_dir()) {
        return false;
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let probe = dir.join(format!(".ceibo-write-test-{}-{nanos}", std::process::id()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(f) => {
            drop(f);
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Plazo máximo de la prueba real: una carpeta en un montaje inalcanzable (red, disco extraíble)
/// cuenta como no disponible pasado este tiempo.
pub const SAVE_DIR_PROBE_TIMEOUT: Duration = Duration::from_secs(2);

/// Una prueba en curso: el resultado lo deja el hilo que prueba y lo leen todos los que esperan.
struct InFlight {
    started: Instant,
    result: Arc<(Mutex<Option<bool>>, Condvar)>,
}

/// Pruebas en curso por carpeta. Mientras una carpeta tiene una prueba sin terminar (por ejemplo un
/// montaje colgado), otra llamada para la misma carpeta no lanza otro hilo: espera ese resultado.
/// Así un montaje colgado deja como mucho un hilo bloqueado por carpeta, no uno por grabación.
#[derive(Clone, Default)]
pub struct ProbeRegistry {
    in_flight: Arc<Mutex<HashMap<PathBuf, InFlight>>>,
}

/// `Mutex::lock` sin pánico: un hilo que entró en pánico con el candado no debe romper las pruebas.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ProbeRegistry {
    /// El registro de todo el proceso (el que usan `probe_with_timeout` y `effective_save_dir`).
    pub fn global() -> &'static ProbeRegistry {
        static GLOBAL: OnceLock<ProbeRegistry> = OnceLock::new();
        GLOBAL.get_or_init(ProbeRegistry::default)
    }

    /// Cantidad de carpetas con una prueba sin terminar.
    pub fn in_flight_count(&self) -> usize {
        lock(&self.in_flight).len()
    }

    /// Corre `probe(dir)` en un hilo y espera como mucho `timeout`; sin respuesta a tiempo la
    /// carpeta cuenta como no disponible y el hilo queda suelto (no impide que el proceso termine).
    ///
    /// Si ya hay una prueba en curso para `dir`, no se lanza otro hilo (ni se usa este `probe`): se
    /// espera el mismo resultado hasta que esa prueba cumpla su plazo (`started + timeout`); si ya
    /// lo pasó (está colgada) se contesta «no disponible» enseguida. La entrada se borra cuando la
    /// prueba termina, así que la siguiente llamada vuelve a probar.
    pub fn probe(
        &self,
        dir: &Path,
        timeout: Duration,
        probe: impl FnOnce(&Path) -> bool + Send + 'static,
    ) -> bool {
        let (result, deadline) = {
            let mut map = lock(&self.in_flight);
            if let Some(f) = map.get(dir) {
                let deadline = f.started + timeout;
                if Instant::now() >= deadline {
                    return false; // la prueba en curso ya pasó su plazo: sigue colgada
                }
                (Arc::clone(&f.result), deadline)
            } else {
                let started = Instant::now();
                let result = Arc::new((Mutex::new(None), Condvar::new()));
                let worker_result = Arc::clone(&result);
                let registry = self.clone();
                let key = dir.to_path_buf();
                let worker_dir = key.clone();
                let spawned = std::thread::Builder::new()
                    .name("ceibo-save-dir-probe".into())
                    .spawn(move || {
                        let ok = probe(&worker_dir);
                        // Primero se saca la entrada (solo si sigue siendo la de esta prueba) y
                        // después se publica: quien llegue luego lanza una prueba nueva.
                        {
                            let mut map = lock(&registry.in_flight);
                            if map
                                .get(&worker_dir)
                                .is_some_and(|f| Arc::ptr_eq(&f.result, &worker_result))
                            {
                                map.remove(&worker_dir);
                            }
                        }
                        let (slot, ready) = &*worker_result;
                        *lock(slot) = Some(ok);
                        ready.notify_all();
                    });
                if spawned.is_err() {
                    return false;
                }
                map.insert(
                    key,
                    InFlight {
                        started,
                        result: Arc::clone(&result),
                    },
                );
                (result, started + timeout)
            }
        };
        let (slot, ready) = &*result;
        let mut answer = lock(slot);
        loop {
            if let Some(ok) = *answer {
                return ok;
            }
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            answer = ready
                .wait_timeout(answer, deadline - now)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

/// `ProbeRegistry::global().probe(…)`: corre `probe` en un hilo aparte, espera como mucho
/// `timeout` y junta las llamadas simultáneas para la misma carpeta en una sola prueba.
pub fn probe_with_timeout(
    dir: &Path,
    timeout: Duration,
    probe: impl FnOnce(&Path) -> bool + Send + 'static,
) -> bool {
    ProbeRegistry::global().probe(dir, timeout, probe)
}

/// `is_writable_dir` con el plazo `SAVE_DIR_PROBE_TIMEOUT`: nunca cuelga a quien la llama.
pub fn is_writable_dir_bounded(dir: &Path) -> bool {
    probe_with_timeout(dir, SAVE_DIR_PROBE_TIMEOUT, is_writable_dir)
}

/// La carpeta de grabaciones efectiva para el ajuste `save_dir` (por defecto si está vacío o no
/// se puede usar, con el aviso). La prueba tarda como mucho `SAVE_DIR_PROBE_TIMEOUT`.
pub fn effective_save_dir(setting: &str) -> SaveDir {
    resolve_save_dir(setting, &recordings_dir(), is_writable_dir_bounded)
}

/// Fecha y hora como enteros simples (sin dependencias de fechas).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timestamp {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl Timestamp {
    /// Convierte segundos desde la época Unix a fecha civil UTC.
    pub fn from_unix_utc(secs: u64) -> Self {
        let days = (secs / 86_400) as i64;
        let rem = secs % 86_400;
        // Algoritmo de Howard Hinnant (civil_from_days).
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let year = (yoe + era * 400 + i64::from(month <= 2)) as i32;
        Self {
            year,
            month,
            day,
            hour: (rem / 3600) as u32,
            minute: (rem % 3600 / 60) as u32,
            second: (rem % 60) as u32,
        }
    }
}

impl Timestamp {
    /// Hora actual en la zona horaria local; si no se puede resolver, UTC.
    pub fn now_local() -> Self {
        use chrono::{Datelike, Local, TimeZone, Timelike};
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        match i64::try_from(secs)
            .ok()
            .and_then(|s| Local.timestamp_opt(s, 0).single())
        {
            Some(t) => Self {
                year: t.year(),
                month: t.month(),
                day: t.day(),
                hour: t.hour(),
                minute: t.minute(),
                second: t.second(),
            },
            None => Self::from_unix_utc(secs),
        }
    }
}

/// `ceibo-YYYY-MM-DD_HH-mm-ss.mp4`
pub fn recording_file_name(t: Timestamp) -> String {
    format!(
        "ceibo-{:04}-{:02}-{:02}_{:02}-{:02}-{:02}.mp4",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_name_is_zero_padded() {
        let t = Timestamp {
            year: 2026,
            month: 1,
            day: 2,
            hour: 3,
            minute: 4,
            second: 5,
        };
        assert_eq!(recording_file_name(t), "ceibo-2026-01-02_03-04-05.mp4");
    }

    #[test]
    fn unix_epoch_converts() {
        let t = Timestamp::from_unix_utc(0);
        assert_eq!(recording_file_name(t), "ceibo-1970-01-01_00-00-00.mp4");
    }

    #[test]
    fn known_instants_convert() {
        // 2000-02-29 12:34:56 UTC y 2026-11-28 23:59:59 UTC
        assert_eq!(
            recording_file_name(Timestamp::from_unix_utc(951_827_696)),
            "ceibo-2000-02-29_12-34-56.mp4"
        );
        assert_eq!(
            recording_file_name(Timestamp::from_unix_utc(1_795_910_399)),
            "ceibo-2026-11-28_23-59-59.mp4"
        );
    }

    #[test]
    fn now_local_is_a_valid_civil_time() {
        let t = Timestamp::now_local();
        assert!(t.year >= 2024);
        assert!((1..=12).contains(&t.month) && (1..=31).contains(&t.day));
        assert!(t.hour < 24 && t.minute < 60 && t.second < 61);
    }

    /// Sonda falsa: solo las rutas de `ok` existen, son carpetas y se pueden escribir. Compara como
    /// `Path` (por componentes), no como texto: en Windows `home.join("x")` da `/home/a\\x`, que es
    /// la misma ruta que `/home/a/x`.
    fn fake(ok: &'static [&'static str]) -> impl Fn(&Path) -> bool {
        move |p: &Path| ok.iter().any(|o| Path::new(o) == p)
    }

    /// Lo que produce `~/rest` con la carpeta personal de prueba: armado con `join`, como el código.
    fn home_join(rest: &str) -> SaveDir {
        SaveDir {
            dir: Path::new("/home/a").join(rest),
            notice: None,
        }
    }

    const DEF: &str = "/home/a/Videos/Grabaciones";
    const NOTICE: &str =
        "La carpeta elegida no está disponible; se usa /home/a/Videos/Grabaciones.";

    fn resolve(setting: &str, ok: &'static [&'static str]) -> SaveDir {
        resolve_save_dir_with_home(
            setting,
            Path::new(DEF),
            Some(Path::new("/home/a")),
            fake(ok),
        )
    }

    fn fell_back() -> SaveDir {
        SaveDir {
            dir: PathBuf::from(DEF),
            notice: Some(NOTICE.into()),
        }
    }

    fn chosen(p: &str) -> SaveDir {
        SaveDir {
            dir: PathBuf::from(p),
            notice: None,
        }
    }

    #[test]
    fn empty_setting_is_the_default_without_probing() {
        let never = |_: &Path| -> bool { panic!("no se prueba la carpeta por defecto") };
        for s in ["", "   "] {
            assert_eq!(
                resolve_save_dir_with_home(s, Path::new(DEF), None, never),
                SaveDir {
                    dir: PathBuf::from(DEF),
                    notice: None
                }
            );
        }
    }

    #[test]
    fn a_usable_folder_is_used() {
        assert_eq!(
            resolve("/media/a/Videos", &["/media/a/Videos"]),
            chosen("/media/a/Videos")
        );
    }

    #[test]
    fn missing_not_a_directory_or_not_writable_falls_back_with_the_notice() {
        // La sonda junta los tres casos: no existe, es un archivo o no se puede escribir.
        assert_eq!(resolve("/media/usb/Grabaciones", &[]), fell_back());
        assert_eq!(resolve("/home/a/notas.txt", &["/home/a/otra"]), fell_back());
        assert_eq!(resolve("/solo-lectura", &[]), fell_back());
    }

    #[test]
    fn the_notice_uses_the_macos_wording_with_the_default_folder() {
        assert_eq!(SAVE_DIR_UNAVAILABLE_TITLE, "Carpeta no disponible");
        assert_eq!(save_dir_unavailable_body(Path::new(DEF)), NOTICE);
    }

    #[test]
    fn relative_paths_are_never_followed() {
        let all = |_: &Path| true;
        for s in [
            "Videos",
            "./Videos",
            "../x",
            "a/b",
            ".\\Videos",
            "C:Videos",
            "~otro/x",
            "$HOME/Videos",
            "%USERPROFILE%\\Videos",
        ] {
            assert_eq!(
                resolve_save_dir_with_home(s, Path::new(DEF), Some(Path::new("/home/a")), all),
                fell_back(),
                "{s}"
            );
        }
    }

    #[test]
    fn tilde_expands_to_home_only() {
        assert_eq!(
            resolve("~/Grabar", &["/home/a/Grabar"]),
            home_join("Grabar")
        );
        assert_eq!(resolve("~", &["/home/a"]), chosen("/home/a"));
        assert_eq!(
            resolve_save_dir_with_home("~/x", Path::new(DEF), None, |_: &Path| true),
            fell_back(),
            "sin carpeta personal no se adivina"
        );
    }

    #[test]
    fn trailing_separators_are_ignored_but_roots_stay() {
        assert_eq!(
            resolve("/media/a/Videos///", &["/media/a/Videos"]),
            chosen("/media/a/Videos")
        );
        assert_eq!(
            resolve("  /media/a/Videos/  ", &["/media/a/Videos"]),
            chosen("/media/a/Videos")
        );
        assert_eq!(resolve("/", &["/"]), chosen("/"));
        assert_eq!(resolve("C:\\", &["C:\\"]), chosen("C:\\"));
        assert_eq!(
            resolve("D:\\Videos\\\\", &["D:\\Videos"]),
            chosen("D:\\Videos")
        );
    }

    #[test]
    fn windows_style_paths_are_absolute_text() {
        // Como texto, sin llamar al sistema: valen en cualquier máquina de CI.
        assert_eq!(
            resolve("D:\\Videos\\Clases", &["D:\\Videos\\Clases"]),
            chosen("D:\\Videos\\Clases")
        );
        assert_eq!(
            resolve("e:/Grabaciones", &["e:/Grabaciones"]),
            chosen("e:/Grabaciones")
        );
        assert_eq!(
            resolve("\\\\nas\\videos", &["\\\\nas\\videos"]),
            chosen("\\\\nas\\videos")
        );
        assert_eq!(
            resolve("~\\Videos", &["/home/a/Videos"]),
            home_join("Videos")
        );
        assert_eq!(resolve("D:\\No", &[]), fell_back());
    }

    #[test]
    fn a_slow_probe_times_out_as_unavailable() {
        let t = std::time::Instant::now();
        let slow = |_: &Path| {
            std::thread::sleep(std::time::Duration::from_secs(2));
            true
        };
        assert!(!probe_with_timeout(
            Path::new("/red/caida"),
            std::time::Duration::from_millis(50),
            slow
        ));
        assert!(
            t.elapsed() < std::time::Duration::from_secs(1),
            "no espera al hilo colgado"
        );
    }

    #[test]
    fn a_fast_probe_answers_within_the_timeout() {
        let timeout = std::time::Duration::from_secs(5);
        assert!(probe_with_timeout(Path::new("/x"), timeout, |p: &Path| p == Path::new("/x")));
        assert!(!probe_with_timeout(Path::new("/x"), timeout, |_: &Path| {
            false
        }));
        let d = tempfile::tempdir().expect("tmp");
        assert!(is_writable_dir_bounded(d.path()));
        assert!(!is_writable_dir_bounded(&d.path().join("no-existe")));
    }

    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    /// Sonda falsa que cuenta los hilos que corren y queda colgada hasta que se abre `gate`.
    fn stuck_probe(
        spawned: &Arc<AtomicUsize>,
        gate: &Arc<AtomicBool>,
        answer: bool,
    ) -> impl FnOnce(&Path) -> bool + Send + 'static {
        let (spawned, gate) = (Arc::clone(spawned), Arc::clone(gate));
        move |_: &Path| {
            spawned.fetch_add(1, Ordering::SeqCst);
            while !gate.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            answer
        }
    }

    fn wait_until_idle(r: &ProbeRegistry) {
        let t = Instant::now();
        while r.in_flight_count() > 0 {
            assert!(t.elapsed() < Duration::from_secs(5), "la prueba no terminó");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_stuck_mount_runs_one_probe_thread_for_every_caller() {
        let r = ProbeRegistry::default();
        let spawned = Arc::new(AtomicUsize::new(0));
        let gate = Arc::new(AtomicBool::new(false));
        let dir = Path::new("/red/colgada");
        let limit = Duration::from_millis(150);
        // Varias llamadas a la vez contra la misma carpeta colgada.
        let callers: Vec<_> = (0..6)
            .map(|_| {
                let (r, probe) = (r.clone(), stuck_probe(&spawned, &gate, true));
                std::thread::spawn(move || {
                    let t = Instant::now();
                    (
                        r.probe(Path::new("/red/colgada"), limit, probe),
                        t.elapsed(),
                    )
                })
            })
            .collect();
        for c in callers {
            let (ok, took) = c.join().expect("join");
            assert!(!ok, "colgada cuenta como no disponible");
            assert!(took < Duration::from_secs(1), "respeta el plazo: {took:?}");
        }
        // Llamadas seguidas, con la prueba ya pasada de plazo: contestan enseguida sin otro hilo.
        for _ in 0..3 {
            let t = Instant::now();
            assert!(!r.probe(dir, limit, stuck_probe(&spawned, &gate, true)));
            assert!(
                t.elapsed() < Duration::from_millis(100),
                "no espera otra vez"
            );
        }
        assert_eq!(
            spawned.load(Ordering::SeqCst),
            1,
            "un solo hilo por carpeta"
        );
        assert_eq!(r.in_flight_count(), 1);
        // Otra carpeta no comparte la prueba.
        let other = Arc::new(AtomicUsize::new(0));
        assert!(r.probe(Path::new("/otra"), limit, {
            let other = Arc::clone(&other);
            move |_: &Path| {
                other.fetch_add(1, Ordering::SeqCst);
                true
            }
        }));
        assert_eq!(other.load(Ordering::SeqCst), 1);
        // Cuando la prueba colgada termina, la entrada se va y la siguiente llamada prueba de nuevo.
        gate.store(true, Ordering::SeqCst);
        wait_until_idle(&r);
        assert!(r.probe(dir, limit, stuck_probe(&spawned, &gate, true)));
        assert_eq!(spawned.load(Ordering::SeqCst), 2);
        wait_until_idle(&r);
    }

    #[test]
    fn a_caller_that_arrives_during_a_slow_probe_shares_its_answer() {
        let r = ProbeRegistry::default();
        let spawned = Arc::new(AtomicUsize::new(0));
        let gate = Arc::new(AtomicBool::new(false));
        let limit = Duration::from_secs(5);
        let first = {
            let (r, probe) = (r.clone(), stuck_probe(&spawned, &gate, true));
            std::thread::spawn(move || r.probe(Path::new("/lenta"), limit, probe))
        };
        while r.in_flight_count() == 0 {
            std::thread::sleep(Duration::from_millis(5));
        }
        let second = {
            let (r, probe) = (r.clone(), stuck_probe(&spawned, &gate, false));
            std::thread::spawn(move || r.probe(Path::new("/lenta"), limit, probe))
        };
        std::thread::sleep(Duration::from_millis(50));
        gate.store(true, Ordering::SeqCst);
        assert!(first.join().expect("join"));
        assert!(
            second.join().expect("join"),
            "recibe el resultado de la primera"
        );
        assert_eq!(spawned.load(Ordering::SeqCst), 1);
        wait_until_idle(&r);
    }

    #[test]
    fn the_real_probe_needs_a_writable_directory() {
        let d = tempfile::tempdir().expect("tmp");
        assert!(is_writable_dir(d.path()));
        assert_eq!(
            std::fs::read_dir(d.path()).expect("ls").count(),
            0,
            "no deja el archivo de prueba"
        );
        let file = d.path().join("f.txt");
        std::fs::write(&file, "x").expect("write");
        assert!(!is_writable_dir(&file));
        assert!(!is_writable_dir(&d.path().join("no-existe")));
    }

    #[test]
    fn recordings_dir_ends_with_grabaciones() {
        assert!(recordings_dir().ends_with("Grabaciones"));
    }
}
