//! The Bismuth app icon, rasterized procedurally so window icon and title bar match.
//! Motif: a bismuth hopper crystal seen from above – stepped, nested terraces
//! with the iridescent oxide shimmer, on a dark rounded tile.

use super::shimmer;

fn smooth(edge: f32, d: f32) -> f32 {
    (0.5 - d / edge).clamp(0.0, 1.0)
}

/// Signed distance to a rounded square with half-size `h` and corner radius `r`.
fn rounded_square(x: f32, y: f32, h: f32, r: f32) -> f32 {
    let qx = x.abs() - (h - r);
    let qy = y.abs() - (h - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// RGBA pixels (`size`x`size`, not premultiplied).
pub fn rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let px_unit = 24.0 / s; // grid units per pixel
    let aa = px_unit; // one pixel of anti-aliasing
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            // coordinates in the Lucide 24-unit grid, centered
            let x = (px as f32 + 0.5) * px_unit - 12.0;
            let y = (py as f32 + 0.5) * px_unit - 12.0;
            let tile = smooth(aa, rounded_square(x, y, 12.0, 5.0) + aa * 0.5);
            let mut c = [0x09 as f32, 0x09 as f32, 0x0B as f32];
            let mut mix = |col: [u8; 3], a: f32| {
                for i in 0..3 {
                    c[i] += (col[i] as f32 - c[i]) * a;
                }
            };
            // tile border
            mix([0x27, 0x27, 0x2A], smooth(aa, (rounded_square(x, y, 11.5, 4.5)).abs() - 0.5));
            // outer outline: shimmer
            let outer = smooth(aa, rounded_square(x, y, 7.0, 2.0).abs() - 1.0);
            if outer > 0.0 {
                let col = shimmer(y.atan2(x) / std::f32::consts::TAU + 0.6);
                mix([col.r(), col.g(), col.b()], outer);
            }
            // inner step + filled core: foreground
            mix([0xFA, 0xFA, 0xFA], smooth(aa, rounded_square(x, y, 3.5, 1.0).abs() - 1.0));
            mix([0xFA, 0xFA, 0xFA], smooth(aa, rounded_square(x, y, 0.8, 0.4)));
            out.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, (tile * 255.0) as u8]);
        }
    }
    out
}

pub fn icon_data(size: u32) -> eframe::egui::IconData {
    eframe::egui::IconData { rgba: rgba(size), width: size, height: size }
}

#[cfg(test)]
mod tests {
    #[test]
    fn corners_transparent_center_opaque() {
        let n = 64;
        let p = super::rgba(n);
        assert_eq!(p.len(), (n * n * 4) as usize);
        assert_eq!(p[3], 0); // top-left corner outside the rounded tile
        let c = ((n / 2 * n + n / 2) * 4) as usize;
        assert_eq!(p[c + 3], 255);
    }
}

#[cfg(test)]
#[test]
#[ignore]
fn export_png() {
    let n = 256;
    image::RgbaImage::from_raw(n, n, rgba(n)).unwrap().save("target/app_icon.png").unwrap();
}
