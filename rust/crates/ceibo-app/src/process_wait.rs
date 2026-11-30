//! Espera de parada de `ceibo-app record` (Enter o tiempo); el control de ffmpeg vive en ceibo-core.

use std::io::{self, BufRead};
use std::process::Child;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// `read_line` devuelve 0 bytes al llegar al fin de stdin: eso no es una pulsación de Enter.
fn enter_pressed(bytes_read: usize) -> bool {
    bytes_read > 0
}

/// Espera `seconds` o Enter (lo que ocurra primero) o a que ffmpeg termine solo.
pub fn wait_for_stop(child: &mut Child, seconds: Option<u64>) -> io::Result<()> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        let read = io::stdin().lock().read_line(&mut line).unwrap_or(0);
        if enter_pressed(read) {
            let _ = tx.send(());
        } else {
            // stdin cerrado o redirigido (scripts, cron, CI): nadie va a pulsar Enter.
            // Se mantiene vivo el emisor para que `--seconds` mande y no se corte al instante.
            thread::park();
        }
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

#[cfg(test)]
mod tests {
    use super::enter_pressed;

    #[test]
    fn end_of_input_is_not_an_enter_press() {
        assert!(!enter_pressed(0));
        assert!(enter_pressed(1));
    }
}
