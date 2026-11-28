//! Ícono de la bandeja generado por código: el punto rojo de grabar.

pub const SIZE: u32 = 32;
const RED: [u8; 3] = [200, 38, 27];

/// RGBA de un círculo rojo con borde suavizado, centrado y de `size` × `size`.
pub fn dot_rgba(size: u32) -> Vec<u8> {
    let c = (size as f32 - 1.0) / 2.0;
    let r = size as f32 * 0.40;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            let a = (r - d + 0.5).clamp(0.0, 1.0);
            out.extend_from_slice(&[RED[0], RED[1], RED[2], (a * 255.0) as u8]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dot_has_expected_size_and_is_red_in_the_center_transparent_in_the_corner() {
        let px = dot_rgba(SIZE);
        assert_eq!(px.len(), (SIZE * SIZE * 4) as usize);
        let at = |x: u32, y: u32| &px[((y * SIZE + x) * 4) as usize..][..4];
        assert_eq!(at(16, 16), &[200, 38, 27, 255]);
        assert_eq!(at(0, 0)[3], 0);
    }
}
