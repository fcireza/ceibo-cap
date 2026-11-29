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

/// Punto naranja de «Actualizar a X» en el menú (círculo de 16 px con borde suave).
pub fn update_dot() -> Image<'static> {
    const SIZE: u32 = 16;
    let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    let c = (SIZE as f32 - 1.0) / 2.0;
    for y in 0..SIZE {
        for x in 0..SIZE {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            let alpha = (5.5 - d).clamp(0.0, 1.0);
            rgba.extend_from_slice(&[0xf0, 0x8a, 0x1c, (alpha * 255.0) as u8]);
        }
    }
    Image::new_owned(rgba, SIZE, SIZE)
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
    fn update_dot_is_an_orange_disc_with_transparent_corners() {
        let img = update_dot();
        let px = img.rgba();
        assert_eq!((img.width(), img.height()), (16, 16));
        let at = |x: usize, y: usize| &px[(y * 16 + x) * 4..(y * 16 + x) * 4 + 4];
        assert_eq!(at(8, 8), [0xf0, 0x8a, 0x1c, 255]);
        assert_eq!(at(0, 0)[3], 0);
    }

    #[test]
    fn both_states_decode() {
        assert!(tray_image(false).is_some());
        assert!(tray_image(true).is_some());
    }
}
