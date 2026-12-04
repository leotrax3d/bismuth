//! Inspector for the selected key (below the grid).

use super::components::*;
use super::editor::{Editor, FileTarget};
use crate::actions::{self, Param};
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
    icons::CALENDAR,
    icons::TIMER,
    icons::HOURGLASS,
    icons::HASH,
    icons::WEBHOOK,
    icons::ZAP,
    icons::HAND,
    icons::SCAN,
    icons::MONITOR_OFF,
    icons::USB,
    icons::PALETTE,
    icons::PENCIL,
];

/// Things the inspector asks for that need the whole editor (done after the key borrow ends).
#[derive(Default)]
struct Requests {
    browse: Option<Option<usize>>,
    app_icon: bool,
    open_folder: Option<u32>,
    run: bool,
    clear: bool,
    duplicate: bool,
}

pub fn inspector(ui: &mut Ui, ed: &mut Editor) {
    let t = theme::current(ui.ctx());
    let ctx = ui.ctx().clone();
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Content fades and slides in when the selection changes.
            let p = theme::transition(&ctx, egui::Id::unique("inspector-in"), (ed.selected, ed.page, ed.profile), 0.0, 0.12);
            ui.multiply_opacity(0.6 + 0.4 * p);
            let Some(idx) = ed.selected else {
                empty(ui, tr("inspector.none"));
                return;
            };
            let Some(cfg) = ed.key(idx).cloned() else {
                empty(ui, tr("inspector.empty"));
                return;
            };
            let def = actions::find(&cfg.action);
            let mut req = Requests::default();
            let visual = ed.visual(idx);
            let (profile_id, page_id) = (ed.current().id.clone(), ed.current().pages[ed.page].id);

            // Header: back to the action list, then the key's commands.
            let mut back = false;
            ui.horizontal(|ui| {
                ui.set_height(32.0);
                let b = Button::icon_only(icons::ARROW_LEFT).variant(ButtonVariant::Ghost).size(ButtonSize::Icon);
                if tooltip(ui.add(b), tr("inspector.back")).clicked() {
                    back = true;
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let ghost = |ic| Button::icon_only(ic).variant(ButtonVariant::Ghost).size(ButtonSize::Icon);
                    if tooltip(ui.add(ghost(icons::TRASH_2)), tr("key.clear")).clicked() {
                        req.clear = true;
                    }
                    if tooltip(ui.add(ghost(icons::COPY_PLUS)), tr("key.duplicate")).clicked() {
                        req.duplicate = true;
                    }
                    // Keep this key (with its whole sequence) in a "My actions" folder.
                    let save = tooltip(ui.add(ghost(icons::BOOKMARK_PLUS)), tr("library.save"));
                    egui::Popup::menu(&save).show(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let mut target = None;
                        for (f, folder) in ed.library.folders.iter().enumerate() {
                            if super::deck::menu_item(ui, icons::FOLDER, &folder.name, true) {
                                target = Some(f);
                            }
                        }
                        if !ed.library.folders.is_empty() {
                            separator(ui);
                        }
                        if super::deck::menu_item(ui, icons::FOLDER_PLUS, tr("library.new_folder"), true) {
                            let n = ed.library.folders.len();
                            ed.library.folders.push(crate::profile::library::Folder {
                                name: format!("{} {}", tr("library.folder"), n + 1),
                                items: Vec::new(),
                            });
                            target = Some(n);
                        }
                        if let Some(f) = target
                            && let Some(k) = ed.selected_key_clone()
                        {
                            ed.library.add(f, &k);
                            ed.library.save();
                            toast(ui.ctx(), ToastKind::Success, tr("library.saved"), ed.library.folders[f].name.clone());
                        }
                    });
                    if tooltip(ui.add(ghost(icons::PLAY)), tr("key.run")).clicked() {
                        req.run = true;
                    }
                });
            });
            if back {
                ed.selected = None;
                return;
            }
            ui.add_space(12.0);

            // Preview (exactly what the device shows) with the action's name beside it.
            ui.horizontal(|ui| {
                let tex = ed.images.get(&ctx, &visual, super::editor::screen_px(&ctx, 72.0)).0.id();
                let (pr, _) = ui.allocate_exact_size(Vec2::splat(72.0), Sense::hover());
                egui::Image::new((tex, pr.size())).corner_radius(12.0).paint_at(ui, pr);
                ui.painter().rect_stroke(pr, 12.0, Stroke::new(1.0, t.border), StrokeKind::Inside);
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.add_space(if cfg.title.trim().is_empty() { 24.0 } else { 14.0 });
                    ui.horizontal(|ui| {
                        if let Some(d) = def {
                            icon(ui, d.icon, 15.0, t.muted_fg);
                        }
                        text(ui, def.map_or(cfg.action.as_str(), |d| d.name()), 15.0, fonts::Weight::SemiBold, t.fg);
                    });
                    if !cfg.title.trim().is_empty() {
                        muted(ui, cfg.title.trim());
                    }
                });
            });
            ui.add_space(16.0);

            // Tabs: how the key looks / what it does.
            let tab_id = egui::Id::unique("inspector-tab");
            let mut tab: usize = ctx.data(|d| d.get_temp(tab_id)).unwrap_or(1);
            let labels = [tr("inspector.section.look"), tr("inspector.section.action")];
            ui.add(Tabs::new("inspector-tabs", &mut tab, &labels).fill());
            ctx.data_mut(|d| d.insert_temp(tab_id, tab));
            ui.add_space(16.0);
            if let Some(k) = ed.selected_mut() {
                ui.spacing_mut().item_spacing.x = 8.0;
                fields(ui, k, def, &mut req, tab == 0);
                if tab == 1 && k.action == actions::MULTI {
                    ui.add_space(16.0);
                    section(ui, tr("inspector.sequence"));
                    sequence(ui, &mut k.steps, &mut req);
                }
            }

            if req.clear {
                ed.set_key(idx, None);
                return;
            }
            if req.run {
                ed.run_request = Some(idx);
            }
            if req.duplicate {
                ed.duplicate_key(idx);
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
    look: bool,
) {
    let toggle = k.action == actions::TOGGLE;
    // Stacked form: label above its control, full width (fits the side panel).
    let w = ui.available_width();
    ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            if look {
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
                    .width(w)
                    .id_salt("insp-title"),
            );
            ui.end_row();

            if toggle {
                muted(ui, tr("inspector.title_on"));
                ui.add(
                    Input::new(&mut k.alt_title)
                        .placeholder(tr("inspector.title.placeholder"))
                        .width(w)
                        .id_salt("insp-alt-title"),
                );
                ui.end_row();
            }
            }

            if !look {
            if k.action == "plugin.run" {
                plugin_row(ui, k);
            }
            if let Some(p) = def.and_then(|d| d.param) {
                muted(ui, p.label());
                // Field and its icon buttons share one row of exactly the form width.
                let app_icon = k.action == actions::OPEN_APP && cfg!(windows);
                let buttons = usize::from(p.is_file()) + usize::from(app_icon);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if p == Param::Hotkey {
                        ui.add(HotkeyField::new(&mut k.param, "insp-hotkey").width(w - buttons as f32 * 42.0));
                    } else {
                        ui.add(
                            Input::new(&mut k.param)
                                .placeholder(p.placeholder())
                                .width(w - buttons as f32 * 42.0)
                                .id_salt("insp-param"),
                        );
                    }
                    let outline = |ic| Button::icon_only(ic).variant(ButtonVariant::Outline).size(ButtonSize::Icon);
                    if p.is_file() && tooltip(ui.add(outline(icons::FOLDER_OPEN)), tr("button.browse")).clicked() {
                        req.browse = Some(None);
                    }
                    if app_icon
                        && tooltip(ui.add(outline(icons::IMAGE).enabled(!k.param.trim().is_empty())), tr("inspector.app_icon.hint"))
                            .clicked()
                    {
                        req.app_icon = true;
                    }
                });
                ui.end_row();
            }

            if k.action == actions::PLACEHOLDER {
                muted(ui, tr("action.placeholder"));
                ui.vertical(|ui| {
                    muted(ui, tr("inspector.placeholder"));
                    ui.label(egui::RichText::new(&k.param).monospace());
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

            if toggle {
                muted(ui, tr("inspector.toggle_steps"));
                steps(ui, &mut k.steps, toggle, req);
                ui.end_row();
            }

            if actions::live::has_chart(&k.action) {
                muted(ui, tr("inspector.chart"));
                ui.horizontal(|ui| {
                    ui.add(Switch::new(&mut k.chart));
                    if k.chart {
                        let labels: Vec<String> = (1..=8).map(|n| format!("{n} {}", tr("inspector.chart_keys"))).collect();
                        let names: Vec<&str> = labels.iter().map(String::as_str).collect();
                        let mut sel = (k.span.max(1) as usize - 1).min(7);
                        if ui.add(Select::new("chart-span", &mut sel, &names).width(140.0)).changed() {
                            k.span = sel as u8 + 1;
                        }
                    }
                });
                ui.end_row();
            }

            if k.action != actions::BACK && k.folder_id().is_none() {
                muted(ui, tr("inspector.hold"));
                hold_row(ui, k);
                ui.end_row();
            }
            return;
            }

            muted(ui, tr("inspector.colors"));
            ui.horizontal(|ui| {
                let r = ui.color_edit_button_srgb(&mut k.background);
                tooltip(r, tr("inspector.background"));
                let r = ui.color_edit_button_srgb(&mut k.foreground);
                tooltip(r, tr("inspector.foreground"));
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
            ui.horizontal(|ui| {
                if icon_picker(ui, "icons-main", &mut k.icon) {
                    k.image.clear();
                }
                if !k.image.is_empty()
                    && tooltip(
                        ui.add(Button::icon_only(icons::X).variant(ButtonVariant::Ghost).size(ButtonSize::Icon)),
                        tr("inspector.image_remove"),
                    )
                    .clicked()
                {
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

/// Long-press action: any step action (with its parameter), or none.
fn hold_row(ui: &mut Ui, k: &mut KeyConfig) {
    let choices: Vec<&'static actions::ActionDef> =
        actions::CATALOG.iter().filter(|a| a.is_step()).collect();
    let none = if matches!(k.action.as_str(), actions::COUNTER | actions::STOPWATCH | actions::COUNTDOWN) {
        tr("inspector.hold_reset")
    } else {
        tr("inspector.step_none")
    };
    let mut names: Vec<&str> = vec![none];
    names.extend(choices.iter().map(|a| a.name()));
    let step = k.hold.get_or_insert_with(Step::default);
    let mut sel = choices.iter().position(|a| a.id == step.action).map_or(0, |p| p + 1);
    ui.vertical(|ui| {
        if ui.add(Select::new("hold-action", &mut sel, &names).width(ui.available_width())).changed() {
            step.action = if sel == 0 { String::new() } else { choices[sel - 1].id.to_owned() };
            step.param.clear();
        }
        if let Some(p) = actions::find(&step.action).and_then(|d| d.param) {
            if p == Param::Hotkey {
                ui.add(HotkeyField::new(&mut step.param, "hold-hotkey").width(ui.available_width()));
            } else {
                ui.add(Input::new(&mut step.param).placeholder(p.placeholder()).width(ui.available_width()).id_salt("hold-param"));
            }
        }
    });
    if step.action.is_empty() {
        k.hold = None;
    }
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

/// Sequence configurator for multi actions: one card per step, in order,
/// with the pause after each step shown between the cards.
fn sequence(ui: &mut Ui, steps: &mut Vec<Step>, req: &mut Requests) {
    let t = theme::current(ui.ctx());
    let choices: Vec<&'static actions::ActionDef> = actions::CATALOG.iter().filter(|a| a.is_step()).collect();
    let mut names: Vec<&str> = vec![tr("inspector.step_none")];
    names.extend(choices.iter().map(|a| a.name()));
    let (mut remove, mut swap, mut copy) = (None, None, None);
    let n = steps.len();
    if n == 0 {
        muted(ui, tr("inspector.sequence_empty"));
        ui.add_space(8.0);
    }
    ui.spacing_mut().item_spacing.y = 0.0;
    for (i, s) in steps.iter_mut().enumerate() {
        ui.push_id(("seq", i), |ui| {
            egui::Frame::new()
                .fill(t.muted)
                .stroke(Stroke::new(1.0, t.border))
                .corner_radius(theme::RADIUS)
                .inner_margin(egui::Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        // Fixed-width number, so every row lines up.
                        let (nr, _) = ui.allocate_exact_size(Vec2::new(22.0, 22.0), Sense::hover());
                        ui.painter().circle_filled(nr.center(), 11.0, t.bg);
                        ui.painter().text(nr.center(), egui::Align2::CENTER_CENTER, (i + 1).to_string(), fonts::font(12.0, fonts::Weight::SemiBold), t.fg);
                        let def = actions::find(&s.action);
                        icon(ui, def.map_or(icons::SQUARE_DASHED, |d| d.icon), 16.0, t.muted_fg);
                        // Row 1: number, icon, buttons; the action choice fills the rest.
                        let mut sel = choices.iter().position(|a| a.id == s.action).map_or(0, |p| p + 1);
                        let room = (ui.available_width() - 4.0 * 30.0 - 8.0).max(120.0);
                        if ui.add(Select::new(("seq-action", i), &mut sel, &names).width(room)).changed() {
                            s.action = if sel == 0 { String::new() } else { choices[sel - 1].id.to_owned() };
                            s.param.clear();
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 2.0;
                            let ghost = |ic| Button::icon_only(ic).variant(ButtonVariant::Ghost).size(ButtonSize::Icon);
                            if tooltip(ui.add(ghost(icons::X)), tr("inspector.step_remove")).clicked() {
                                remove = Some(i);
                            }
                            if tooltip(ui.add(ghost(icons::COPY_PLUS)), tr("key.duplicate")).clicked() {
                                copy = Some(i);
                            }
                            if i + 1 < n && ui.add(ghost(icons::CHEVRON_DOWN)).clicked() {
                                swap = Some(i + 1);
                            }
                            if i > 0 && ui.add(ghost(icons::CHEVRON_UP)).clicked() {
                                swap = Some(i);
                            }
                        });
                    });
                    if let Some(p) = actions::find(&s.action).and_then(|d| d.param) {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.add_space(30.0);
                            let file = p.is_file();
                            let w = ui.available_width() - if file { 42.0 } else { 0.0 };
                            if p == Param::Hotkey {
                                ui.add(HotkeyField::new(&mut s.param, "seq-hotkey").width(w));
                            } else {
                                ui.add(Input::new(&mut s.param).placeholder(p.placeholder()).width(w).id_salt("seq-param"));
                            }
                            if file
                                && ui.add(Button::icon_only(icons::FOLDER_OPEN).variant(ButtonVariant::Outline).size(ButtonSize::Icon)).clicked()
                            {
                                req.browse = Some(Some(i));
                            }
                        });
                    }
                });
            // Connector to the next step, carrying the pause.
            if i + 1 < n {
                ui.horizontal(|ui| {
                    ui.add_space(20.0);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(2.0, 30.0), Sense::hover());
                    ui.painter().rect_filled(r, 1.0, t.border);
                    ui.add_space(14.0);
                    icon(ui, icons::TIMER, 13.0, t.muted_fg);
                    let mut ms = if s.delay_ms == 0 { String::new() } else { s.delay_ms.to_string() };
                    if ui.add(Input::new(&mut ms).placeholder("0").width(64.0).id_salt("seq-delay")).changed() {
                        s.delay_ms = ms.trim().parse().unwrap_or(0).min(60_000);
                    }
                    muted(ui, tr("inspector.delay_ms"));
                });
            }
        });
    }
    ui.add_space(10.0);
    if ui.add(Button::new(tr("inspector.add_step")).icon(icons::PLUS).variant(ButtonVariant::Outline).size(ButtonSize::Sm)).clicked() {
        steps.push(Step::default());
    }
    if let Some(i) = remove {
        steps.remove(i);
    }
    if let Some(i) = swap {
        steps.swap(i - 1, i);
    }
    if let Some(i) = copy {
        let s = steps[i].clone();
        steps.insert(i + 1, s);
    }
}

fn section(ui: &mut Ui, title: &str) {
    let t = theme::current(ui.ctx());
    text(ui, title, 12.0, fonts::Weight::Medium, t.muted_fg);
    ui.add_space(8.0);
}

fn empty(ui: &mut Ui, msg: &str) {
    ui.add_space(4.0);
    muted(ui, msg);
}

/// Button showing the current icon; opens a grid to pick another. True when picked.
fn icon_picker(ui: &mut Ui, id: &str, current: &mut String) -> bool {
    let shown: &'static str = icons::glyph(current).unwrap_or(icons::SQUARE_DASHED);
    let resp = ui.push_id(id, |ui| {
        ui.add(Button::icon_only(shown).variant(ButtonVariant::Outline).size(ButtonSize::Icon))
    }).inner;
    let mut picked = false;
    egui::Popup::menu(&resp).show(|ui| {
        picked = icon_grid(ui, id, current);
        if picked {
            ui.close();
        }
    });
    picked
}

fn icon_grid(ui: &mut Ui, id: &str, current: &mut String) -> bool {
    let t = theme::current(ui.ctx());
    let mut picked = false;
    ui.push_id(id, |ui| {
        let qid = ui.scope_id().with("icon-search");
        let mut query: String = ui.ctx().data(|d| d.get_temp(qid)).unwrap_or_default();
        ui.add(Input::new(&mut query).placeholder(tr("inspector.icon_search")).icon(icons::SEARCH).width(10.0 * 32.0 - 4.0).id_salt("icon-search"));
        ui.ctx().data_mut(|d| d.insert_temp(qid, query.clone()));
        ui.add_space(6.0);
        let list: Vec<&'static str> = if query.trim().is_empty() {
            std::iter::once("").chain(ICON_CHOICES.iter().copied()).collect()
        } else {
            icons::search(&query, 120)
        };
        if list.is_empty() {
            muted(ui, tr("inspector.icon_none"));
        }
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            ui.set_max_width(10.0 * 32.0);
            for ic in list {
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
                    ui.painter().rect_stroke(r.shrink(0.5), 6.0, Stroke::new(1.0, t.ring), StrokeKind::Inside);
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
                let resp = if ic.is_empty() {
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
    });
    picked
}

/// Pick one of the installed plugin actions (fills the parameter).
fn plugin_row(ui: &mut Ui, k: &mut KeyConfig) {
    let plugins = actions::plugins::cached();
    let mut specs: Vec<(String, String, String)> = Vec::new();
    for p in &plugins {
        for a in &p.manifest.actions {
            specs.push((format!("{}/{}", p.id, a.id), format!("{} · {}", p.manifest.name, a.name), a.icon.clone()));
        }
    }
    muted(ui, tr("action.plugin"));
    if specs.is_empty() {
        ui.vertical(|ui| {
            muted(ui, tr("plugin.none"));
            if ui
                .add(Button::new(tr("plugin.open_folder")).icon(icons::FOLDER_OPEN).variant(ButtonVariant::Outline).size(ButtonSize::Sm))
                .clicked()
            {
                let d = actions::plugins::dir();
                let _ = std::fs::create_dir_all(&d);
                let _ = crate::platform::open_url(&d.to_string_lossy());
            }
        });
        ui.end_row();
        return;
    }
    let names: Vec<&str> = specs.iter().map(|s| s.1.as_str()).collect();
    let current = actions::plugins::parse(&k.param).map(|(p, a, _)| format!("{p}/{a}"));
    let mut sel = current.and_then(|c| specs.iter().position(|s| s.0 == c)).unwrap_or(usize::MAX);
    let mut shown = sel.min(specs.len() - 1);
    if ui.add(Select::new("plugin-action", &mut shown, &names).width(220.0)).changed() {
        sel = shown;
        let rest = actions::plugins::parse(&k.param).map(|(_, _, r)| r.to_owned()).unwrap_or_default();
        k.param = if rest.is_empty() { specs[sel].0.clone() } else { format!("{} {rest}", specs[sel].0) };
        if let Some(icon) = crate::theme::icons::all_named().iter().find(|(n, _)| *n == specs[sel].2) {
            k.icon = icon.1.to_owned();
        }
    }
    ui.end_row();
}
