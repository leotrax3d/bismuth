//! Component gallery (F12): every component in every variant.

use super::components::*;
use crate::i18n::{self, Lang, tr};
use crate::theme::{self, fonts, icons};
use eframe::egui::{self, Sense, Stroke, StrokeKind, Ui, Vec2};

pub struct GalleryState {
    text: String,
    search: String,
    password: String,
    select: usize,
    lang: usize,
    switch_a: bool,
    switch_b: bool,
    slider: f32,
    tab: usize,
    dialog_open: bool,
}

impl Default for GalleryState {
    fn default() -> Self {
        Self {
            text: String::new(),
            search: String::new(),
            password: "secret".into(),
            select: 0,
            lang: if i18n::lang() == Lang::De { 1 } else { 0 },
            switch_a: true,
            switch_b: false,
            slider: 70.0,
            tab: 0,
            dialog_open: false,
        }
    }
}

/// Returns true if the user asked to open the command palette.
pub fn gallery(ui: &mut Ui, s: &mut GalleryState) -> bool {
    let t = theme::current(ui.ctx());
    let mut open_palette = false;
    scroll_area(ui, "gallery", |ui| {
        egui::Frame::new().inner_margin(egui::Margin::symmetric(32, 24)).show(ui, |ui| {
            ui.set_max_width(960.0);
            text(ui, tr("gallery.title"), 30.0, fonts::Weight::SemiBold, t.fg);
            muted(ui, tr("gallery.subtitle"));
            ui.add_space(24.0);

            section(ui, tr("gallery.language"), |ui| {
                let langs: Vec<&str> = Lang::ALL.iter().map(|l| l.native_name()).collect();
                if ui.add(Select::new("gallery.lang", &mut s.lang, &langs).width(200.0)).changed() {
                    i18n::set_lang(Lang::ALL[s.lang]);
                }
            });

            section(ui, tr("gallery.tokens"), |ui| {
                let mut swatches: Vec<(&str, Option<egui::Color32>)> = t.tokens().iter().map(|(n, c)| (*n, Some(*c))).collect();
                swatches.push(("shimmer", None));
                egui::Grid::new("g.tokens").spacing([12.0, 12.0]).show(ui, |ui| {
                    for (i, (name, color)) in swatches.into_iter().enumerate() {
                        ui.vertical(|ui| {
                            let (r, _) = ui.allocate_exact_size(Vec2::new(104.0, 48.0), Sense::hover());
                            match color {
                                Some(color) => {
                                    ui.painter().rect(r, theme::RADIUS, color, Stroke::new(1.0, t.border), StrokeKind::Inside);
                                }
                                None => {
                                    ui.painter().rect_filled(r, theme::RADIUS, t.bg);
                                    theme::shimmer_stroke(ui, r.shrink(1.0), theme::RADIUS as f32, 2.0, 1.0, true);
                                }
                            }
                            text(ui, name, 12.0, fonts::Weight::Medium, t.fg);
                            let code = color.map_or_else(|| "accent".to_owned(), |c| format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()));
                            text(ui, &code, 11.0, fonts::Weight::Regular, t.muted_fg);
                        });
                        if i % 7 == 6 {
                            ui.end_row();
                        }
                    }
                });
            });

            section(ui, tr("gallery.typography"), |ui| {
                text(ui, tr("gallery.heading"), 30.0, fonts::Weight::SemiBold, t.fg);
                text(ui, tr("gallery.heading"), 24.0, fonts::Weight::SemiBold, t.fg);
                text(ui, tr("gallery.heading"), 18.0, fonts::Weight::SemiBold, t.fg);
                text(ui, tr("gallery.body"), 14.0, fonts::Weight::Regular, t.fg);
                text(ui, tr("gallery.body"), 14.0, fonts::Weight::Medium, t.fg);
                muted(ui, tr("gallery.muted"));
            });

            section(ui, tr("gallery.buttons"), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add(Button::new(tr("button.default")));
                    ui.add(Button::new(tr("button.secondary")).variant(ButtonVariant::Secondary));
                    ui.add(Button::new(tr("button.outline")).variant(ButtonVariant::Outline));
                    ui.add(Button::new(tr("button.ghost")).variant(ButtonVariant::Ghost));
                    ui.add(Button::new(tr("button.destructive")).variant(ButtonVariant::Destructive));
                    ui.add(Button::new(tr("button.link")).variant(ButtonVariant::Link));
                });
                ui.horizontal_wrapped(|ui| {
                    ui.add(Button::new(tr("button.small")).size(ButtonSize::Sm));
                    ui.add(Button::new(tr("button.large")).size(ButtonSize::Lg));
                    ui.add(Button::new(tr("button.with_icon")).icon(icons::PLUS));
                    ui.add(Button::new(tr("button.with_icon")).icon(icons::PLUS).variant(ButtonVariant::Outline).active(true));
                    ui.add(Button::new(tr("button.disabled")).enabled(false));
                    ui.add(Button::icon_only(icons::SETTINGS).variant(ButtonVariant::Outline));
                    ui.add(Button::icon_only(icons::TRASH_2).variant(ButtonVariant::Destructive));
                });
            });

            section(ui, tr("gallery.inputs"), |ui| {
                ui.add(Input::new(&mut s.text).placeholder(tr("input.placeholder")).width(320.0).id_salt("g.text"));
                ui.add(Input::new(&mut s.search).placeholder(tr("input.search")).icon(icons::SEARCH).width(320.0).id_salt("g.search"));
                ui.add(Input::new(&mut s.password).password(true).icon(icons::LOCK).width(320.0).id_salt("g.pw"));
                let opts = [tr("select.option.obs"), tr("select.option.work"), tr("select.option.gaming")];
                ui.add(Select::new("g.select", &mut s.select, &opts).width(320.0));
            });

            section(ui, tr("gallery.controls"), |ui| {
                ui.add(Switch::new(&mut s.switch_a).label(tr("switch.autostart")));
                ui.add(Switch::new(&mut s.switch_b).label(tr("switch.screensaver")));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.add(Slider::new(&mut s.slider, 0.0..=100.0).width(320.0));
                    muted(ui, &format!("{} {:.0} %", tr("device.brightness"), s.slider));
                });
            });

            section(ui, tr("gallery.tabs"), |ui| {
                let labels = [tr("tabs.keys"), tr("tabs.pages"), tr("tabs.settings")];
                ui.add(Tabs::new("g.tabs", &mut s.tab, &labels));
                ui.add_space(4.0);
                let content = ["tabs.content.keys", "tabs.content.pages", "tabs.content.settings"][s.tab];
                muted(ui, tr(content));
            });

            section(ui, tr("gallery.badges"), |ui| {
                ui.horizontal(|ui| {
                    ui.add(Badge::new(tr("badge.default")));
                    ui.add(Badge::new(tr("badge.secondary")).variant(BadgeVariant::Secondary));
                    ui.add(Badge::new(tr("badge.outline")).variant(BadgeVariant::Outline));
                    ui.add(Badge::new(tr("badge.destructive")).variant(BadgeVariant::Destructive));
                    ui.add(Badge::new(tr("device.connected")).variant(BadgeVariant::Success));
                });
            });

            section(ui, tr("gallery.overlays"), |ui| {
                ui.horizontal_wrapped(|ui| {
                    tooltip(ui.add(Button::new(tr("tooltip.hover")).variant(ButtonVariant::Outline)), tr("tooltip.text"));
                    if ui.add(Button::new(tr("dialog.open")).variant(ButtonVariant::Outline)).clicked() {
                        s.dialog_open = true;
                    }
                    if ui.add(Button::new(tr("toast.show")).variant(ButtonVariant::Outline)).clicked() {
                        toast(ui.ctx(), ToastKind::Success, tr("toast.sample.title"), tr("toast.sample.desc"));
                    }
                    if ui.add(Button::new(tr("toast.show_error")).variant(ButtonVariant::Outline)).clicked() {
                        toast(ui.ctx(), ToastKind::Error, tr("toast.error.title"), tr("toast.error.desc"));
                    }
                    if ui.add(Button::new(tr("palette.open")).icon(icons::COMMAND).variant(ButtonVariant::Outline)).clicked() {
                        open_palette = true;
                    }
                    muted(ui, "Ctrl+K");
                });
            });

            section(ui, tr("gallery.scroll"), |ui| {
                egui::Frame::new().stroke(Stroke::new(1.0, t.border)).corner_radius(theme::RADIUS).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
                    ui.set_height(160.0);
                    scroll_area(ui, "g.scroll", |ui| {
                        for i in 1..=30 {
                            text(ui, &format!("{} {i}", tr("gallery.row")), 14.0, fonts::Weight::Regular, t.fg);
                            separator(ui);
                        }
                    });
                });
            });

            section(ui, tr("gallery.icons"), |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (name, glyph) in icons::ALL {
                        let r = icon(ui, glyph, 20.0, t.fg);
                        tooltip(r, name);
                        ui.add_space(4.0);
                    }
                });
            });
        });
    });

    let mut open = s.dialog_open;
    Dialog::new("g.dialog", tr("dialog.title")).description(tr("dialog.description")).show(ui.ctx(), &mut open, |ui, open| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if ui.add(Button::new(tr("button.destructive")).variant(ButtonVariant::Destructive)).clicked() {
                *open = false;
            }
            if ui.add(Button::new(tr("button.cancel")).variant(ButtonVariant::Outline)).clicked() {
                *open = false;
            }
        });
    });
    s.dialog_open = open;
    open_palette
}

fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    card(ui, |ui| {
        card_header(ui, title, "");
        add(ui);
    });
    ui.add_space(16.0);
}
