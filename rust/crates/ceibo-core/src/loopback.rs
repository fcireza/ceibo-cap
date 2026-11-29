//! Audio del sistema en Windows: loopback WASAPI servido a ffmpeg por un socket local.
//!
//! `Loopback::start` abre un puerto en 127.0.0.1, captura la salida de audio predeterminada
//! y, cuando ffmpeg se conecta (`-i tcp://127.0.0.1:<puerto>`), le entrega PCM `f32le`.
//! Al soltar el `Loopback` se detiene la captura. En otros sistemas devuelve un error.

use crate::record::SystemAudioInput;
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Cuánto espera a que ffmpeg se conecte antes de rendirse.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);

pub struct Loopback {
    stop: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
    input: SystemAudioInput,
}

impl Loopback {
    /// Datos que ffmpeg necesita para leer este audio.
    pub fn input(&self) -> SystemAudioInput {
        self.input
    }

    /// Empieza a capturar. Error si no hay dispositivo de salida o no se puede abrir.
    pub fn start() -> Result<Loopback, String> {
        let listener = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("no se pudo abrir el puerto local: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("no se pudo leer el puerto local: {e}"))?
            .port();
        listener
            .set_nonblocking(true)
            .map_err(|e| format!("no se pudo configurar el puerto local: {e}"))?;
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel::<Vec<f32>>();
        let (fmt_tx, fmt_rx) = mpsc::channel::<Result<(u32, u16), String>>();

        let capture_stop = Arc::clone(&stop);
        let capture = std::thread::spawn(move || {
            platform::capture(tx, fmt_tx, capture_stop);
        });
        let (sample_rate, channels) = fmt_rx
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| "la captura de audio del sistema no respondió".to_string())??;

        let writer_stop = Arc::clone(&stop);
        let writer = std::thread::spawn(move || serve(&listener, &rx, &writer_stop));
        Ok(Loopback {
            stop,
            threads: vec![capture, writer],
            input: SystemAudioInput {
                port,
                sample_rate,
                channels,
            },
        })
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

/// Espera la conexión de ffmpeg y le escribe las muestras. Descarta lo capturado antes de
/// conectarse para que el audio quede alineado con el video.
fn serve(listener: &TcpListener, rx: &Receiver<Vec<f32>>, stop: &AtomicBool) {
    let started = Instant::now();
    let mut stream: Option<TcpStream> = None;
    while !stop.load(Ordering::SeqCst) {
        if stream.is_none() {
            match listener.accept() {
                Ok((s, _)) => {
                    while rx.try_recv().is_ok() {}
                    let _ = s.set_nodelay(true);
                    stream = Some(s);
                }
                Err(_) if started.elapsed() > CONNECT_TIMEOUT => return,
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
            continue;
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(samples) => {
                let bytes = to_le_bytes(&samples);
                let failed = stream
                    .as_mut()
                    .is_some_and(|s| s.write_all(&bytes).is_err());
                if failed {
                    return; // ffmpeg cerró la conexión: la grabación terminó.
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// PCM `f32le`: lo que declara el comando de ffmpeg (`-f f32le`).
pub fn to_le_bytes(samples: &[f32]) -> Vec<u8> {
    samples.iter().flat_map(|s| s.to_le_bytes()).collect()
}

#[cfg(windows)]
mod platform {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{SampleFormat, StreamConfig};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::Sender;
    use std::sync::Arc;
    use std::time::Duration;

    /// Captura la salida predeterminada (loopback WASAPI) y también reproduce silencio:
    /// sin algo sonando, WASAPI no entrega paquetes y el audio se desfasaría del video.
    pub fn capture(
        tx: Sender<Vec<f32>>,
        fmt_tx: Sender<Result<(u32, u16), String>>,
        stop: Arc<AtomicBool>,
    ) {
        let host = cpal::default_host();
        let Some(device) = host.default_output_device() else {
            let _ = fmt_tx.send(Err("no hay un dispositivo de salida de audio".into()));
            return;
        };
        let supported = match device.default_output_config() {
            Ok(c) => c,
            Err(e) => {
                let _ = fmt_tx.send(Err(format!("no se pudo leer el formato de audio: {e}")));
                return;
            }
        };
        let format = supported.sample_format();
        let config: StreamConfig = supported.config();
        let err_fn = |e| eprintln!("ceibo: error de audio del sistema: {e}");
        let input = match format {
            SampleFormat::F32 => device.build_input_stream(
                &config,
                move |data: &[f32], _| {
                    let _ = tx.send(data.to_vec());
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_input_stream(
                &config,
                move |data: &[i16], _| {
                    let _ = tx.send(data.iter().map(|s| f32::from(*s) / 32768.0).collect());
                },
                err_fn,
                None,
            ),
            other => {
                let _ = fmt_tx.send(Err(format!("formato de audio no soportado: {other:?}")));
                return;
            }
        };
        let input = match input {
            Ok(s) => s,
            Err(e) => {
                let _ = fmt_tx.send(Err(format!(
                    "no se pudo capturar el audio del sistema: {e}"
                )));
                return;
            }
        };
        // Silencio de salida para mantener vivo el loopback; si falla, se sigue sin él.
        let silence = match format {
            SampleFormat::F32 => device.build_output_stream(
                &config,
                |data: &mut [f32], _| data.fill(0.0),
                |_| {},
                None,
            ),
            _ => device.build_output_stream(
                &config,
                |data: &mut [i16], _| data.fill(0),
                |_| {},
                None,
            ),
        };
        if let Err(e) = input.play() {
            let _ = fmt_tx.send(Err(format!("no se pudo iniciar el audio del sistema: {e}")));
            return;
        }
        if let Ok(s) = &silence {
            let _ = s.play();
        }
        let _ = fmt_tx.send(Ok((config.sample_rate.0, config.channels)));
        while !stop.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

#[cfg(not(windows))]
mod platform {
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::Sender;
    use std::sync::Arc;

    pub fn capture(
        _tx: Sender<Vec<f32>>,
        fmt_tx: Sender<Result<(u32, u16), String>>,
        _stop: Arc<AtomicBool>,
    ) {
        let _ = fmt_tx.send(Err(
            "el audio del sistema por loopback es solo de Windows".into()
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn samples_are_little_endian_f32() {
        assert_eq!(to_le_bytes(&[1.0, -0.5]), [0, 0, 128, 63, 0, 0, 0, 191]);
    }

    #[cfg(not(windows))]
    #[test]
    fn start_reports_an_error_outside_windows() {
        let e = Loopback::start().err().expect("error");
        assert!(e.contains("solo de Windows"), "{e}");
    }

    #[test]
    fn serve_streams_samples_after_connect_and_drops_the_backlog() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        listener.set_nonblocking(true).expect("nb");
        let port = listener.local_addr().expect("addr").port();
        let (tx, rx) = mpsc::channel::<Vec<f32>>();
        let stop = Arc::new(AtomicBool::new(false));
        tx.send(vec![9.0]).expect("backlog");
        let s2 = Arc::clone(&stop);
        let t = std::thread::spawn(move || serve(&listener, &rx, &s2));
        let mut conn = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        std::thread::sleep(Duration::from_millis(150));
        tx.send(vec![1.0]).expect("send");
        let mut buf = [0u8; 4];
        conn.set_read_timeout(Some(Duration::from_secs(3)))
            .expect("rt");
        conn.read_exact(&mut buf).expect("read");
        assert_eq!(buf, 1.0f32.to_le_bytes());
        stop.store(true, Ordering::SeqCst);
        t.join().expect("join");
    }
}
