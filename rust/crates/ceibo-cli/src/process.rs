//! Control del proceso ffmpeg (sin pruebas unitarias: lanza procesos reales).

use std::io::{self, BufRead, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const STOP_TIMEOUT: Duration = Duration::from_secs(10);

pub fn spawn_ffmpeg(args: &[String], verbose: bool) -> io::Result<Child> {
    Command::new("ffmpeg")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(if verbose {
            Stdio::inherit()
        } else {
            Stdio::null()
        })
        .spawn()
}

/// Espera `seconds` o Enter (lo que ocurra primero) o a que ffmpeg termine solo.
pub fn wait_for_stop(child: &mut Child, seconds: Option<u64>) -> io::Result<()> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        let _ = io::stdin().lock().read_line(&mut line);
        let _ = tx.send(());
    });
    let deadline = seconds.map(|s| Instant::now() + Duration::from_secs(s));
    loop {
        if child.try_wait()?.is_some() {
            return Ok(());
        }
        if deadline.is_some_and(|d| Instant::now() >= d)
            || rx.recv_timeout(Duration::from_millis(200)).is_ok()
        {
            return Ok(());
        }
    }
}

/// Detiene ffmpeg con `q\n` y lo mata si no termina en 10 s.
/// Devuelve `true` si salió limpio.
pub fn stop_gracefully(child: &mut Child) -> io::Result<bool> {
    if child.try_wait()?.is_some() {
        return Ok(true);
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
