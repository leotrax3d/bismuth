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
    /// Live chart samples (0–100, newest last); empty = no chart.
    pub chart: Vec<u8>,
    /// The chart covers `span` keys; this key shows part number `tile`.
    pub tile: u8,
    pub span: u8,
    /// Press animation of the icon: rotation (degrees), size (percent, 0 = 100)
    /// and vertical offset (units of the 72-unit key).
    pub icon_angle: i16,
    pub icon_scale: u8,
    pub icon_dy: i8,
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

/// Samples drawn per key width.
const CHART_STEP: usize = 8;

/// A smooth area chart `span` keys wide; the viewBox picks out this key's part.
fn chart_svg(v: &KeyVisual) -> String {
    let span = v.span.max(1) as usize;
    let width = 72.0 * span as f32;
    let fg = hex(v.foreground);
    let want = CHART_STEP * span + 1;
    // A young history is padded with its oldest value, so the curve always spans all keys.
    let mut padded: Vec<u8> = Vec::with_capacity(want);
    if v.chart.len() < want {
        padded.resize(want - v.chart.len(), v.chart[0]);
    }
    padded.extend_from_slice(&v.chart[v.chart.len().saturating_sub(want)..]);
    let n = padded.len();
    let data = &padded[..];
    let (top, bottom) = (24.0, 66.0);
    let dx = width / (CHART_STEP * span) as f32;
    // Newest sample at the right edge.
    let pts: Vec<(f32, f32)> = data
        .iter()
        .enumerate()
        .map(|(i, &y)| (width - (n - 1 - i) as f32 * dx, bottom - y as f32 / 100.0 * (bottom - top)))
        .collect();
    let mut line = String::new();
    if let Some(&(x0, y0)) = pts.first() {
        line += &format!("M{x0:.1},{y0:.1}");
        // Catmull-Rom through the samples, as cubic Béziers.
        for i in 0..pts.len().saturating_sub(1) {
            let p0 = pts[i.saturating_sub(1)];
            let (p1, p2) = (pts[i], pts[i + 1]);
            let p3 = pts[(i + 2).min(pts.len() - 1)];
            let c1 = (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0);
            let c2 = (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0);
            line += &format!(
                " C{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}",
                c1.0,
                c1.1.clamp(top - 2.0, bottom),
                c2.0,
                c2.1.clamp(top - 2.0, bottom),
                p2.0,
                p2.1
            );
        }
    }
    let x_start = pts.first().map_or(width, |p| p.0);
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="72" height="72" viewBox="{} 0 72 72"><rect width="{width}" height="72" fill="{}"/>"#,
        72 * v.tile as usize,
        hex(v.background)
    );
    // Faint guides at 50 % and the baseline.
    let mid = (top + bottom) / 2.0;
    svg += &format!(
        r#"<path d="M0,{mid} H{width} M0,{bottom} H{width}" stroke="{fg}" stroke-opacity="0.08" stroke-width="1"/>"#
    );
    if !line.is_empty() {
        svg += &format!(
            r#"<path d="{line} L{width},{bottom} L{x_start},{bottom} Z" fill="{fg}" fill-opacity="0.16"/><path d="{line}" fill="none" stroke="{fg}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/>"#
        );
        if let Some(&(x, y)) = pts.last() {
            svg += &format!(r#"<circle cx="{:.1}" cy="{y:.1}" r="3" fill="{fg}"/>"#, x - 3.0);
        }
    }
    let title = v.title.trim();
    if !title.is_empty() {
        svg += &format!(
            r#"<text x="7" y="13" font-family="Inter" font-weight="600" font-size="{:.1}" fill="{fg}" dominant-baseline="central">{}</text>"#,
            title_size(title, 13.0).min(13.0),
            escape(title)
        );
    }
    svg += "</svg>";
    svg
}

/// Build the SVG for a key on a 72×72 canvas.
pub fn key_svg(v: &KeyVisual) -> String {
    if !v.chart.is_empty() {
        return chart_svg(v);
    }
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
        let scale = if v.icon_scale == 0 { 1.0 } else { v.icon_scale as f32 / 100.0 };
        let transform = if v.icon_angle != 0 || scale != 1.0 || v.icon_dy != 0 {
            format!(
                r#" transform="translate(36,{}) rotate({}) scale({scale}) translate(-36,-{y})""#,
                y + v.icon_dy as f32,
                v.icon_angle
            )
        } else {
            String::new()
        };
        svg += &format!(
            r#"<text x="36" y="{y}" font-family="{}" font-size="{size}" fill="{fg}" text-anchor="middle" dominant-baseline="central"{transform}>{}</text>"#,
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
    fn chart_spans_keys() {
        let v = KeyVisual {
            chart: (0..40).map(|i| (i * 5 % 100) as u8).collect(),
            span: 3,
            tile: 2,
            ..KeyVisual::blank()
        };
        let svg = key_svg(&v);
        assert!(svg.contains(r#"viewBox="144 0 72 72""#));
        let img = render_key(&v, 72);
        assert!(img.pixels().filter(|p| p.0[0] > 128).count() > 30);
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

#[cfg(test)]
mod preview {
    use super::*;

    /// Writes a 3-key chart strip to the temp folder (run with `--ignored`).
    #[test]
    #[ignore]
    fn chart_preview() {
        let data: Vec<u8> = (0..40).map(|i| (50.0 + 30.0 * (i as f32 * 0.45).sin() + 10.0 * (i as f32 * 1.3).cos()) as u8).collect();
        let mut strip = RgbImage::new(3 * 144 + 2 * 12, 144);
        for t in 0..3u8 {
            let v = KeyVisual { background: [24, 24, 27], chart: data.clone(), span: 3, tile: t, title: if t == 0 { "CPU 42%".into() } else { String::new() }, ..KeyVisual::blank() };
            image::imageops::overlay(&mut strip, &render_key(&v, 144), t as i64 * 156, 0);
        }
        strip.save(std::env::temp_dir().join("bismuth-chart.png")).unwrap();
    }
}
