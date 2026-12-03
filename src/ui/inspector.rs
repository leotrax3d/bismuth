//! Inspector for the selected key (below the grid).

use super::components::*;
use super::editor::{Editor, FileTarget};
use crate::actions::{self, Param};
use crate::device::KeyLayout;
use crate::i18n::tr;
use crate::profile::{KeyConfig, Step};
use crate::theme::{self, fonts, icons};
use eframe::egui::{self, Align, Layout, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};

/// Icons offered in the inspector's icon picker.
const ICON_CHOICES: &[&str] = &[
    icons::PLAY,
    icons::PAUSE,
    icons::SKIP_FORWARD,
    icons::SKIP_BACK,
    icons::VOLUME_2,
    icons::VOLUME_X,
    icons::MIC,
    icons::MIC_OFF,
    icons::CAMERA,
    icons::MONITOR,
    icons::GLOBE,
    icons::APP_WINDOW,
    icons::TERMINAL,
    icons::KEYBOARD,
    icons::TYPE,
    icons::FOLDER,
    icons::HOUSE,
    icons::LAYERS,
    icons::ARROW_LEFT,
    icons::ARROW_RIGHT,
    icons::CLOCK,
    icons::CPU,
    icons::MUSIC,
    icons::SPARKLES,
    icons::SUN,
    icons::MOON,
    icons::POWER,
    icons::LOCK,
    icons::BELL,
    icons::USER,
    icons::GEM,
    icons::SETTINGS,
    icons::AUDIO_LINES,
    icons::TOGGLE_LEFT,
    icons::TOGGLE_RIGHT,
    icons::LIST_ORDERED,
    icons::IMAGE,
    icons::REPEAT,
    icons::EYE,
    icons::SQUARE,
];

/// Things the inspector asks for that need the whole editor (done after the key borrow ends).
#[derive(Default)]
struct Requests {
    browse: Option<Option<usize>>,
    app_icon: bool,
    open_folder: Option<u32>,
    run: bool,
    clear: bool,
}

pub fn inspector(ui: &mut Ui, ed: &mut Editor, layout: KeyLayout) {
    let t = theme::current(ui.ctx());
    let ctx = ui.ctx().clone();
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(24, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let Some(idx) = ed.selected else {
                empty(
                    ui,
                    icons::MOUSE_POINTER_CLICK,
                    tr("inspector.none"),
                    tr("inspector.none.hint"),
                );
                return;
            };
            let Some(cfg) = ed.key(idx).cloned() else {
                empty(
                    ui,
                    icons::SQUARE_DASHED,
                    tr("inspector.empty"),
                    tr("inspector.empty.hint"),
                );
                return;
            };
            let def = actions::find(&cfg.action);
            let (r, c) = layout.position(idx as u8);
            let mut req = Requests::default();
            let visual = ed.visual(idx);
            let (profile_id, page_id) = (ed.current().id.clone(), ed.current().pages[ed.page].id);

            egui::ScrollArea::vertical()
                .id_salt("inspector-scroll")
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 24.0;
                        // Preview: exactly the image the device shows.
                        let tex = ed.images.get(&ctx, &visual, layout.key_size).0.id();
                        let (pr, _) = ui.allocate_exact_size(Vec2::splat(96.0), Sense::hover());
                        egui::Image::new((tex, pr.size()))
                            .corner_radius(14.0)
                            .paint_at(ui, pr);
                        ui.painter().rect_stroke(
                            pr,
                            14.0,
                            Stroke::new(1.0, t.border),
                            StrokeKind::Inside,
                        );

                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                if let Some(d) = def {
                                    icon(ui, d.icon, 16.0, t.fg);
                                }
                                text(
                                    ui,
                                    def.map_or(cfg.action.as_str(), |d| d.name()),
                                    16.0,
                                    fonts::Weight::SemiBold,
                                    t.fg,
                                );
                                if let Some(d) = def {
                                    ui.add(
                                        Badge::new(d.category.name())
                                            .variant(BadgeVariant::Secondary),
                                    );
                                }
                                ui.add(
                                    Badge::new(&format!(
                                        "{} {} · {} {}",
                                        tr("inspector.row"),
                                        r + 1,
                                        tr("inspector.col"),
                                        c + 1
                                    ))
                                    .variant(BadgeVariant::Outline),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .add(
                                            Button::new(tr("key.clear"))
                                                .icon(icons::TRASH_2)
                                                .variant(ButtonVariant::Outline)
                                                .size(ButtonSize::Sm),
                                        )
                                        .clicked()
                                    {
                                        req.clear = true;
                                    }
                                    let run = Button::new(tr("key.run"))
                                        .icon(icons::PLAY)
                                        .variant(ButtonVariant::Secondary)
                                        .size(ButtonSize::Sm);
                                    if tooltip(ui.add(run), tr("key.run.hint")).clicked() {
                                        req.run = true;
                                    }
                                });
                            });
                            ui.add_space(12.0);
                            let Some(k) = ed.selected_mut() else { return };
                            fields(ui, k, def, &mut req);
                        });
                    });
                });

            if req.clear {
                ed.set_key(idx, None);
                return;
            }
            if req.run {
                ed.run_request = Some(idx);
            }
            if let Some(id) = req.open_folder {
                ed.open_folder(id);
            }
            if let Some(step) = req.browse {
                let param = match step {
                    Some(s) => cfg
                        .steps
                        .get(s)
                        .and_then(|s| actions::find(&s.action))
                        .and_then(|d| d.param),
                    None => def.and_then(|d| d.param),
                };
                let filter: Option<(&'static str, &'static [&'static str])> = match param {
                    Some(Param::Sound) => Some((tr("file.audio"), &["wav", "mp3", "ogg", "flac"])),
                    _ => None,
                };
                ed.files.open(
                    &ctx,
                    FileTarget::KeyParam {
                        profile: profile_id,
                        page: page_id,
                        key: idx,
                        step,
                    },
                    filter,
                );
            }
            if req.app_icon
                && let Some(k) = ed.selected_mut()
            {
                match crate::platform::cache_exe_icon(&k.param) {
                    Some(png) => k.image = png,
                    None => toast(
                        &ctx,
                        ToastKind::Error,
                        tr("toast.no_app_icon"),
                        k.param.clone(),
                    ),
                }
            }
        });
}

fn fields(
    ui: &mut Ui,
    k: &mut KeyConfig,
    def: Option<&'static actions::ActionDef>,
    req: &mut Requests,
) {
    let toggle = k.action == actions::TOGGLE;
    egui::Grid::new("inspector-fields")
        .num_columns(2)
        .spacing([16.0, 10.0])
        .min_col_width(96.0)
        .show(ui, |ui| {
            muted(
                ui,
                if toggle {
                    tr("inspector.title_off")
                } else {
                    tr("inspector.title")
                },
            );
            ui.add(
                Input::new(&mut k.title)
                    .placeholder(tr("inspector.title.placeholder"))
                    .width(280.0)
                    .id_salt("insp-title"),
            );
            ui.end_row();

            if toggle {
                muted(ui, tr("inspector.title_on"));
                ui.add(
                    Input::new(&mut k.alt_title)
                        .placeholder(tr("inspector.title.placeholder"))
                        .width(280.0)
                        .id_salt("insp-alt-title"),
                );
                ui.end_row();
            }

            if let Some(p) = def.and_then(|d| d.param) {
                muted(ui, p.label());
                ui.horizontal(|ui| {
                    ui.add(
                        Input::new(&mut k.param)
                            .placeholder(p.placeholder())
                            .width(280.0)
                            .id_salt("insp-param"),
                    );
                    if p.is_file()
                        && ui
                            .add(
                                Button::new(tr("button.browse"))
                                    .variant(ButtonVariant::Outline)
                                    .size(ButtonSize::Sm),
                            )
                            .clicked()
                    {
                        req.browse = Some(None);
                    }
                    if k.action == actions::OPEN_APP && cfg!(windows) {
                        let b = Button::new(tr("inspector.app_icon"))
                            .icon(icons::IMAGE)
                            .variant(ButtonVariant::Outline)
                            .size(ButtonSize::Sm);
                        if tooltip(
                            ui.add(b.enabled(!k.param.trim().is_empty())),
                            tr("inspector.app_icon.hint"),
                        )
                        .clicked()
                        {
                            req.app_icon = true;
                        }
                    }
                });
                ui.end_row();
            }

            if let Some(id) = k.folder_id() {
                muted(ui, tr("action.folder"));
                if ui
                    .add(
                        Button::new(tr("folder.open"))
                            .icon(icons::FOLDER_OPEN)
                            .variant(ButtonVariant::Outline)
                            .size(ButtonSize::Sm),
                    )
                    .clicked()
                {
                    req.open_folder = Some(id);
                }
                ui.end_row();
            }

            if k.action == actions::MULTI || toggle {
                muted(
                    ui,
                    if toggle {
                        tr("inspector.toggle_steps")
                    } else {
                        tr("inspector.steps")
                    },
                );
                steps(ui, &mut k.steps, toggle, req);
                ui.end_row();
            }

            muted(ui, tr("inspector.colors"));
            ui.horizontal(|ui| {
                ui.color_edit_button_srgb(&mut k.background);
                muted(ui, tr("inspector.background"));
                ui.add_space(12.0);
                ui.color_edit_button_srgb(&mut k.foreground);
                muted(ui, tr("inspector.foreground"));
            });
            ui.end_row();

            muted(
                ui,
                if toggle {
                    tr("inspector.icon_off")
                } else {
                    tr("inspector.icon")
                },
            );
            ui.vertical(|ui| {
                if !k.image.is_empty() {
                    ui.horizontal(|ui| {
                        muted(ui, tr("inspector.image_set"));
                        if ui
                            .add(
                                Button::new(tr("inspector.image_remove"))
                                    .variant(ButtonVariant::Ghost)
                                    .size(ButtonSize::Sm),
                            )
                            .clicked()
                        {
                            k.image.clear();
                        }
                    });
                }
                if icon_picker(ui, "icons-main", &mut k.icon) {
                    k.image.clear();
                }
            });
            ui.end_row();

            if toggle {
                muted(ui, tr("inspector.icon_on"));
                icon_picker(ui, "icons-alt", &mut k.alt_icon);
                ui.end_row();
            }
        });
}

/// Step list of a multi action (any number, with delays) or a toggle (exactly on/off).
fn steps(ui: &mut Ui, steps: &mut Vec<Step>, toggle: bool, req: &mut Requests) {
    let choices: Vec<&'static actions::ActionDef> =
        actions::CATALOG.iter().filter(|a| a.is_step()).collect();
    let mut names: Vec<&str> = vec![tr("inspector.step_none")];
    names.extend(choices.iter().map(|a| a.name()));
    if toggle {
        steps.resize(2, Step::default());
    }
    let mut remove = None;
    let mut swap = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        let n = steps.len();
        for (i, s) in steps.iter_mut().enumerate() {
            ui.push_id(("step", i), |ui| {
                ui.horizontal(|ui| {
                    let label = if toggle {
                        (if i == 0 {
                            tr("inspector.toggle_on")
                        } else {
                            tr("inspector.toggle_off")
                        })
                        .to_owned()
                    } else {
                        format!("{}.", i + 1)
                    };
                    muted(ui, &label);
                    let mut sel = choices
                        .iter()
                        .position(|a| a.id == s.action)
                        .map_or(0, |p| p + 1);
                    if ui
                        .add(Select::new(("step-action", i), &mut sel, &names).width(200.0))
                        .changed()
                    {
                        s.action = if sel == 0 {
                            String::new()
                        } else {
                            choices[sel - 1].id.to_owned()
                        };
                        s.param.clear();
                    }
                    if let Some(p) = actions::find(&s.action).and_then(|d| d.param) {
                        ui.add(
                            Input::new(&mut s.param)
                                .placeholder(p.placeholder())
                                .width(180.0)
                                .id_salt("step-param"),
                        );
                        if p.is_file()
                            && ui
                                .add(
                                    Button::icon_only(icons::FOLDER_OPEN)
                                        .variant(ButtonVariant::Ghost)
                                        .size(ButtonSize::Icon),
                                )
                                .clicked()
                        {
                            req.browse = Some(Some(i));
                        }
                    }
                    if !toggle {
                        let mut ms = s.delay_ms.to_string();
                        if ui
                            .add(Input::new(&mut ms).width(72.0).id_salt("step-delay"))
                            .changed()
                        {
                            s.delay_ms = ms.trim().parse().unwrap_or(0).min(60_000);
                        }
                        muted(ui, tr("inspector.delay_ms"));
                        if i > 0
                            && ui
                                .add(
                                    Button::icon_only(icons::CHEVRON_UP)
                                        .variant(ButtonVariant::Ghost)
                                        .size(ButtonSize::Icon),
                                )
                                .clicked()
                        {
                            swap = Some(i);
                        }
                        if i + 1 < n
                            && ui
                                .add(
                                    Button::icon_only(icons::CHEVRON_DOWN)
                                        .variant(ButtonVariant::Ghost)
                                        .size(ButtonSize::Icon),
                                )
                                .clicked()
                        {
                            swap = Some(i + 1);
                        }
                        if ui
                            .add(
                                Button::icon_only(icons::X)
                                    .variant(ButtonVariant::Ghost)
                                    .size(ButtonSize::Icon),
                            )
                            .clicked()
                        {
                            remove = Some(i);
                        }
                    }
                });
            });
        }
        if !toggle
            && ui
                .add(
                    Button::new(tr("inspector.add_step"))
                        .icon(icons::PLUS)
                        .variant(ButtonVariant::Outline)
                        .size(ButtonSize::Sm),
                )
                .clicked()
        {
            steps.push(Step::default());
        }
    });
    if let Some(i) = remove {
        steps.remove(i);
    }
    if let Some(i) = swap {
        steps.swap(i - 1, i);
    }
}

fn empty(ui: &mut Ui, ic: &str, title: &str, hint: &str) {
    let t = theme::current(ui.ctx());
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        icon(ui, ic, 20.0, t.muted_fg);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            text(ui, title, 14.0, fonts::Weight::Medium, t.fg);
            muted(ui, hint);
        });
    });
}

/// Returns true when the user picked an icon.
fn icon_picker(ui: &mut Ui, id: &str, current: &mut String) -> bool {
    let t = theme::current(ui.ctx());
    let mut picked = false;
    ui.push_id(id, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            ui.set_max_width(16.0 * 32.0);
            for (i, ic) in std::iter::once("")
                .chain(ICON_CHOICES.iter().copied())
                .enumerate()
            {
                let (r, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                let active = current.as_str() == ic;
                let h = theme::anim(ui.ctx(), resp.id.with("h"), resp.hovered());
                ui.painter().rect_filled(
                    r,
                    6.0,
                    theme::lerp(
                        egui::Color32::TRANSPARENT,
                        t.accent,
                        h.max(if active { 1.0 } else { 0.0 }),
                    ),
                );
                if active {
                    theme::shimmer_stroke(ui, r.shrink(0.5), 6.0, 1.0, 0.9, false);
                }
                if ic.is_empty() {
                    paint_icon(
                        ui,
                        Rect::from_center_size(r.center(), Vec2::splat(14.0)),
                        icons::X,
                        14.0,
                        t.muted_fg,
                    );
                } else {
                    paint_icon(
                        ui,
                        Rect::from_center_size(r.center(), Vec2::splat(16.0)),
                        ic,
                        16.0,
                        t.fg,
                    );
                }
                let resp = if i == 0 {
                    tooltip(resp, tr("inspector.no_icon"))
                } else {
                    resp
                };
                if resp.clicked() {
                    *current = ic.to_owned();
                    picked = true;
                }
            }
        });
    });
    picked
}
