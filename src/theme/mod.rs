//! Design tokens (shadcn/ui "zinc"), fonts, icons and the bismuth shimmer accent.

pub mod app_icon;
pub mod fonts;
pub mod icon_names;
pub mod icons;

use eframe::egui::{self, Color32, CornerRadius, Id, Pos2, Rect, Stroke, Vec2};

/// Corner radius for controls.
pub const RADIUS: u8 = 8;
/// Corner radius for cards and dialogs.
pub const CARD_RADIUS: u8 = 12;
/// Default animation duration in seconds (ease-out).
pub const ANIM: f32 = 0.15;
/// Base spacing unit (4-px grid).
pub const GRID: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub mode: Mode,
    pub bg: Color32,
    pub card: Color32,
    pub popover: Color32,
    pub muted: Color32,
    pub border: Color32,
    pub input: Color32,
    pub fg: Color32,
    pub muted_fg: Color32,
    pub ring: Color32,
    pub primary: Color32,
    pub primary_fg: Color32,
    pub secondary: Color32,
    pub accent: Color32,
    pub destructive: Color32,
    pub destructive_fg: Color32,
    pub success: Color32,
    pub overlay: Color32,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

impl Theme {
    pub const DARK: Theme = Theme {
        mode: Mode::Dark,
        bg: hex(0x09090B),
        card: hex(0x0F0F12),
        popover: hex(0x0F0F12),
        muted: hex(0x18181B),
        border: hex(0x27272A),
        input: hex(0x27272A),
        fg: hex(0xFAFAFA),
        muted_fg: hex(0xA1A1AA),
        ring: hex(0xD4D4D8),
        primary: hex(0xFAFAFA),
        primary_fg: hex(0x18181B),
        secondary: hex(0x27272A),
        accent: hex(0x27272A),
        destructive: hex(0xEF4444),
        destructive_fg: hex(0xFAFAFA),
        success: hex(0x22C55E),
        overlay: Color32::from_black_alpha(200),
    };

    pub const LIGHT: Theme = Theme {
        mode: Mode::Light,
        bg: hex(0xFFFFFF),
        card: hex(0xFFFFFF),
        popover: hex(0xFFFFFF),
        muted: hex(0xF4F4F5),
        border: hex(0xE4E4E7),
        input: hex(0xE4E4E7),
        fg: hex(0x09090B),
        muted_fg: hex(0x71717A),
        ring: hex(0xA1A1AA),
        primary: hex(0x18181B),
        primary_fg: hex(0xFAFAFA),
        secondary: hex(0xF4F4F5),
        accent: hex(0xF4F4F5),
        destructive: hex(0xEF4444),
        destructive_fg: hex(0xFAFAFA),
        success: hex(0x16A34A),
        overlay: Color32::from_black_alpha(130),
    };

    pub fn is_dark(&self) -> bool {
        self.mode == Mode::Dark
    }

    /// All tokens with their names (for the gallery).
    pub fn tokens(&self) -> [(&'static str, Color32); 14] {
        [
            ("background", self.bg),
            ("card", self.card),
            ("popover", self.popover),
            ("muted", self.muted),
            ("border", self.border),
            ("input", self.input),
            ("foreground", self.fg),
            ("muted-foreground", self.muted_fg),
            ("ring", self.ring),
            ("primary", self.primary),
            ("primary-foreground", self.primary_fg),
            ("secondary", self.secondary),
            ("destructive", self.destructive),
            ("success", self.success),
        ]
    }
}

fn theme_id() -> Id {
    Id::unique("bismuth.theme")
}

/// The active theme.
pub fn current(ctx: &egui::Context) -> Theme {
    ctx.data(|d| d.get_temp(theme_id())).unwrap_or(Theme::DARK)
}

/// Install a theme: stores the tokens and maps them onto egui's style.
pub fn apply(ctx: &egui::Context, theme: Theme) {
    ctx.data_mut(|d| d.insert_temp(theme_id(), theme));
    let egui_theme = if theme.is_dark() { egui::Theme::Dark } else { egui::Theme::Light };
    ctx.set_theme(egui_theme);
    ctx.style_mut_of(egui_theme, |style| {
        let v = &mut style.visuals;
        v.dark_mode = theme.is_dark();
        v.override_text_color = Some(theme.fg);
        v.panel_fill = theme.bg;
        v.window_fill = theme.popover;
        v.window_stroke = Stroke::new(1.0, theme.border);
        v.window_corner_radius = CornerRadius::same(CARD_RADIUS);
        v.menu_corner_radius = CornerRadius::same(RADIUS);
        v.window_shadow = egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(40) };
        v.popup_shadow = egui::Shadow { offset: [0, 2], blur: 8, spread: 0, color: Color32::from_black_alpha(30) };
        v.extreme_bg_color = theme.bg;
        v.faint_bg_color = theme.muted;
        v.hyperlink_color = theme.fg;
        v.selection.bg_fill = theme.ring.gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0, theme.fg);
        v.text_cursor.stroke = Stroke::new(1.5, theme.fg);
        v.error_fg_color = theme.destructive;
        v.warn_fg_color = hex(0xF59E0B);
        let radius = CornerRadius::same(RADIUS);
        for (w, fill, stroke) in [
            (&mut v.widgets.noninteractive, theme.bg, theme.border),
            (&mut v.widgets.inactive, theme.muted, theme.border),
            (&mut v.widgets.hovered, theme.accent, theme.ring),
            (&mut v.widgets.active, theme.accent, theme.ring),
            (&mut v.widgets.open, theme.accent, theme.border),
        ] {
            w.bg_fill = fill;
            w.weak_bg_fill = fill;
            w.bg_stroke = Stroke::new(1.0, stroke);
            w.fg_stroke = Stroke::new(1.0, theme.fg);
            w.corner_radius = radius;
            w.expansion = 0.0;
        }
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, theme.fg);

        let s = &mut style.spacing;
        s.item_spacing = Vec2::new(2.0 * GRID, 2.0 * GRID);
        s.button_padding = Vec2::new(4.0 * GRID, 2.0 * GRID);
        s.interact_size.y = 9.0 * GRID;
        s.window_margin = egui::Margin::same(24);
        s.menu_margin = egui::Margin::same(4);
        s.scroll = egui::style::ScrollStyle::thin();
        s.scroll.bar_width = 6.0;
        style.animation_time = ANIM;
        style.text_styles = fonts::text_styles();
    });
    ctx.request_repaint();
}

pub fn toggle(ctx: &egui::Context) {
    let t = current(ctx);
    apply(ctx, if t.is_dark() { Theme::LIGHT } else { Theme::DARK });
}

/// Linear color interpolation in sRGB (good enough for hover transitions).
pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()), m(a.a(), b.a()))
}

/// 150 ms ease-out bool animation.
/// Progress 0→1 (cubic ease-out) of a transition that starts whenever `value` changes.
/// The first value seen counts as settled, so nothing animates on startup.
/// `delay` and `duration` are in seconds; keeps repainting while running.
pub fn transition(ctx: &egui::Context, id: Id, value: impl std::hash::Hash, delay: f32, duration: f32) -> f32 {
    use std::hash::{BuildHasher, BuildHasherDefault};
    let h = BuildHasherDefault::<std::collections::hash_map::DefaultHasher>::default().hash_one(value);
    let now = ctx.input(|i| i.time);
    let start = ctx.data_mut(|d| {
        let e = d.get_temp_mut_or_insert_with(id, || (h, f64::NEG_INFINITY));
        if e.0 != h {
            *e = (h, now);
        }
        e.1
    });
    let p = (((now - start) as f32 - delay) / duration).clamp(0.0, 1.0);
    if p < 1.0 {
        ctx.request_repaint();
    }
    egui::emath::easing::cubic_out(p)
}

pub fn anim(ctx: &egui::Context, id: Id, value: bool) -> f32 {
    ctx.animate_bool_with_time_and_easing(id, value, ANIM, egui::emath::easing::cubic_out)
}

// ── Bismuth shimmer ────────────────────────────────────────────────────────
// Bismuth crystals have an oxide layer that shows a subtle iridescent rainbow.
// This is the app's only color accent: logo and active selection.

const SHIMMER: [Color32; 5] = [
    hex(0x7DD3FC), // sky
    hex(0xA78BFA), // violet
    hex(0xF472B6), // pink
    hex(0xFBBF24), // gold
    hex(0x5EEAD4), // teal
];

/// Iridescent color at phase `p` (any real number, wraps around).
pub fn shimmer(p: f32) -> Color32 {
    let n = SHIMMER.len() as f32;
    let x = p.rem_euclid(1.0) * n;
    let i = x.floor() as usize % SHIMMER.len();
    lerp(SHIMMER[i], SHIMMER[(i + 1) % SHIMMER.len()], x.fract())
}

/// Points along a rounded rectangle outline (clockwise from top-left).
fn rounded_rect_path(rect: Rect, r: f32) -> Vec<Pos2> {
    let r = r.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let corners = [
        (Pos2::new(rect.right() - r, rect.top() + r), -90.0f32),
        (Pos2::new(rect.right() - r, rect.bottom() - r), 0.0),
        (Pos2::new(rect.left() + r, rect.bottom() - r), 90.0),
        (Pos2::new(rect.left() + r, rect.top() + r), 180.0),
    ];
    let mut pts = Vec::with_capacity(4 * 9 + 1);
    for (c, start) in corners {
        for s in 0..=8 {
            let a = (start + s as f32 * 90.0 / 8.0).to_radians();
            pts.push(c + Vec2::new(a.cos(), a.sin()) * r);
        }
    }
    pts.push(pts[0]);
    pts
}

/// Paint a slowly moving iridescent outline. Requests repaints only while `animate` is true.
pub fn shimmer_stroke(ui: &egui::Ui, rect: Rect, radius: f32, width: f32, opacity: f32, animate: bool) {
    let time = if animate { ui.input(|i| i.time) as f32 * 0.08 } else { 0.0 };
    let pts = rounded_rect_path(rect, radius);
    let total: f32 = pts.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>().max(1.0);
    let mut run = 0.0;
    let painter = ui.painter();
    for w in pts.windows(2) {
        let p = run / total + time;
        run += w[0].distance(w[1]);
        painter.line_segment([w[0], w[1]], Stroke::new(width, shimmer(p).gamma_multiply(opacity)));
    }
    if animate {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
}
