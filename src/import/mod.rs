//! Import from the official Elgato Stream Deck app. Format: `docs/elgato-format.md`.
//!
//! Sources: the installed `ProfilesV3`/`ProfilesV2` folders, `.streamDeckProfile` exports and
//! `.streamDeckProfilesBackup` archives (both ZIPs of `<UUID>.sdProfile` trees).
//! Known actions are converted; everything else becomes a placeholder key and is listed
//! in the [`Report`].

use crate::actions;
use crate::device::KeyLayout;
use crate::i18n::tr;
use crate::profile::{KeyConfig, Page, Profile, Step};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Elgato's model id of the Stream Deck MK.2.
pub const MODEL_MK2: &str = "20GBA9901";

/// An Elgato profile found on disk.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub dir: PathBuf,
    pub uuid: String,
    pub name: String,
    pub model: String,
    pub pages: usize,
}

impl Found {
    pub fn is_mk2(&self) -> bool {
        self.model == MODEL_MK2
    }
}

/// One line of the report: where, and what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub place: String,
    pub what: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProfileReport {
    pub name: String,
    pub keys: usize,
    pub approximated: Vec<Entry>,
    pub placeholders: Vec<Entry>,
    pub skipped: Vec<Entry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub profiles: Vec<ProfileReport>,
    pub errors: Vec<String>,
}

/// Elgato's profile folders on this machine (newest format first).
pub fn installed_dirs() -> Vec<PathBuf> {
    let Some(appdata) = std::env::var_os("APPDATA") else { return Vec::new() };
    let base = PathBuf::from(appdata).join("Elgato").join("StreamDeck");
    ["ProfilesV3", "ProfilesV2"].iter().map(|v| base.join(v)).filter(|p| p.is_dir()).collect()
}

/// All profiles in the installed Elgato app.
pub fn scan_installed() -> Vec<Found> {
    installed_dirs().iter().flat_map(|d| scan(d)).collect()
}

fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    serde_json::from_slice(bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Find `*.sdProfile` folders in `root` (up to three levels deep, as in archives).
pub fn scan(root: &Path) -> Vec<Found> {
    let mut out = Vec::new();
    visit(root, 0, &mut out);
    out.sort_by_key(|f| f.name.to_lowercase());
    out
}

fn visit(dir: &Path, depth: u8, out: &mut Vec<Found>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("sdProfile")) {
            if let Ok(m) = read_json(&p.join("manifest.json")) {
                out.push(Found {
                    uuid: p.file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default(),
                    name: m["Name"].as_str().unwrap_or("").to_owned(),
                    model: m["Device"]["Model"].as_str().unwrap_or("").to_owned(),
                    pages: m["Pages"]["Pages"].as_array().map_or(1, |a| a.len().max(1)),
                    dir: p,
                });
            }
        } else if depth < 3 {
            visit(&p, depth + 1, out);
        }
    }
}

/// Unpack a `.streamDeckProfile` / `.streamDeckProfilesBackup` into a fresh temp folder.
pub fn unpack(archive: &Path) -> Result<PathBuf, String> {
    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    let dir = std::env::temp_dir().join(format!("bismuth-import-{}", crate::profile::new_id()));
    zip.extract(&dir).map_err(|e| e.to_string())?;
    // A single-profile export may be the bare tree without the `.sdProfile` folder.
    if scan(&dir).is_empty() && dir.join("manifest.json").is_file() {
        let wrapped = dir.join("export.sdProfile");
        std::fs::create_dir_all(&wrapped).map_err(|e| e.to_string())?;
        for e in std::fs::read_dir(&dir).map_err(|e| e.to_string())?.flatten() {
            if e.path() != wrapped {
                std::fs::rename(e.path(), wrapped.join(e.file_name())).map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(dir)
}

/// Convert profiles. `names` maps Elgato profile UUIDs to names (for profile switches).
pub fn import(found: &[Found], layout: KeyLayout, icons: &Path) -> (Vec<Profile>, Report) {
    let names: HashMap<String, String> = found.iter().map(|f| (f.uuid.clone(), f.name.clone())).collect();
    let mut report = Report::default();
    let mut out = Vec::new();
    for f in found {
        match import_one(f, layout, icons, &names) {
            Ok((p, r)) => {
                out.push(p);
                report.profiles.push(r);
            }
            Err(e) => report.errors.push(format!("{}: {e}", f.name)),
        }
    }
    (out, report)
}

struct Ctx<'a> {
    layout: KeyLayout,
    icons: &'a Path,
    names: &'a HashMap<String, String>,
    /// Elgato page UUID (lower case) → Bismuth page id.
    page_ids: HashMap<String, u32>,
    uuid: String,
    report: ProfileReport,
}

fn page_dirs(profile_dir: &Path) -> HashMap<String, PathBuf> {
    let mut m = HashMap::new();
    if let Ok(rd) = std::fs::read_dir(profile_dir.join("Profiles")) {
        for e in rd.flatten() {
            if e.path().join("manifest.json").is_file() {
                m.insert(e.file_name().to_string_lossy().to_lowercase(), e.path());
            }
        }
    }
    m
}

fn import_one(f: &Found, layout: KeyLayout, icons: &Path, names: &HashMap<String, String>) -> Result<(Profile, ProfileReport), String> {
    let m = read_json(&f.dir.join("manifest.json"))?;
    let dirs = page_dirs(&f.dir);
    let listed: Vec<String> = m["Pages"]["Pages"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).map(str::to_lowercase).collect()).unwrap_or_default();
    let mut normal: Vec<String> = listed.into_iter().filter(|p| dirs.contains_key(p)).collect();
    if normal.is_empty()
        && let Some(d) = m["Pages"]["Default"].as_str().map(str::to_lowercase).filter(|d| dirs.contains_key(d))
    {
        normal.push(d);
    }
    // Every other page folder is a folder page (reached through "Open Folder").
    let mut folders: Vec<String> = dirs.keys().filter(|k| !normal.contains(k) && Some(k.as_str()) != m["Pages"]["Default"].as_str()).cloned().collect();
    folders.sort();

    let mut cx = Ctx {
        layout,
        icons,
        names,
        page_ids: HashMap::new(),
        uuid: f.uuid.clone(),
        report: ProfileReport { name: f.name.clone(), ..Default::default() },
    };
    for (i, p) in normal.iter().chain(folders.iter()).enumerate() {
        cx.page_ids.insert(p.clone(), i as u32 + 1);
    }

    let mut profile = Profile::new(f.name.clone(), layout.key_count());
    profile.pages.clear();
    if let Some(app) = m["AppIdentifier"].as_str().filter(|a| *a != "*" && !a.is_empty()) {
        let exe = app.rsplit(['\\', '/']).next().unwrap_or(app).to_lowercase();
        profile.apps.push(exe);
    }
    for (n, uuid) in normal.iter().enumerate() {
        let place = format!("{} {}", tr("page.label"), n + 1);
        profile.pages.push(import_page(&mut cx, &dirs[uuid], uuid, false, &place)?);
    }
    for uuid in &folders {
        let page = import_page(&mut cx, &dirs[uuid], uuid, true, tr("action.folder"))?;
        // Only keep folders that contain something besides "back".
        if page.keys.iter().flatten().any(|k| k.action != actions::BACK) {
            profile.pages.push(page);
        }
    }
    if profile.pages.is_empty() {
        profile.pages.push(Page::new(1, layout.key_count()));
    }
    // Folder keys whose page was dropped become plain placeholders.
    let ids: Vec<u32> = profile.pages.iter().map(|p| p.id).collect();
    for page in &mut profile.pages {
        for k in page.keys.iter_mut().flatten() {
            if k.action == actions::FOLDER && k.folder_id().is_none_or(|id| !ids.contains(&id)) {
                k.action = actions::PLACEHOLDER.into();
            }
        }
    }
    profile.fit(layout.key_count());
    Ok((profile, cx.report))
}

fn import_page(cx: &mut Ctx, dir: &Path, uuid: &str, folder: bool, place: &str) -> Result<Page, String> {
    let m = read_json(&dir.join("manifest.json"))?;
    let mut page = Page::new(cx.page_ids[uuid], cx.layout.key_count());
    page.folder = folder;
    page.name = m["Name"].as_str().filter(|s| !s.is_empty()).unwrap_or(place).to_owned();
    let controllers = m["Controllers"].as_array().cloned().unwrap_or_default();
    for c in controllers {
        if c["Type"].as_str().is_some_and(|t| t != "Keypad") {
            cx.report.skipped.push(Entry { place: place.to_owned(), what: format!("{} ({})", tr("import.controller"), c["Type"].as_str().unwrap_or("?")) });
            continue;
        }
        let Some(actions) = c["Actions"].as_object() else { continue };
        let mut keys: Vec<(&String, &Value)> = actions.iter().collect();
        keys.sort_by_key(|(k, _)| k.as_str());
        for (pos, a) in keys {
            let mut it = pos.split(',').map(|n| n.trim().parse::<usize>());
            let (Some(Ok(col)), Some(Ok(row))) = (it.next(), it.next()) else { continue };
            let here = format!("{place} · {} {} · {} {}", tr("inspector.row"), row + 1, tr("inspector.col"), col + 1);
            if col >= cx.layout.cols as usize || row >= cx.layout.rows as usize {
                cx.report.skipped.push(Entry { place: here, what: action_label(a) });
                continue;
            }
            let key = convert_key(cx, dir, a, &here);
            page.keys[row * cx.layout.cols as usize + col] = Some(key);
            cx.report.keys += 1;
        }
    }
    Ok(page)
}

fn action_label(a: &Value) -> String {
    let name = a["Plugin"]["Name"].as_str().or(a["Name"].as_str()).unwrap_or("?");
    format!("{name} ({})", a["UUID"].as_str().unwrap_or("?"))
}

/// What an Elgato action becomes.
enum Conv {
    Exact(String, String),
    /// Mapped, but not identical (note for the report).
    Approx(String, String, &'static str),
    Multi(Vec<Step>),
    Toggle(Vec<Step>),
    Unknown,
}

fn convert_key(cx: &mut Ctx, dir: &Path, a: &Value, here: &str) -> KeyConfig {
    let conv = convert(cx, a, here);
    let mut k = match conv {
        Conv::Exact(id, param) => KeyConfig { param, ..KeyConfig::for_action(&id) },
        Conv::Approx(id, param, note) => {
            cx.report.approximated.push(Entry { place: here.to_owned(), what: format!("{} → {}", action_label(a), tr(note)) });
            KeyConfig { param, ..KeyConfig::for_action(&id) }
        }
        Conv::Multi(steps) => KeyConfig { steps, ..KeyConfig::for_action(actions::MULTI) },
        Conv::Toggle(steps) => KeyConfig { steps, ..KeyConfig::for_action(actions::TOGGLE) },
        Conv::Unknown => {
            cx.report.placeholders.push(Entry { place: here.to_owned(), what: action_label(a) });
            KeyConfig { param: a["UUID"].as_str().unwrap_or("").to_owned(), ..KeyConfig::for_action(actions::PLACEHOLDER) }
        }
    };
    k.background = [0, 0, 0];
    let states = a["States"].as_array().cloned().unwrap_or_default();
    let idx = a["State"].as_u64().unwrap_or(0) as usize;
    let state = states.get(idx).or(states.first()).cloned().unwrap_or(Value::Null);
    if let Some(img) = state["Image"].as_str().and_then(|i| copy_image(cx, dir, i)) {
        k.image = img;
        k.image_fill = true;
        k.icon.clear();
    }
    if state["ShowTitle"].as_bool() != Some(false)
        && let Some(t) = state["Title"].as_str()
    {
        k.title = t.trim().to_owned();
    }
    if k.image.is_empty() && k.title.is_empty() && k.action == actions::PLACEHOLDER {
        k.title = a["Name"].as_str().unwrap_or("").to_owned();
    }
    if let Some(c) = state["TitleColor"].as_str().and_then(parse_hex) {
        k.foreground = c;
    }
    // Toggle: the second state's look.
    if k.action == actions::TOGGLE
        && let Some(s2) = states.get(1)
    {
        k.alt_title = s2["Title"].as_str().unwrap_or(&k.title).to_owned();
        k.alt_icon = k.icon.clone();
    }
    k
}

fn copy_image(cx: &Ctx, page_dir: &Path, rel: &str) -> Option<String> {
    let rel = rel.replace('\\', "/");
    // Paths are relative to the page folder (or, rarely, the profile folder).
    let src = [page_dir.join(&rel), page_dir.parent()?.parent()?.join(&rel)].into_iter().find(|p| p.is_file())?;
    let name = format!("{}-{}", cx.uuid, src.file_name()?.to_string_lossy());
    let dst = cx.icons.join("elgato").join(name);
    std::fs::create_dir_all(dst.parent()?).ok()?;
    std::fs::copy(&src, &dst).ok()?;
    Some(dst.to_string_lossy().into_owned())
}

fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let h = s.strip_prefix('#')?;
    if h.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(h, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

const MEDIA: [&str; 6] = ["media.play_pause", "media.next", "media.prev", "media.mute", "media.vol_up", "media.vol_down"];

fn convert(cx: &mut Ctx, a: &Value, here: &str) -> Conv {
    let s = &a["Settings"];
    let text = |k: &str| s[k].as_str().unwrap_or("").to_owned();
    match a["UUID"].as_str().unwrap_or("") {
        "com.elgato.streamdeck.system.hotkey" => {
            let keys: Vec<String> = s["Hotkeys"].as_array().into_iter().flatten().filter_map(hotkey).collect();
            match keys.len() {
                0 => Conv::Unknown,
                1 => match media_vk(&keys[0]) {
                    Some(id) => Conv::Exact(id.into(), String::new()),
                    None => Conv::Exact("sys.hotkey".into(), keys[0].clone()),
                },
                _ => Conv::Multi(keys.into_iter().map(|k| Step { action: "sys.hotkey".into(), param: k, delay_ms: 0 }).collect()),
            }
        }
        "com.elgato.streamdeck.system.text" => {
            let mut t = text("pastedText");
            if s["isSendingEnter"].as_bool() == Some(true) {
                t.push('\n');
            }
            Conv::Exact("sys.text".into(), t)
        }
        "com.elgato.streamdeck.system.openapp" => {
            let exec = if s["is_bundle"].as_bool() == Some(true) && !text("bundle_id").is_empty() {
                format!("shell:AppsFolder\\{}", text("bundle_id"))
            } else {
                text("exec")
            };
            let args = text("args");
            if exec.is_empty() {
                Conv::Unknown
            } else if args.trim().is_empty() {
                Conv::Exact(actions::OPEN_APP.into(), exec)
            } else {
                Conv::Exact("sys.command".into(), format!("start \"\" \"{exec}\" {args}"))
            }
        }
        "com.elgato.streamdeck.system.website" => Conv::Exact("sys.open_url".into(), text("path")),
        "com.elgato.streamdeck.system.multimedia" => {
            let i = s["actionIdx"].as_u64().unwrap_or(0) as usize;
            MEDIA.get(i).map_or(Conv::Unknown, |id| Conv::Exact((*id).into(), String::new()))
        }
        "com.elgato.streamdeck.multiactions.routine" => {
            let group = &a["Actions"][0]["Actions"];
            Conv::Multi(steps(cx, group, here))
        }
        "com.elgato.streamdeck.multiactions.routine2" => {
            let on = steps(cx, &a["Actions"][0]["Actions"], here);
            let off = steps(cx, &a["Actions"][1]["Actions"], here);
            if on.len() > 1 || off.len() > 1 {
                cx.report.approximated.push(Entry { place: here.to_owned(), what: tr("import.toggle_first").to_owned() });
            }
            Conv::Toggle(vec![on.into_iter().next().unwrap_or_default(), off.into_iter().next().unwrap_or_default()])
        }
        "com.elgato.streamdeck.profile.openchild" => {
            let target = text("ProfileUUID").to_lowercase();
            match cx.page_ids.get(&target) {
                Some(id) => Conv::Exact(actions::FOLDER.into(), id.to_string()),
                None => Conv::Unknown,
            }
        }
        "com.elgato.streamdeck.profile.backtoparent" => Conv::Exact(actions::BACK.into(), String::new()),
        "com.elgato.streamdeck.profile.rotate" => match cx.names.get(&text("ProfileUUID").to_lowercase()) {
            Some(name) => Conv::Exact("nav.profile".into(), name.clone()),
            None => Conv::Unknown,
        },
        "com.elgato.streamdeck.page.next" => Conv::Exact("nav.next_page".into(), String::new()),
        "com.elgato.streamdeck.page.previous" => Conv::Exact("nav.prev_page".into(), String::new()),
        "com.elgato.clocks.action" => Conv::Approx("live.clock".into(), String::new(), "import.note.clock"),
        "com.elgato.spotify.player-control" => {
            let id = match s["multimediaCommand"].as_str().unwrap_or("playPause") {
                "nextTrack" => "media.next",
                "previousTrack" => "media.prev",
                _ => "media.play_pause",
            };
            Conv::Approx(id.into(), String::new(), "import.note.media_key")
        }
        _ => Conv::Unknown,
    }
}

/// Steps of a multi action; delays are folded into the following step.
fn steps(cx: &mut Ctx, group: &Value, here: &str) -> Vec<Step> {
    let mut out = Vec::new();
    let mut delay = 0u32;
    for (i, sub) in group.as_array().into_iter().flatten().enumerate() {
        if sub["UUID"].as_str() == Some("com.elgato.streamdeck.multiactions.delay") {
            delay = delay.saturating_add(sub["Settings"]["delay"].as_u64().unwrap_or(0).min(60_000) as u32);
            continue;
        }
        let place = format!("{here} · {} {}", tr("import.step"), i + 1);
        match convert(cx, sub, &place) {
            Conv::Exact(action, param) | Conv::Approx(action, param, _) => {
                out.push(Step { action, param, delay_ms: delay });
                delay = 0;
            }
            Conv::Multi(inner) => {
                for (j, mut s) in inner.into_iter().enumerate() {
                    if j == 0 {
                        s.delay_ms += delay;
                    }
                    out.push(s);
                }
                delay = 0;
            }
            Conv::Toggle(_) | Conv::Unknown => cx.report.placeholders.push(Entry { place, what: action_label(sub) }),
        }
    }
    out
}

/// One Elgato hotkey entry as `Ctrl+Shift+A`; `None` for unused slots.
fn hotkey(h: &Value) -> Option<String> {
    let vk = h["VKeyCode"].as_i64().filter(|v| *v > 0)?;
    let key = vk_name(vk as u32)?;
    let mut parts = Vec::new();
    for (flag, name) in [("KeyCtrl", "Ctrl"), ("KeyShift", "Shift"), ("KeyOption", "Alt"), ("KeyCmd", "Win")] {
        if h[flag].as_bool() == Some(true) {
            parts.push(name.to_owned());
        }
    }
    parts.push(key);
    Some(parts.join("+"))
}

/// Media virtual keys recorded as "hotkeys" are better imported as media actions.
fn media_vk(hotkey: &str) -> Option<&'static str> {
    match hotkey {
        "MediaPlayPause" => Some("media.play_pause"),
        "MediaNext" => Some("media.next"),
        "MediaPrev" => Some("media.prev"),
        "VolumeMute" => Some("media.mute"),
        "VolumeUp" => Some("media.vol_up"),
        "VolumeDown" => Some("media.vol_down"),
        _ => None,
    }
}

/// Windows virtual-key code → name understood by `actions::hotkey::parse`.
fn vk_name(vk: u32) -> Option<String> {
    Some(match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk)?.to_string(),
        0x60..=0x69 => char::from_u32(vk - 0x30)?.to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x08 => "Backspace".into(),
        0x09 => "Tab".into(),
        0x0D => "Enter".into(),
        0x1B => "Esc".into(),
        0x20 => "Space".into(),
        0x21 => "PageUp".into(),
        0x22 => "PageDown".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2C => "Print".into(),
        0x2D => "Insert".into(),
        0x2E => "Delete".into(),
        0x6A => "*".into(),
        0x6B | 0xBB => "+".into(),
        0x6D | 0xBD => "-".into(),
        0x6E | 0xBE => ".".into(),
        0x6F => "/".into(),
        0xBC => ",".into(),
        0xAD => "VolumeMute".into(),
        0xAE => "VolumeDown".into(),
        0xAF => "VolumeUp".into(),
        0xB0 => "MediaNext".into(),
        0xB1 => "MediaPrev".into(),
        0xB3 => "MediaPlayPause".into(),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MK2: KeyLayout = KeyLayout { rows: 3, cols: 5, key_size: 72 };

    fn write(path: &Path, v: &Value) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, serde_json::to_vec(v).unwrap()).unwrap();
    }

    /// A small profile modelled on the real files: hotkey, multi action with delay,
    /// folder, an unknown plugin and a key outside the layout.
    fn fixture() -> PathBuf {
        let root = std::env::temp_dir().join(format!("bismuth-elgato-{}", crate::profile::new_id()));
        let prof = root.join("AAAA.sdProfile");
        write(&prof.join("manifest.json"), &json!({
            "AppIdentifier": "C:\\Apps\\OBS64.exe", "Device": {"Model": MODEL_MK2}, "Name": "Stream",
            "Pages": {"Current": "p1", "Default": "p0", "Pages": ["p1"]}, "Version": "3.0"
        }));
        write(&prof.join("Profiles/P1/manifest.json"), &json!({"Controllers": [{"Type": "Keypad", "Actions": {
            "0,0": {"UUID": "com.elgato.streamdeck.system.hotkey", "Settings": {"Hotkeys": [
                {"KeyCtrl": true, "KeyShift": true, "VKeyCode": 65}, {"VKeyCode": -1}]},
                "States": [{"Title": "Grab", "TitleColor": "#ff0000", "Image": "Images/A.png"}], "State": 0},
            "1,0": {"UUID": "com.elgato.streamdeck.multiactions.routine", "States": [{}], "Actions": [{"Actions": [
                {"UUID": "com.elgato.streamdeck.system.text", "Settings": {"pastedText": "hi", "isSendingEnter": true}},
                {"UUID": "com.elgato.streamdeck.multiactions.delay", "Settings": {"delay": 500}},
                {"UUID": "com.elgato.streamdeck.system.website", "Settings": {"path": "https://x.org"}},
                {"UUID": "com.corsair.icue.cooling", "Plugin": {"Name": "iCUE"}}]}, {"Actions": []}]},
            "2,1": {"UUID": "com.elgato.streamdeck.profile.openchild", "Settings": {"ProfileUUID": "F1"}, "States": [{}]},
            "3,2": {"UUID": "com.elgato.zoom.mute", "Name": "Mute", "Plugin": {"Name": "Zoom"}, "States": [{}, {}]},
            "7,0": {"UUID": "com.elgato.streamdeck.system.multimedia", "States": [{}]}
        }}], "Name": ""}));
        let png = prof.join("Profiles/P1/Images/A.png");
        std::fs::create_dir_all(png.parent().unwrap()).unwrap();
        image::RgbImage::from_pixel(8, 8, image::Rgb([0, 255, 0])).save(&png).unwrap();
        write(&prof.join("Profiles/F1/manifest.json"), &json!({"Controllers": [{"Type": "Keypad", "Actions": {
            "0,0": {"UUID": "com.elgato.streamdeck.profile.backtoparent", "States": [{}]},
            "1,0": {"UUID": "com.elgato.streamdeck.system.multimedia", "Settings": {"actionIdx": 1}, "States": [{}]}
        }}]}));
        write(&prof.join("Profiles/P0/manifest.json"), &json!({"Controllers": [{"Type": "Keypad", "Actions": {}}]}));
        root
    }

    #[test]
    fn imports_fixture() {
        let root = fixture();
        let found = scan(&root);
        assert_eq!(found.len(), 1);
        assert!(found[0].is_mk2());
        let icons = root.join("icons");
        let (profiles, report) = import(&found, MK2, &icons);
        let p = &profiles[0];
        assert_eq!(p.name, "Stream");
        assert_eq!(p.apps, ["obs64.exe"]);
        assert_eq!(p.tab_pages().len(), 1);

        let k = p.key(0, 0).unwrap();
        assert_eq!((k.action.as_str(), k.param.as_str()), ("sys.hotkey", "Ctrl+Shift+A"));
        assert_eq!(k.title, "Grab");
        assert_eq!(k.foreground, [255, 0, 0]);
        assert!(k.image_fill && Path::new(&k.image).is_file());

        let m = p.key(0, 1).unwrap();
        assert_eq!(m.action, actions::MULTI);
        assert_eq!(m.steps.len(), 2);
        assert_eq!(m.steps[0].param, "hi\n");
        assert_eq!((m.steps[1].action.as_str(), m.steps[1].delay_ms), ("sys.open_url", 500));

        let folder = p.key(0, 5 + 2).unwrap();
        let fp = p.page_index(folder.folder_id().unwrap()).unwrap();
        assert!(p.pages[fp].folder);
        assert_eq!(p.key(fp, 1).unwrap().action, "media.next");

        assert_eq!(p.key(0, 2 * 5 + 3).unwrap().action, actions::PLACEHOLDER);
        let r = &report.profiles[0];
        assert_eq!(r.placeholders.len(), 2, "{:?}", r.placeholders); // zoom key + iCUE step
        assert_eq!(r.skipped.len(), 1); // column 7 does not exist on the MK.2
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn hotkey_names() {
        assert_eq!(hotkey(&json!({"KeyOption": true, "VKeyCode": 0x73})).as_deref(), Some("Alt+F4"));
        assert_eq!(hotkey(&json!({"VKeyCode": -1})), None);
        assert_eq!(hotkey(&json!({"VKeyCode": 0xB3})).as_deref().and_then(media_vk), Some("media.play_pause"));
        for k in ["Ctrl+Shift+A", "Alt+F4", "Win+Left", "PageUp", "Ctrl+."] {
            assert!(crate::actions::hotkey::parse(k).is_ok(), "{k}");
        }
    }

    /// Reads the real Elgato folders when present (run with `--ignored`).
    #[test]
    #[ignore]
    fn imports_installed_profiles() {
        let found = scan_installed();
        let (profiles, report) = import(&found, MK2, &std::env::temp_dir().join("bismuth-elgato-icons"));
        for r in &report.profiles {
            println!("{}: {} keys, {} approx, {} placeholders, {} skipped", r.name, r.keys, r.approximated.len(), r.placeholders.len(), r.skipped.len());
        }
        assert!(report.errors.is_empty(), "{:?}", report.errors);
        assert_eq!(profiles.len(), found.len());
    }
}
