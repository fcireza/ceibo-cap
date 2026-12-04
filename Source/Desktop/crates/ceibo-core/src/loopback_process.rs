//! Loopback de proceso de WASAPI por COM (experimental, nunca probado en un Windows real; solo
//! verificado con `cargo check --target x86_64-pc-windows-msvc`). La versión mínima de Windows no
//! está confirmada (20348 según el ejemplo de Microsoft, 2004 según notas anteriores): un fallo de
//! activación hace volver al loopback de todo el sistema.
//!
//! Excepción deliberada y local a la política del workspace (`unsafe_code = "forbid"`): COM no se
//! puede usar sin `unsafe` y cpal 0.15 no expone el loopback de proceso. ceibo-core baja la regla a
//! "deny" y solo este archivo la permite; la prueba `tests/policy.rs` falla si `unsafe` aparece en
//! otro archivo. Cualquier otro uso de `unsafe` debe pedirse aparte.
#![allow(unsafe_code)]

use crate::loopback::{
    pcm16_le_to_f32, process_loopback_params, silence_frames_to_pad, ACTIVATION_TIMEOUT,
    PROCESS_CAPTURE_FORMAT,
};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::{imp, IUnknown, IUnknown_Vtbl, Interface, GUID, HRESULT, PROPVARIANT};
use windows::Win32::Foundation::{CloseHandle, E_NOINTERFACE, HANDLE, S_OK, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::{
    ActivateAudioInterfaceAsync, IActivateAudioInterfaceAsyncOperation,
    IActivateAudioInterfaceCompletionHandler, IActivateAudioInterfaceCompletionHandler_Vtbl,
    IAudioCaptureClient, IAudioClient, AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_LOOPBACK, VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVEFORMATEX,
    WAVE_FORMAT_PCM,
};
use windows::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, IAgileObject, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject};

// Mismo diseño que `process_loopback_params` (probado en todos los sistemas).
const _: () = assert!(
    std::mem::size_of::<windows::Win32::Media::Audio::AUDIOCLIENT_ACTIVATION_PARAMS>() == 12
);

/// Sin paquetes por más de esto (la app no suena), se rellena con silencio.
const GAP: Duration = Duration::from_millis(100);
const VT_BLOB: u16 = 65;

/// Cualquier fallo antes de empezar se informa por `fmt_tx` y quien llama vuelve al loopback
/// de todo el sistema.
pub fn capture(
    pid: u32,
    tx: Sender<Vec<f32>>,
    fmt_tx: Sender<Result<(u32, u16), String>>,
    stop: Arc<AtomicBool>,
) {
    // SAFETY: inicializa COM (MTA) en este hilo propio de captura; se cierra abajo solo si
    // tuvo éxito, después de soltar todos los objetos COM creados en `open`/`pump`.
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    match open(pid) {
        Ok((client, capture)) => {
            let f = PROCESS_CAPTURE_FORMAT;
            let _ = fmt_tx.send(Ok((f.sample_rate, f.channels)));
            pump(&capture, &tx, &stop);
            // SAFETY: `client` es un IAudioClient válido e iniciado de este hilo.
            let _ = unsafe { client.Stop() };
        }
        Err(e) => {
            let _ = fmt_tx.send(Err(e));
        }
    }
    if com.is_ok() {
        // SAFETY: equilibra el `CoInitializeEx` exitoso; los objetos COM ya se soltaron.
        unsafe { CoUninitialize() };
    }
}

/// Objeto COM mínimo para `ActivateAudioInterfaceAsync`: avisa con un evento. Es ágil
/// (`IAgileObject`), lo que la API exige. Hecho a mano para no sumar `windows-implement`.
#[repr(C)]
struct Handler {
    vtbl: *const IActivateAudioInterfaceCompletionHandler_Vtbl,
    refs: AtomicU32,
    event: HANDLE,
}

static VTBL: IActivateAudioInterfaceCompletionHandler_Vtbl =
    IActivateAudioInterfaceCompletionHandler_Vtbl {
        base__: IUnknown_Vtbl {
            QueryInterface: query_interface,
            AddRef: add_ref,
            Release: release,
        },
        ActivateCompleted: activate_completed,
    };

// SAFETY (las cuatro funciones del vtable): COM solo las llama con `this` = el puntero de un
// `Handler` creado con `Box::into_raw` en `open`, vivo mientras `refs` > 0; `iid` y `out`
// vienen del que llama (se comprueba que no sean nulos).
unsafe extern "system" fn query_interface(
    this: *mut c_void,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    if out.is_null() || iid.is_null() {
        return E_NOINTERFACE;
    }
    // SAFETY: ver arriba; `iid` no es nulo.
    let iid = unsafe { *iid };
    if iid == IUnknown::IID
        || iid == IAgileObject::IID
        || iid == IActivateAudioInterfaceCompletionHandler::IID
    {
        // SAFETY: `this` es un Handler vivo; `out` no es nulo.
        unsafe {
            add_ref(this);
            *out = this;
        }
        S_OK
    } else {
        // SAFETY: `out` no es nulo.
        unsafe { *out = std::ptr::null_mut() };
        E_NOINTERFACE
    }
}

unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    // SAFETY: `this` es un Handler vivo (ver arriba).
    let h = unsafe { &*(this as *const Handler) };
    h.refs.fetch_add(1, Ordering::SeqCst) + 1
}

unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    // SAFETY: `this` es un Handler vivo (ver arriba).
    let left = unsafe { &*(this as *const Handler) }
        .refs
        .fetch_sub(1, Ordering::SeqCst)
        - 1;
    if left == 0 {
        // SAFETY: última referencia: nadie más usa el Box; se libera una sola vez y con él
        // se cierra el evento (así un aviso tardío nunca usa un evento cerrado).
        let h = unsafe { Box::from_raw(this as *mut Handler) };
        // SAFETY: `event` lo creó `CreateEventW` en `open` y solo se cierra aquí.
        let _ = unsafe { CloseHandle(h.event) };
    }
    left
}

unsafe extern "system" fn activate_completed(this: *mut c_void, _op: *mut c_void) -> HRESULT {
    // SAFETY: `this` es un Handler vivo cuyo evento sigue abierto (se cierra en `release`).
    let _ = unsafe { SetEvent((*(this as *const Handler)).event) };
    S_OK
}

fn err(what: &str, e: windows::core::Error) -> String {
    format!("{what}: {e}")
}

/// Activa el cliente de audio del loopback de proceso y lo inicia. Requiere COM iniciado
/// en el hilo (lo hace `capture`).
fn open(pid: u32) -> Result<(IAudioClient, IAudioCaptureClient), String> {
    // SAFETY: evento anónimo de reinicio automático; su dueño pasa a ser el Handler.
    let event = unsafe { CreateEventW(None, false, false, None) }.map_err(|e| err("evento", e))?;
    let raw_handler = Box::into_raw(Box::new(Handler {
        vtbl: &VTBL,
        refs: AtomicU32::new(1),
        event,
    }));
    // SAFETY: `raw_handler` es un objeto COM válido (vtable estático, primer campo) con
    // una referencia que pasa a ser de `handler`; al soltarlo se llama `release`.
    let handler: IActivateAudioInterfaceCompletionHandler =
        unsafe { Interface::from_raw(raw_handler as *mut c_void) };
    let mut params = process_loopback_params(pid);
    // SAFETY: PROPVARIANT es POD; todo en cero es VT_EMPTY válido.
    let mut raw: imp::PROPVARIANT = unsafe { std::mem::zeroed() };
    raw.Anonymous.Anonymous.vt = VT_BLOB;
    raw.Anonymous.Anonymous.Anonymous.blob = imp::BLOB {
        cbSize: params.len() as u32,
        pBlobData: params.as_mut_ptr(),
    };
    // `PROPVARIANT` es `repr(transparent)` sobre `imp::PROPVARIANT`; nunca se suelta (el blob
    // vive en la pila, `PropVariantClear` no debe liberarlo).
    let pv = &raw as *const imp::PROPVARIANT as *const PROPVARIANT;
    // SAFETY: `pv` y `params` siguen vivos durante la llamada (la API copia los parámetros
    // antes de volver); `handler` es un objeto COM ágil válido.
    let op: IActivateAudioInterfaceAsyncOperation = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(pv),
            &handler,
        )
    }
    .map_err(|e| err("no soportado en este Windows", e))?;
    // SAFETY: `event` sigue abierto: `handler` conserva su referencia hasta el final.
    if unsafe { WaitForSingleObject(event, ACTIVATION_TIMEOUT.as_millis() as u32) } != WAIT_OBJECT_0
    {
        return Err("la activación no respondió".into());
    }
    let mut hr = S_OK;
    let mut unk: Option<IUnknown> = None;
    // SAFETY: la operación terminó (evento señalado); punteros de salida válidos.
    unsafe { op.GetActivateResult(&mut hr, &mut unk) }.map_err(|e| err("activación", e))?;
    hr.ok().map_err(|e| err("activación rechazada", e))?;
    let client: IAudioClient = unk
        .ok_or("activación sin cliente de audio")?
        .cast()
        .map_err(|e| err("cliente de audio", e))?;
    let f = PROCESS_CAPTURE_FORMAT;
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: f.channels,
        nSamplesPerSec: f.sample_rate,
        nAvgBytesPerSec: f.avg_bytes_per_sec(),
        nBlockAlign: f.block_align(),
        wBitsPerSample: f.bits,
        cbSize: 0,
    };
    // SAFETY: `client` es válido; `format` vive durante la llamada. 200 ms de búfer (100 ns).
    unsafe {
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            2_000_000,
            0,
            &format,
            None,
        )
    }
    .map_err(|e| err("no se pudo iniciar el loopback de proceso", e))?;
    // SAFETY: `client` inicializado.
    let capture: IAudioCaptureClient =
        unsafe { client.GetService() }.map_err(|e| err("servicio de captura", e))?;
    // SAFETY: `client` inicializado.
    unsafe { client.Start() }.map_err(|e| err("inicio", e))?;
    Ok((client, capture))
}

/// Lee paquetes hasta `stop`; rellena con silencio cuando la app no suena.
fn pump(capture: &IAudioCaptureClient, tx: &Sender<Vec<f32>>, stop: &AtomicBool) {
    let f = PROCESS_CAPTURE_FORMAT;
    let block = usize::from(f.block_align());
    let channels = usize::from(f.channels);
    let started = Instant::now();
    let mut sent: u64 = 0;
    while !stop.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(10));
        let mut got = false;
        // SAFETY: `capture` es válido mientras el cliente está iniciado (este hilo).
        while let Ok(n) = unsafe { capture.GetNextPacketSize() } {
            if n == 0 {
                break;
            }
            let mut data: *mut u8 = std::ptr::null_mut();
            let mut frames = 0u32;
            let mut flags = 0u32;
            // SAFETY: punteros de salida válidos; el búfer se libera con `ReleaseBuffer`.
            if unsafe { capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None) }.is_err()
            {
                break;
            }
            let silent = flags & (AUDCLNT_BUFFERFLAGS_SILENT.0 as u32) != 0;
            let samples = if silent || data.is_null() {
                vec![0.0; frames as usize * channels]
            } else {
                // SAFETY: WASAPI entrega `frames` cuadros de `block` bytes en el formato
                // pedido; el puntero es válido hasta `ReleaseBuffer`, y se copia antes.
                let bytes = unsafe { std::slice::from_raw_parts(data, frames as usize * block) };
                pcm16_le_to_f32(bytes)
            };
            // SAFETY: libera el búfer obtenido arriba con la misma cantidad de cuadros.
            let _ = unsafe { capture.ReleaseBuffer(frames) };
            sent += u64::from(frames);
            got = true;
            let _ = tx.send(samples);
        }
        if !got {
            let pad = silence_frames_to_pad(started.elapsed(), f.sample_rate, sent, GAP);
            if pad > 0 {
                sent += pad;
                let _ = tx.send(vec![0.0; pad as usize * channels]);
            }
        }
    }
}
