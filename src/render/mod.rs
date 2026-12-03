//! Key image renderer (resvg / tiny-skia).
//!
//! The exact same [`RgbImage`] is shown in the UI preview and sent to the device,
//! so what you see is what the deck shows.

use image::RgbImage;
use resvg::{tiny_skia, usvg};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};

/// Everything that determines how a key looks.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct KeyVisual {
    pub background: [u8; 3],
    pub foreground: [u8; 3],
    /// A Lucide glyph (one codepoint), or empty.
    pub icon: String,
    /// Path of a PNG drawn instead of the glyph (e.g. an app icon), or empty.
    pub image: String,
    /// Draw `image` over the whole key instead of in the icon area.
    pub fill: bool,
    pub title: String,
}

impl KeyVisual {
    /// Black, empty key (what an unassigned key shows on the device).
    pub fn blank() -> Self {
        Self {
            background: [0, 0, 0],
            foreground: [250, 250, 250],
            ..Default::default()
        }
    }

    pub fn hash64(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.hash(&mut h);
        h.finish()
    }
}

fn fontdb() -> Arc<usvg::fontdb::Database> {
    static DB: OnceLock<Arc<usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        for bytes in [
            &include_bytes!("../../assets/fonts/Inter-Regular.ttf")[..],
            &include_bytes!("../../assets/fonts/Inter-Medium.ttf")[..],
            &include_bytes!("../../assets/fonts/Inter-SemiBold.ttf")[..],
            &include_bytes!("../../assets/fonts/lucide.ttf")[..],
        ] {
            db.load_font_data(bytes.to_vec());
        }
        Arc::new(db)
    })
    .clone()
}

/// Family name of the embedded Lucide font as fontdb sees it.
fn icon_family() -> &'static str {
    static NAME: OnceLock<String> = OnceLock::new();
    NAME.get_or_init(|| {
        fontdb()
            .faces()
            .flat_map(|f| f.families.iter().map(|(n, _)| n.clone()))
            .find(|n| n.to_lowercase().contains("lucide"))
            .unwrap_or_else(|| "lucide".to_owned())
    })
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Font size so that a single-line title fits into ~64 of 72 units.
fn title_size(title: &str, max: f32) -> f32 {
    let n = title.chars().count().max(1) as f32;
    (64.0 / (n * 0.56)).clamp(7.0, max)
}

/// Build the SVG for a key on a 72×72 canvas.
pub fn key_svg(v: &KeyVisual) -> String {
    let fg = hex(v.foreground);
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="72" height="72" viewBox="0 0 72 72"><rect width="72" height="72" fill="{}"/>"#,
        hex(v.background)
    );
    let title = v.title.trim();
    let has_icon = !v.icon.is_empty() || (!v.image.is_empty() && !v.fill);
    if !v.icon.is_empty() {
        let (size, y) = if title.is_empty() {
            (36.0, 36.0)
        } else {
            (28.0, 29.0)
        };
        svg += &format!(
            r#"<text x="36" y="{y}" font-family="{}" font-size="{size}" fill="{fg}" text-anchor="middle" dominant-baseline="central">{}</text>"#,
            icon_family(),
            escape(&v.icon)
        );
    }
    if !title.is_empty() {
        let (size, y) = if has_icon {
            (title_size(title, 11.0), 60.0)
        } else {
            (title_size(title, 15.0), 36.0)
        };
        svg += &format!(
            r#"<text x="36" y="{y}" font-family="Inter" font-weight="500" font-size="{size:.1}" fill="{fg}" text-anchor="middle" dominant-baseline="central">{}</text>"#,
            escape(title)
        );
    }
    svg += "</svg>";
    svg
}

/// Render a key at `size`×`size` pixels (upright; the device layer rotates it).
pub fn render_key(v: &KeyVisual, size: u32) -> RgbImage {
    let opts = usvg::Options {
        fontdb: fontdb(),
        ..Default::default()
    };
    let mut img = RgbImage::from_pixel(size, size, image::Rgb(v.background));
    let Ok(tree) = usvg::Tree::from_str(&key_svg(v), &opts) else {
        log::warn!("invalid key svg");
        return img;
    };
    let Some(mut pixmap) = tiny_skia::Pixmap::new(size, size) else {
        return img;
    };
    let s = size as f32 / 72.0;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(s, s),
        &mut pixmap.as_mut(),
    );
    // Background is opaque, so premultiplied RGB equals straight RGB.
    for (dst, src) in img.pixels_mut().zip(pixmap.pixels()) {
        dst.0 = [src.red(), src.green(), src.blue()];
    }
    if !v.image.is_empty() {
        draw_image(&mut img, &v.image, !title_is_empty(v), v.fill);
        if v.fill && !title_is_empty(v) {
            // Title on top of full-key artwork: render the text layer again over it.
            let text_only = KeyVisual { image: String::new(), icon: String::new(), ..v.clone() };
            overlay_text(&mut img, &text_only, size);
        }
    }
    img
}

/// Draw only the title of `v` (transparent background) onto `img`.
fn overlay_text(img: &mut RgbImage, v: &KeyVisual, size: u32) {
    let svg = key_svg(v).replacen(&format!(r#"<rect width="72" height="72" fill="{}"/>"#, hex(v.background)), "", 1);
    let opts = usvg::Options { fontdb: fontdb(), ..Default::default() };
    let (Ok(tree), Some(mut pm)) = (usvg::Tree::from_str(&svg, &opts), tiny_skia::Pixmap::new(size, size)) else { return };
    let s = size as f32 / 72.0;
    resvg::render(&tree, tiny_skia::Transform::from_scale(s, s), &mut pm.as_mut());
    for (dst, src) in img.pixels_mut().zip(pm.pixels()) {
        let a = src.alpha() as u32;
        if a == 0 {
            continue;
        }
        let c = src.demultiply();
        for (i, v) in [c.red(), c.green(), c.blue()].into_iter().enumerate() {
            dst.0[i] = ((v as u32 * a + dst.0[i] as u32 * (255 - a)) / 255) as u8;
        }
    }
}

fn title_is_empty(v: &KeyVisual) -> bool {
    v.title.trim().is_empty()
}

/// Blend a picture into the icon area (same place and size as a glyph would take).
fn draw_image(img: &mut RgbImage, path: &str, with_title: bool, fill: bool) {
    let Ok(src) = image::open(path) else {
        log::warn!("cannot load key image {path}");
        return;
    };
    let size = img.width() as f32;
    let (box_size, center_y) = if fill {
        (size, 0.5 * size)
    } else if with_title {
        (0.50 * size, 29.0 / 72.0 * size)
    } else {
        (0.66 * size, 0.5 * size)
    };
    let src = src.to_rgba8();
    let scale = box_size / src.width().max(src.height()) as f32;
    let (w, h) = (
        ((src.width() as f32 * scale).round() as u32).max(1),
        ((src.height() as f32 * scale).round() as u32).max(1),
    );
    let src = image::imageops::resize(&src, w, h, image::imageops::FilterType::Lanczos3);
    let x0 = ((size - w as f32) / 2.0).round() as i64;
    let y0 = (center_y - h as f32 / 2.0).round() as i64;
    for (x, y, p) in src.enumerate_pixels() {
        let (dx, dy) = (x0 + x as i64, y0 + y as i64);
        if dx < 0 || dy < 0 || dx >= img.width() as i64 || dy >= img.height() as i64 {
            continue;
        }
        let a = p.0[3] as u32;
        let d = img.get_pixel_mut(dx as u32, dy as u32);
        for c in 0..3 {
            d.0[c] = ((p.0[c] as u32 * a + d.0[c] as u32 * (255 - a)) / 255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_is_black() {
        let img = render_key(&KeyVisual::blank(), 72);
        assert!(img.pixels().all(|p| p.0 == [0, 0, 0]));
    }

    #[test]
    fn renders_title_and_icon() {
        let v = KeyVisual {
            background: [9, 9, 11],
            foreground: [250, 250, 250],
            icon: crate::theme::icons::PLAY.to_owned(),
            title: "Play & <go>".into(),
            ..Default::default()
        };
        let img = render_key(&v, 72);
        assert_eq!(img.dimensions(), (72, 72));
        let bright = img.pixels().filter(|p| p.0[0] > 128).count();
        assert!(
            bright > 40,
            "expected visible glyphs, got {bright} bright pixels"
        );
        // Icon sits in the upper part, title in the lower part.
        let upper = img
            .enumerate_pixels()
            .filter(|(_, y, p)| *y < 44 && p.0[0] > 128)
            .count();
        let lower = img
            .enumerate_pixels()
            .filter(|(_, y, p)| *y >= 50 && p.0[0] > 128)
            .count();
        assert!(upper > 10 && lower > 10, "upper {upper}, lower {lower}");
    }

    #[test]
    fn scales_with_key_size() {
        let v = KeyVisual {
            title: "A".into(),
            ..KeyVisual::blank()
        };
        assert_eq!(render_key(&v, 96).dimensions(), (96, 96));
    }

    #[test]
    fn hash_changes_with_content() {
        let a = KeyVisual::blank();
        let b = KeyVisual {
            title: "x".into(),
            ..KeyVisual::blank()
        };
        assert_ne!(a.hash64(), b.hash64());
    }

    #[test]
    fn draws_png_images() {
        let path = std::env::temp_dir().join(format!("bismuth-img-{}.png", std::process::id()));
        image::RgbaImage::from_pixel(16, 16, image::Rgba([255, 0, 0, 255]))
            .save(&path)
            .unwrap();
        let v = KeyVisual {
            image: path.to_string_lossy().into_owned(),
            ..KeyVisual::blank()
        };
        let img = render_key(&v, 72);
        assert_eq!(img.get_pixel(36, 36).0, [255, 0, 0]);
        assert_eq!(img.get_pixel(1, 1).0, [0, 0, 0]);
        let _ = std::fs::remove_file(path);
    }
}
