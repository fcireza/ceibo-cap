//! Control del proceso ffmpeg.

use std::io::{self, Write};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

const STOP_TIMEOUT: Duration = Duration::from_secs(10);

pub fn spawn_ffmpeg(args: &[String], verbose: bool) -> io::Result<Child> {
    let mut cmd = Command::new("ffmpeg");
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(if verbose {
            Stdio::inherit()
        } else {
            Stdio::null()
        });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.spawn()
}

/// Detiene ffmpeg con `q\n` y lo mata si no termina en 10 s.
/// Devuelve `true` si salió limpio. Si ya había terminado, devuelve si lo hizo con éxito:
/// un ffmpeg que falla al arrancar (pantalla, dispositivo o ventana inválidos) no es una grabación guardada.
pub fn stop_gracefully(child: &mut Child) -> io::Result<bool> {
    if let Some(status) = child.try_wait()? {
        return Ok(status.success());
    }
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(b"q\n");
        let _ = stdin.flush();
    }
    let start = Instant::now();
    while start.elapsed() < STOP_TIMEOUT {
        if let Some(status) = child.try_wait()? {
            return Ok(status.success());
        }
        thread::sleep(Duration::from_millis(100));
    }
    child.kill()?;
    child.wait()?;
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lanza `cargo` (siempre disponible al correr los tests) con `args` y espera a que termine solo.
    fn finished_child(args: &[&str]) -> Child {
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
        let mut child = Command::new(cargo)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("cargo");
        // `wait` no consume el estado que lee después `try_wait`.
        let _ = child.wait();
        child
    }

    #[test]
    fn a_child_that_already_exited_successfully_counts_as_saved() {
        let mut child = finished_child(&["--version"]);
        assert!(stop_gracefully(&mut child).expect("stop"));
    }

    #[test]
    fn a_child_that_already_failed_is_not_reported_as_saved() {
        let mut child = finished_child(&["--ceibo-no-such-flag"]);
        assert!(!stop_gracefully(&mut child).expect("stop"));
    }
}
