//! Espera de parada del CLI (Enter o tiempo); el control de ffmpeg vive en ceibo-core.

use std::io::{self, BufRead};
use std::process::Child;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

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
