//! Toasts (shadcn "sonner" style): bottom-right stack, auto-dismiss.

use super::paint_icon;
use crate::theme::{self, RADIUS, fonts, icons};
use eframe::egui::{self, Area, Frame, Id, Margin, Order, Sense, Stroke, Vec2};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone)]
struct Toast {
    id: u64,
    kind: ToastKind,
    title: String,
    description: String,
    created: f64,
    closing: Option<f64>,
}

const LIFETIME: f64 = 4.0;
const WIDTH: f32 = 356.0;

fn store_id() -> Id {
    Id::unique("bismuth.toasts")
}

/// Queue a toast.
pub fn toast(ctx: &egui::Context, kind: ToastKind, title: impl Into<String>, description: impl Into<String>) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| {
        let next: u64 = d.get_temp(store_id().with("next")).unwrap_or(0);
        d.insert_temp(store_id().with("next"), next + 1);
        let list = d.get_temp_mut_or_default::<Vec<Toast>>(store_id());
        list.push(Toast { id: next, kind, title: title.into(), description: description.into(), created: now, closing: None });
        if list.len() > 5 {
            list.remove(0);
        }
    });
    ctx.request_repaint();
}

/// Render all toasts. Call once per frame, after the rest of the UI.
pub fn show(ctx: &egui::Context) {
    let mut list: Vec<Toast> = ctx.data(|d| d.get_temp(store_id())).unwrap_or_default();
    if list.is_empty() {
        return;
    }
    let t = theme::current(ctx);
    let now = ctx.input(|i| i.time);
    let anim = theme::ANIM as f64;
    list.retain(|x| x.closing.is_none_or(|c| now - c < anim));
    for x in list.iter_mut() {
        if x.closing.is_none() && now - x.created > LIFETIME {
            x.closing = Some(now);
        }
    }
    let screen = ctx.content_rect();
    let mut y = screen.bottom() - 16.0;
    let mut next_wake = f64::INFINITY;
    for x in list.iter_mut().rev() {
        let fade_in = ((now - x.created) / anim).clamp(0.0, 1.0) as f32;
        let fade_out = x.closing.map_or(1.0, |c| 1.0 - ((now - c) / anim).clamp(0.0, 1.0) as f32);
        let k = egui::emath::easing::cubic_out(fade_in.min(fade_out));
        if k < 1.0 {
            next_wake = 0.0;
        } else {
            next_wake = next_wake.min(LIFETIME - (now - x.created));
        }
        let area = Area::new(store_id().with(x.id))
            .order(Order::Tooltip)
            .pivot(egui::Align2::RIGHT_BOTTOM)
            .fixed_pos(egui::pos2(screen.right() - 16.0 + (1.0 - k) * 24.0, y))
            .show(ctx, |ui| {
                ui.multiply_opacity(k);
                Frame::new()
                    .fill(t.popover)
                    .stroke(Stroke::new(1.0, t.border))
                    .corner_radius(RADIUS)
                    .inner_margin(Margin::same(16))
                    .shadow(ui.visuals().popup_shadow)
                    .show(ui, |ui| {
                        ui.set_width(WIDTH - 32.0);
                        ui.horizontal_top(|ui| {
                            let (icon, color) = match x.kind {
                                ToastKind::Info => (icons::INFO, t.fg),
                                ToastKind::Success => (icons::CIRCLE_CHECK, t.success),
                                ToastKind::Error => (icons::CIRCLE_ALERT, t.destructive),
                            };
                            super::icon(ui, icon, 16.0, color);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.set_width(WIDTH - 32.0 - 24.0 - 28.0);
                                super::text(ui, &x.title, 14.0, fonts::Weight::SemiBold, t.fg);
                                if !x.description.is_empty() {
                                    super::text(ui, &x.description, 13.0, fonts::Weight::Regular, t.muted_fg);
                                }
                            });
                            let (r, close) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
                            paint_icon(ui, r, icons::X, 14.0, if close.hovered() { t.fg } else { t.muted_fg });
                            if close.clicked() && x.closing.is_none() {
                                x.closing = Some(now);
                            }
                        });
                    });
            });
        y -= area.response.rect.height() + 8.0;
    }
    if next_wake.is_finite() {
        ctx.request_repaint_after(Duration::from_secs_f64(next_wake.clamp(0.0, LIFETIME).max(0.016)));
    }
    ctx.data_mut(|d| d.insert_temp(store_id(), list));
}
