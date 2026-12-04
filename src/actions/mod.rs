//! Actions: the catalog shown in the sidebar, and what a key press does.
//!
//! Every action implements [`Action`]. A press yields [`Effect`]s: UI/device effects
//! (pages, profiles, brightness) are applied by the app; OS effects ([`OsTask`]) run on
//! the executor thread (`platform::Executor`) so the UI never blocks.

pub mod hotkey;
pub mod live;
pub mod plugins;

use crate::i18n::tr;
use crate::profile::{KeyConfig, Step};
use crate::theme::icons;

pub const FOLDER: &str = "nav.folder";
pub const BACK: &str = "nav.back";
pub const MULTI: &str = "multi.sequence";
pub const TOGGLE: &str = "multi.toggle";
pub const OPEN_APP: &str = "sys.open_app";
pub const COUNTER: &str = "live.counter";
pub const STOPWATCH: &str = "live.stopwatch";
pub const COUNTDOWN: &str = "live.countdown";
/// Long-press threshold for hold actions.
pub const HOLD_MS: u64 = 500;
/// Imported action Bismuth cannot run; `param` keeps the original action id.
pub const PLACEHOLDER: &str = "other.placeholder";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Navigation,
    System,
    Media,
    Multi,
    Soundboard,
    Device,
    Live,
}

impl Category {
    pub const ALL: [Category; 7] = [
        Category::Navigation,
        Category::System,
        Category::Media,
        Category::Multi,
        Category::Soundboard,
        Category::Device,
        Category::Live,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Category::Navigation => tr("category.navigation"),
            Category::System => tr("category.system"),
            Category::Media => tr("category.media"),
            Category::Multi => tr("category.multi"),
            Category::Soundboard => tr("category.soundboard"),
            Category::Device => tr("category.device"),
            Category::Live => tr("category.live"),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Category::Navigation => icons::LAYERS,
            Category::System => icons::MONITOR,
            Category::Media => icons::MUSIC,
            Category::Multi => icons::LIST_ORDERED,
            Category::Soundboard => icons::AUDIO_LINES,
            Category::Device => icons::GRID_3X3,
            Category::Live => icons::CLOCK,
        }
    }
}

/// What the single action parameter means (shown as a labelled input in the inspector).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Param {
    Page,
    Profile,
    Path,
    Url,
    Hotkey,
    Text,
    Command,
    Sound,
    Percent,
    Request,
    App,
    Plugin,
    Duration,
}

impl Param {
    pub fn label(self) -> &'static str {
        match self {
            Param::Page => tr("param.page"),
            Param::Profile => tr("param.profile"),
            Param::Path => tr("param.path"),
            Param::Url => tr("param.url"),
            Param::Hotkey => tr("param.hotkey"),
            Param::Text => tr("param.text"),
            Param::Command => tr("param.command"),
            Param::Sound => tr("param.sound"),
            Param::Percent => tr("param.percent"),
            Param::Request => tr("param.request"),
            Param::App => tr("param.app"),
            Param::Plugin => tr("param.plugin"),
            Param::Duration => tr("param.duration"),
        }
    }
    pub fn placeholder(self) -> &'static str {
        match self {
            Param::Page => "2",
            Param::Profile => tr("param.profile.placeholder"),
            Param::Path => tr("param.path.placeholder"),
            Param::Url => "https://",
            Param::Hotkey => "Ctrl+Shift+M",
            Param::Text => tr("param.text.placeholder"),
            Param::Command => tr("param.command.placeholder"),
            Param::Sound => tr("param.sound.placeholder"),
            Param::Percent => "50",
            Param::App => "Spotify",
            Param::Plugin => "weather/temp Berlin",
            Param::Request => "POST https://… {\"on\":true}",
            Param::Duration => "5:00",
        }
    }
    /// Whether a file picker button makes sense next to the input.
    pub fn is_file(self) -> bool {
        matches!(self, Param::Path | Param::Sound)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionDef {
    pub id: &'static str,
    pub category: Category,
    name_key: &'static str,
    pub icon: &'static str,
    pub param: Option<Param>,
}

impl ActionDef {
    pub fn name(&self) -> &'static str {
        tr(self.name_key)
    }
    /// Can be a step of a multi action / toggle (no nesting, no folders).
    pub fn is_step(&self) -> bool {
        !matches!(self.id, FOLDER | BACK | MULTI | TOGGLE | PLACEHOLDER) && self.category != Category::Live
    }
    /// Shown in the sidebar (the back key is created automatically inside folders).
    pub fn in_sidebar(&self) -> bool {
        self.id != BACK && self.id != PLACEHOLDER
    }
}

const fn def(
    id: &'static str,
    category: Category,
    name_key: &'static str,
    icon: &'static str,
    param: Option<Param>,
) -> ActionDef {
    ActionDef {
        id,
        category,
        name_key,
        icon,
        param,
    }
}

pub const CATALOG: &[ActionDef] = &[
    def(
        "nav.next_page",
        Category::Navigation,
        "action.next_page",
        icons::ARROW_RIGHT,
        None,
    ),
    def(
        "nav.prev_page",
        Category::Navigation,
        "action.prev_page",
        icons::ARROW_LEFT,
        None,
    ),
    def(
        "nav.goto_page",
        Category::Navigation,
        "action.goto_page",
        icons::LAYERS,
        Some(Param::Page),
    ),
    def(
        FOLDER,
        Category::Navigation,
        "action.folder",
        icons::FOLDER,
        None,
    ),
    def(
        BACK,
        Category::Navigation,
        "action.back",
        icons::ARROW_LEFT,
        None,
    ),
    def("nav.first_page", Category::Navigation, "action.first_page", icons::HOUSE, None),
    def("nav.next_profile", Category::Navigation, "action.next_profile", icons::ARROW_LEFT_RIGHT, None),
    def(
        "nav.profile",
        Category::Navigation,
        "action.switch_profile",
        icons::USER,
        Some(Param::Profile),
    ),
    def(
        OPEN_APP,
        Category::System,
        "action.open_app",
        icons::APP_WINDOW,
        Some(Param::Path),
    ),
    def(
        "sys.open_url",
        Category::System,
        "action.open_url",
        icons::GLOBE,
        Some(Param::Url),
    ),
    def(
        "sys.hotkey",
        Category::System,
        "action.hotkey",
        icons::KEYBOARD,
        Some(Param::Hotkey),
    ),
    def(
        "sys.text",
        Category::System,
        "action.text",
        icons::TYPE,
        Some(Param::Text),
    ),
    def(
        "sys.command",
        Category::System,
        "action.command",
        icons::TERMINAL,
        Some(Param::Command),
    ),
    def("sys.http", Category::System, "action.http", icons::WEBHOOK, Some(Param::Request)),
    def("sys.screenshot", Category::System, "action.screenshot", icons::SCAN, None),
    def("sys.lock", Category::System, "action.lock", icons::LOCK, None),
    def("sys.sleep", Category::System, "action.sleep", icons::MOON, None),
    def(
        "media.play_pause",
        Category::Media,
        "action.play_pause",
        icons::PLAY,
        None,
    ),
    def("media.stop", Category::Media, "action.stop", icons::SQUARE_STOP, None),
    def(
        "media.next",
        Category::Media,
        "action.next_track",
        icons::SKIP_FORWARD,
        None,
    ),
    def(
        "media.prev",
        Category::Media,
        "action.prev_track",
        icons::SKIP_BACK,
        None,
    ),
    def(
        "media.vol_up",
        Category::Media,
        "action.volume_up",
        icons::VOLUME_2,
        None,
    ),
    def(
        "media.vol_down",
        Category::Media,
        "action.volume_down",
        icons::VOLUME_1,
        None,
    ),
    def(
        "media.mute",
        Category::Media,
        "action.mute",
        icons::VOLUME_X,
        None,
    ),
    def(
        "media.mic_mute",
        Category::Media,
        "action.mic_mute",
        icons::MIC_OFF,
        None,
    ),
    def("media.vol_set", Category::Media, "action.vol_set", icons::VOLUME_2, Some(Param::Percent)),
    def("audio.app_up", Category::Media, "action.app_up", icons::VOLUME_2, Some(Param::App)),
    def("audio.app_down", Category::Media, "action.app_down", icons::VOLUME_1, Some(Param::App)),
    def("audio.app_mute", Category::Media, "action.app_mute", icons::VOLUME_X, Some(Param::App)),
    def(
        MULTI,
        Category::Multi,
        "action.multi",
        icons::LIST_ORDERED,
        None,
    ),
    def(
        TOGGLE,
        Category::Multi,
        "action.toggle",
        icons::TOGGLE_RIGHT,
        None,
    ),
    def(
        "sound.play",
        Category::Soundboard,
        "action.sound_play",
        icons::AUDIO_LINES,
        Some(Param::Sound),
    ),
    def(
        "sound.stop",
        Category::Soundboard,
        "action.sound_stop",
        icons::SQUARE,
        None,
    ),
    def(
        "dev.brightness_up",
        Category::Device,
        "action.brightness_up",
        icons::SUN_MEDIUM,
        None,
    ),
    def(
        "dev.brightness_down",
        Category::Device,
        "action.brightness_down",
        icons::SUN_DIM,
        None,
    ),
    def("dev.brightness_set", Category::Device, "action.brightness_set", icons::SUN, Some(Param::Percent)),
    def("dev.screen_off", Category::Device, "action.screen_off", icons::MONITOR_OFF, None),
    def(
        "live.clock",
        Category::Live,
        "action.clock",
        icons::CLOCK,
        None,
    ),
    def("live.cpu", Category::Live, "action.cpu", icons::CPU, None),
    def(
        "live.ram",
        Category::Live,
        "action.ram",
        icons::MEMORY_STICK,
        None,
    ),
    def("live.date", Category::Live, "action.date", icons::CALENDAR, None),
    def("live.disk", Category::Live, "action.disk", icons::HARD_DRIVE, None),
    def("live.net_down", Category::Live, "action.net_down", icons::DOWNLOAD, None),
    def("live.net_up", Category::Live, "action.net_up", icons::UPLOAD, None),
    def("live.camera", Category::Live, "action.camera", icons::VIDEO, None),
    def("live.uptime", Category::Live, "action.uptime", icons::CLOCK_ARROW_UP, None),
    def(COUNTER, Category::Live, "action.counter", icons::HASH, None),
    def(STOPWATCH, Category::Live, "action.stopwatch", icons::TIMER, None),
    def(COUNTDOWN, Category::Live, "action.countdown", icons::HOURGLASS, Some(Param::Duration)),
    def("sys.open_folder", Category::System, "action.open_folder", icons::FOLDER_OPEN, Some(Param::Path)),
    def("win.minimize", Category::System, "action.win_min", icons::MINIMIZE, None),
    def("win.maximize", Category::System, "action.win_max", icons::MAXIMIZE, None),
    def("plugin.run", Category::System, "action.plugin", icons::PUZZLE, Some(Param::Plugin)),
    def(PLACEHOLDER, Category::System, "action.placeholder", icons::SQUARE_DASHED, None),
];

pub fn find(id: &str) -> Option<&'static ActionDef> {
    CATALOG.iter().find(|a| a.id == id)
}

pub fn in_category(c: Category) -> impl Iterator<Item = &'static ActionDef> {
    CATALOG
        .iter()
        .filter(move |a| a.category == c && a.in_sidebar())
}

/// Media keys sent through the OS input layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKey {
    PlayPause,
    Next,
    Prev,
    VolumeUp,
    VolumeDown,
    Mute,
    MicMute,
    Stop,
}

/// Work done outside the UI thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OsTask {
    OpenApp(String),
    OpenUrl(String),
    Command(String),
    Hotkey(String),
    Text(String),
    Media(MediaKey),
    PlaySound(String),
    StopSounds,
    /// `[METHOD ]URL[ BODY]`
    Http(String),
    Screenshot,
    Lock,
    Sleep,
    /// App name, change in percent points.
    AppVolume(String, i8),
    AppMute(String),
    /// `plugin/action [param]`
    Plugin(String),
    /// true = maximize / restore, false = minimize.
    Window(bool),
    SetVolume(u8),
}

/// What a key press asks the app to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    NextPage,
    PrevPage,
    /// 0-based index among the normal pages.
    GotoPage(usize),
    OpenFolder(u32),
    Back,
    Profile(String),
    Brightness(i8),
    SetBrightness(u8),
    ScreenOff,
    FirstPage,
    NextProfile,
    /// Counter +1, stopwatch / countdown start-stop on the pressed key.
    Tick,
    /// Reset the pressed key's counter or timer (default hold action of those keys).
    Reset,
    /// Flip the pressed toggle key's state.
    Toggle,
    /// OS tasks with a delay (ms) before each, run in order on the executor.
    Os(Vec<(u32, OsTask)>),
}

/// What a press knows about its key.
pub struct Press<'a> {
    pub param: &'a str,
    pub steps: &'a [Step],
    pub state: bool,
}

impl<'a> Press<'a> {
    pub fn of(k: &'a KeyConfig) -> Self {
        Self {
            param: &k.param,
            steps: &k.steps,
            state: k.state,
        }
    }
}

pub trait Action: Sync {
    fn press(&self, p: &Press) -> Vec<Effect>;
}

struct Multi;
struct Toggle;
struct Live;

fn os(task: OsTask) -> Vec<Effect> {
    vec![Effect::Os(vec![(0, task)])]
}

/// Effects of a single action id (used directly and for steps).
fn effects(id: &str, p: &Press) -> Vec<Effect> {
    let param = p.param.trim().to_owned();
    match id {
        "nav.next_page" => vec![Effect::NextPage],
        "nav.prev_page" => vec![Effect::PrevPage],
        "nav.goto_page" => param
            .parse::<usize>()
            .map(|n| vec![Effect::GotoPage(n.saturating_sub(1))])
            .unwrap_or_default(),
        FOLDER => param
            .parse()
            .map(|id| vec![Effect::OpenFolder(id)])
            .unwrap_or_default(),
        BACK => vec![Effect::Back],
        "nav.profile" if !param.is_empty() => vec![Effect::Profile(param)],
        "dev.brightness_up" => vec![Effect::Brightness(10)],
        "dev.brightness_down" => vec![Effect::Brightness(-10)],
        "dev.brightness_set" => param
            .trim_end_matches('%')
            .parse::<u8>()
            .map(|b| vec![Effect::SetBrightness(b.min(100))])
            .unwrap_or_default(),
        "dev.screen_off" => vec![Effect::ScreenOff],
        "nav.first_page" => vec![Effect::FirstPage],
        "nav.next_profile" => vec![Effect::NextProfile],
        COUNTER | STOPWATCH | COUNTDOWN => vec![Effect::Tick],
        "key.reset" => vec![Effect::Reset],
        _ => os_task(id, &param).map(os).unwrap_or_default(),
    }
}

fn os_task(id: &str, param: &str) -> Option<OsTask> {
    let need = |f: fn(String) -> OsTask| (!param.is_empty()).then(|| f(param.to_owned()));
    match id {
        OPEN_APP => need(OsTask::OpenApp),
        "sys.open_url" => need(OsTask::OpenUrl),
        "sys.command" => need(OsTask::Command),
        "sys.hotkey" => need(OsTask::Hotkey),
        "sys.text" => need(OsTask::Text),
        "sound.play" => need(OsTask::PlaySound),
        "sound.stop" => Some(OsTask::StopSounds),
        "sys.http" => need(OsTask::Http),
        "sys.screenshot" => Some(OsTask::Screenshot),
        "sys.lock" => Some(OsTask::Lock),
        "sys.sleep" => Some(OsTask::Sleep),
        "media.stop" => Some(OsTask::Media(MediaKey::Stop)),
        "media.play_pause" => Some(OsTask::Media(MediaKey::PlayPause)),
        "media.next" => Some(OsTask::Media(MediaKey::Next)),
        "media.prev" => Some(OsTask::Media(MediaKey::Prev)),
        "media.vol_up" => Some(OsTask::Media(MediaKey::VolumeUp)),
        "media.vol_down" => Some(OsTask::Media(MediaKey::VolumeDown)),
        "media.mute" => Some(OsTask::Media(MediaKey::Mute)),
        "media.mic_mute" => Some(OsTask::Media(MediaKey::MicMute)),
        "audio.app_up" => need(|a| OsTask::AppVolume(a, 5)),
        "audio.app_down" => need(|a| OsTask::AppVolume(a, -5)),
        "audio.app_mute" => need(OsTask::AppMute),
        "plugin.run" => need(OsTask::Plugin),
        "sys.open_folder" => need(OsTask::OpenUrl),
        "win.minimize" => Some(OsTask::Window(false)),
        "win.maximize" => Some(OsTask::Window(true)),
        "media.vol_set" => param.trim_end_matches('%').trim().parse::<u8>().ok().map(|p| OsTask::SetVolume(p.min(100))),
        _ => None,
    }
}

/// Run steps in order. UI effects apply at once; OS tasks keep their delays and order.
fn run_steps(steps: &[Step]) -> Vec<Effect> {
    let mut out = Vec::new();
    let mut seq = Vec::new();
    let mut pending_delay = 0u32;
    for s in steps {
        let Some(def) = find(&s.action).filter(|d| d.is_step()) else {
            continue;
        };
        pending_delay = pending_delay.saturating_add(s.delay_ms);
        let press = Press {
            param: &s.param,
            steps: &[],
            state: false,
        };
        for e in effects(def.id, &press) {
            match e {
                Effect::Os(tasks) => {
                    for (d, t) in tasks {
                        seq.push((pending_delay + d, t));
                        pending_delay = 0;
                    }
                }
                other => out.push(other),
            }
        }
    }
    if !seq.is_empty() {
        out.push(Effect::Os(seq));
    }
    out
}

impl Action for Multi {
    fn press(&self, p: &Press) -> Vec<Effect> {
        run_steps(p.steps)
    }
}

impl Action for Toggle {
    fn press(&self, p: &Press) -> Vec<Effect> {
        // Off → on runs the first step, on → off the second.
        let step = p.steps.get(usize::from(p.state));
        let mut out = run_steps(step.map(std::slice::from_ref).unwrap_or_default());
        out.push(Effect::Toggle);
        out
    }
}

impl Action for Live {
    fn press(&self, _p: &Press) -> Vec<Effect> {
        Vec::new()
    }
}

struct ById(&'static str);

impl Action for ById {
    fn press(&self, p: &Press) -> Vec<Effect> {
        effects(self.0, p)
    }
}

/// What holding a key does: its own hold step, else a reset for counters and timers.
pub fn hold(k: &KeyConfig) -> Option<Vec<Effect>> {
    if let Some(step) = k.hold.as_ref().filter(|s| !s.action.is_empty()) {
        return Some(run_steps(std::slice::from_ref(step)));
    }
    matches!(k.action.as_str(), COUNTER | STOPWATCH | COUNTDOWN).then(|| vec![Effect::Reset])
}

/// Parses `5:00`, `90`, `1:30:00` into seconds.
pub fn parse_duration(s: &str) -> Option<u64> {
    s.trim().split(':').try_fold(0u64, |acc, part| Some(acc * 60 + part.trim().parse::<u64>().ok()?))
}

/// What pressing a key with this action does.
pub fn press(k: &KeyConfig) -> Vec<Effect> {
    let p = Press::of(k);
    let action: &dyn Action = match k.action.as_str() {
        MULTI => &Multi,
        TOGGLE => &Toggle,
        COUNTER | STOPWATCH | COUNTDOWN => return effects(&k.action, &p),
        id if id.starts_with("live.") => &Live,
        _ => {
            let Some(def) = find(&k.action) else {
                return Vec::new();
            };
            return ById(def.id).press(&p);
        }
    };
    action.press(&p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_unique_and_every_category_used() {
        let mut ids: Vec<_> = CATALOG.iter().map(|a| a.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), CATALOG.len());
        for c in Category::ALL {
            assert!(in_category(c).next().is_some(), "{c:?} empty");
        }
    }

    #[test]
    fn names_are_translated() {
        for a in CATALOG {
            assert!(
                crate::i18n::STRINGS
                    .iter()
                    .any(|(k, _, _)| *k == a.name_key),
                "{}",
                a.name_key
            );
        }
    }

    fn key(action: &str, param: &str) -> KeyConfig {
        KeyConfig {
            param: param.into(),
            ..KeyConfig::for_action(action)
        }
    }

    #[test]
    fn simple_presses() {
        assert_eq!(press(&key("nav.goto_page", "3")), vec![Effect::GotoPage(2)]);
        assert_eq!(
            press(&key("sys.open_url", " https://x.org ")),
            vec![Effect::Os(vec![(
                0,
                OsTask::OpenUrl("https://x.org".into())
            )])]
        );
        assert!(
            press(&key("sys.hotkey", "")).is_empty(),
            "empty param does nothing"
        );
        assert!(press(&key("live.clock", "")).is_empty());
        assert!(press(&key("does.not.exist", "")).is_empty());
    }

    #[test]
    fn new_actions() {
        assert_eq!(press(&key("dev.brightness_set", "70%")), vec![Effect::SetBrightness(70)]);
        assert_eq!(press(&key(COUNTER, "")), vec![Effect::Tick]);
        assert_eq!(hold(&key(STOPWATCH, "")), Some(vec![Effect::Reset]));
        assert_eq!(hold(&key("media.mute", "")), None);
        let mut k = key("media.mute", "");
        k.hold = Some(Step { action: "sys.lock".into(), ..Default::default() });
        assert_eq!(hold(&k), Some(vec![Effect::Os(vec![(0, OsTask::Lock)])]));
        assert_eq!(parse_duration("1:30"), Some(90));
        assert_eq!(parse_duration("x"), None);
    }

    #[test]
    fn multi_keeps_order_and_delays() {
        let mut k = key(MULTI, "");
        k.steps = vec![
            Step {
                action: "sys.hotkey".into(),
                param: "Ctrl+C".into(),
                delay_ms: 0,
            },
            Step {
                action: "nav.next_page".into(),
                param: String::new(),
                delay_ms: 100,
            },
            Step {
                action: "sys.text".into(),
                param: "hi".into(),
                delay_ms: 50,
            },
            Step {
                action: MULTI.into(),
                param: String::new(),
                delay_ms: 0,
            }, // no nesting
        ];
        assert_eq!(
            press(&k),
            vec![
                Effect::NextPage,
                Effect::Os(vec![
                    (0, OsTask::Hotkey("Ctrl+C".into())),
                    (150, OsTask::Text("hi".into()))
                ])
            ]
        );
    }

    #[test]
    fn toggle_alternates_steps() {
        let mut k = key(TOGGLE, "");
        k.steps = vec![
            Step {
                action: "media.mute".into(),
                ..Default::default()
            },
            Step {
                action: "media.play_pause".into(),
                ..Default::default()
            },
        ];
        assert_eq!(
            press(&k),
            vec![
                Effect::Os(vec![(0, OsTask::Media(MediaKey::Mute))]),
                Effect::Toggle
            ]
        );
        k.state = true;
        assert_eq!(
            press(&k),
            vec![
                Effect::Os(vec![(0, OsTask::Media(MediaKey::PlayPause))]),
                Effect::Toggle
            ]
        );
    }
}
