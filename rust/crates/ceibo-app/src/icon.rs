//! Íconos de la bandeja: pétalos grises en reposo, a color con el punto rojo grabando.
//! Salen de `brand/` (`python3 brand/gen_assets.py`) y se copian a `icons/`.

use tauri::image::Image;

const IDLE: &[u8] = include_bytes!("../icons/tray-idle.png");
const RECORDING: &[u8] = include_bytes!("../icons/tray-recording.png");

/// Imagen de la bandeja para el estado dado; `None` si el PNG embebido no se pudo leer.
pub fn tray_image(recording: bool) -> Option<Image<'static>> {
    let bytes = if recording { RECORDING } else { IDLE };
    Image::from_bytes(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ancho y alto del encabezado IHDR de un PNG.
    fn png_size(bytes: &[u8]) -> (u32, u32) {
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "no es un PNG");
        let w = u32::from_be_bytes(bytes[16..20].try_into().expect("4 bytes"));
        let h = u32::from_be_bytes(bytes[20..24].try_into().expect("4 bytes"));
        (w, h)
    }

    #[test]
    fn tray_pngs_are_square_and_the_same_size() {
        let (iw, ih) = png_size(IDLE);
        let (rw, rh) = png_size(RECORDING);
        assert_eq!(iw, ih);
        assert_eq!((iw, ih), (rw, rh));
    }

    #[test]
    fn both_states_decode() {
        assert!(tray_image(false).is_some());
        assert!(tray_image(true).is_some());
    }
}
