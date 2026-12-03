//! Windows Graphics Capture de una ventana (experimental, nunca probado en un Windows real; solo
//! verificado con `cargo check --target x86_64-pc-windows-msvc`). Necesita Windows 10 1803
//! (build 17134) o posterior: sin la API (`is_supported` falso) o con cualquier fallo antes del
//! primer cuadro, quien llama vuelve a gdigrab.
//!
//! Segunda excepción deliberada y local a la política del workspace (`unsafe_code = "forbid"`):
//! WinRT y D3D11 no se pueden usar sin `unsafe`. ceibo-core baja la regla a "deny" y solo este
//! archivo y `loopback_process.rs` la permiten; `tests/policy.rs` falla si `unsafe` aparece en
//! otro archivo. Las decisiones puras (tamaños, ritmo, argumentos de ffmpeg, servidor TCP) están
//! en `wgc_logic.rs`, sin `unsafe`.
//!
//! Diseño: el hilo de captura crea el `GraphicsCaptureItem` del HWND
//! (`IGraphicsCaptureItemInterop::CreateForWindow`), un `Direct3D11CaptureFramePool` libre de
//! hilos y una sesión; en lugar de un manejador `FrameArrived` (que pediría `windows-implement`,
//! un crate nuevo) sondea `TryGetNextFrame` cada pocos milisegundos. Cada cuadro se copia a una
//! textura de preparación y se lee a memoria; `FrameSlot::push` lo recorta/rellena al tamaño fijo.
#![allow(unsafe_code)]

use crate::wgc_logic::{valid_region, FormatSender, FrameSlot, SETUP_TIMEOUT};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::core::{IInspectable, Interface};
use windows::Graphics::Capture::{
    Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Resource, ID3D11Texture2D,
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAPPED_SUBRESOURCE,
    D3D11_MAP_READ, D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING,
};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
use windows::Win32::System::WinRT::Direct3D11::{
    CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess,
};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindow};

/// Cada cuánto se sondea la cola de cuadros.
const POLL: Duration = Duration::from_millis(4);

/// `true` si este Windows tiene Windows Graphics Capture.
pub fn is_supported() -> bool {
    GraphicsCaptureSession::IsSupported().unwrap_or(false)
}

fn err(what: &str, e: windows::core::Error) -> String {
    format!("{what}: {e}")
}

/// Hilo de captura: cualquier fallo antes del primer cuadro se informa por `fmt_tx` (quien llama
/// vuelve a gdigrab); después, entrega cuadros a `slot` hasta `stop` o hasta que la ventana
/// desaparece (el último cuadro se sigue repitiendo hasta que la grabación se detenga).
pub fn capture(hwnd: isize, slot: &FrameSlot, fmt_tx: &FormatSender, stop: &AtomicBool) {
    // SAFETY: inicializa COM (MTA) en este hilo propio; se cierra abajo solo si tuvo éxito,
    // después de soltar todos los objetos COM/WinRT creados en `run`.
    let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if let Err(e) = run(hwnd, slot, fmt_tx, stop) {
        // Si ya se informó el formato, el receptor ignora este segundo mensaje.
        let _ = fmt_tx.send(Err(e));
    }
    if com.is_ok() {
        // SAFETY: equilibra el `CoInitializeEx` exitoso; los objetos ya se soltaron.
        unsafe { CoUninitialize() };
    }
}

struct Gpu {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    winrt_device: IDirect3DDevice,
}

fn create_gpu() -> Result<Gpu, String> {
    let mut device: Option<ID3D11Device> = None;
    let mut context: Option<ID3D11DeviceContext> = None;
    // SAFETY: punteros de salida válidos; sin adaptador ni módulo de software (hardware).
    unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            None,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
    }
    .map_err(|e| err("dispositivo D3D11", e))?;
    let device = device.ok_or("D3D11 sin dispositivo")?;
    let context = context.ok_or("D3D11 sin contexto")?;
    let dxgi: IDXGIDevice = device.cast().map_err(|e| err("dispositivo DXGI", e))?;
    // SAFETY: `dxgi` es un IDXGIDevice válido que vive durante la llamada.
    let inspectable: IInspectable = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi) }
        .map_err(|e| err("dispositivo WinRT", e))?;
    let winrt_device: IDirect3DDevice = inspectable
        .cast()
        .map_err(|e| err("dispositivo WinRT", e))?;
    Ok(Gpu {
        device,
        context,
        winrt_device,
    })
}

fn run(
    hwnd: isize,
    slot: &FrameSlot,
    fmt_tx: &FormatSender,
    stop: &AtomicBool,
) -> Result<(), String> {
    let window = HWND(hwnd);
    // SAFETY: consultas sin efectos sobre un HWND cualquiera (inválido devuelve falso).
    if !unsafe { IsWindow(window) }.as_bool() {
        return Err("la ventana ya no existe".into());
    }
    // SAFETY: igual que arriba.
    if unsafe { IsIconic(window) }.as_bool() {
        return Err("la ventana está minimizada".into());
    }
    let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
        .map_err(|e| err("WGC no disponible", e))?;
    // SAFETY: `window` es un HWND; la API valida que sea una ventana capturable.
    let item: GraphicsCaptureItem = unsafe { interop.CreateForWindow(window) }
        .map_err(|e| err("no se pudo capturar la ventana", e))?;
    let size = item.Size().map_err(|e| err("tamaño de la ventana", e))?;
    let (w, h) = (size.Width.max(0) as u32, size.Height.max(0) as u32);
    let out = slot.init(w, h)?;
    let gpu = create_gpu()?;
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
        &gpu.winrt_device,
        DirectXPixelFormat::B8G8R8A8UIntNormalized,
        2,
        SizeInt32 {
            Width: size.Width,
            Height: size.Height,
        },
    )
    .map_err(|e| err("cola de cuadros", e))?;
    let session = pool
        .CreateCaptureSession(&item)
        .map_err(|e| err("sesión de captura", e))?;
    let _ = session.SetIsCursorCaptureEnabled(true);
    session
        .StartCapture()
        .map_err(|e| err("inicio de la captura", e))?;
    let mut staging: Option<ID3D11Texture2D> = None;
    let mut reported = false;
    let started = Instant::now();
    while !stop.load(Ordering::SeqCst) {
        // SAFETY: consulta sin efectos.
        if !unsafe { IsWindow(window) }.as_bool() {
            eprintln!("ceibo: la ventana capturada se cerró; se repite el último cuadro.");
            break;
        }
        match pool.TryGetNextFrame() {
            Ok(frame) => {
                let content = frame.ContentSize().unwrap_or(size);
                let content = (content.Width.max(0) as u32, content.Height.max(0) as u32);
                match read_frame(&gpu, &frame, &mut staging) {
                    Ok((bytes, stride, tex)) => {
                        let (vw, vh) = valid_region(content, tex);
                        slot.push(&bytes, stride, vw, vh);
                        if !reported {
                            reported = true;
                            let _ = fmt_tx.send(Ok(out));
                        }
                    }
                    Err(e) if !reported => {
                        let _ = frame.Close();
                        close(&session, &pool);
                        return Err(e);
                    }
                    Err(_) => {}
                }
                let _ = frame.Close();
            }
            Err(_) => {
                if !reported && started.elapsed() > SETUP_TIMEOUT {
                    close(&session, &pool);
                    return Err("la ventana no entregó cuadros".into());
                }
                std::thread::sleep(POLL);
            }
        }
    }
    close(&session, &pool);
    Ok(())
}

fn close(session: &GraphicsCaptureSession, pool: &Direct3D11CaptureFramePool) {
    let _ = session.Close();
    let _ = pool.Close();
}

/// Bytes con relleno de fila, bytes por fila y (ancho, alto) de la textura.
type RawFrame = (Vec<u8>, usize, (u32, u32));

/// Copia el cuadro a memoria: (bytes con relleno de fila, bytes por fila, ancho y alto de la textura).
fn read_frame(
    gpu: &Gpu,
    frame: &windows::Graphics::Capture::Direct3D11CaptureFrame,
    staging: &mut Option<ID3D11Texture2D>,
) -> Result<RawFrame, String> {
    let surface = frame.Surface().map_err(|e| err("superficie", e))?;
    let access: IDirect3DDxgiInterfaceAccess = surface.cast().map_err(|e| err("acceso DXGI", e))?;
    // SAFETY: `access` es válido; se pide la textura D3D11 que respalda la superficie.
    let texture: ID3D11Texture2D =
        unsafe { access.GetInterface() }.map_err(|e| err("textura del cuadro", e))?;
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    // SAFETY: `desc` es un puntero de salida válido.
    unsafe { texture.GetDesc(&mut desc) };
    let stage = match staging {
        Some(t) => t.clone(),
        None => {
            let mut d = desc;
            d.Usage = D3D11_USAGE_STAGING;
            d.BindFlags = 0;
            d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            d.MiscFlags = 0;
            let mut tex: Option<ID3D11Texture2D> = None;
            // SAFETY: `d` describe una textura de preparación legible por la CPU; salida válida.
            unsafe { gpu.device.CreateTexture2D(&d, None, Some(&mut tex)) }
                .map_err(|e| err("textura de preparación", e))?;
            let tex = tex.ok_or("sin textura de preparación")?;
            *staging = Some(tex.clone());
            tex
        }
    };
    let src: ID3D11Resource = texture.cast().map_err(|e| err("recurso", e))?;
    let dst: ID3D11Resource = stage.cast().map_err(|e| err("recurso", e))?;
    // SAFETY: ambos recursos son texturas del mismo dispositivo, mismo tamaño y formato.
    unsafe { gpu.context.CopyResource(&dst, &src) };
    let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
    // SAFETY: `dst` es de preparación con acceso de lectura; salida válida.
    unsafe {
        gpu.context
            .Map(&dst, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
    }
    .map_err(|e| err("lectura de la textura", e))?;
    let stride = mapped.RowPitch as usize;
    let len = stride * desc.Height as usize;
    // SAFETY: tras `Map`, `pData` apunta a `RowPitch * Height` bytes válidos hasta `Unmap`; se
    // copian antes de soltarlo.
    let bytes = unsafe { std::slice::from_raw_parts(mapped.pData as *const u8, len) }.to_vec();
    // SAFETY: equilibra el `Map` de arriba.
    unsafe { gpu.context.Unmap(&dst, 0) };
    Ok((bytes, stride, (desc.Width, desc.Height)))
}
