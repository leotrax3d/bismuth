//! Action catalog. Phase 2 only describes actions (for the sidebar and inspector);
//! execution follows in phase 3. Page navigation already works because it is pure UI state.

use crate::i18n::tr;
use crate::theme::icons;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Navigation,
    System,
    Media,
    Device,
    Live,
}

impl Category {
    pub const ALL: [Category; 5] = [Category::Navigation, Category::System, Category::Media, Category::Device, Category::Live];

    pub fn name(self) -> &'static str {
        match self {
            Category::Navigation => tr("category.navigation"),
            Category::System => tr("category.system"),
            Category::Media => tr("category.media"),
            Category::Device => tr("category.device"),
            Category::Live => tr("category.live"),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Category::Navigation => icons::LAYERS,
            Category::System => icons::MONITOR,
            Category::Media => icons::MUSIC,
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
        }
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
}

const fn def(id: &'static str, category: Category, name_key: &'static str, icon: &'static str, param: Option<Param>) -> ActionDef {
    ActionDef { id, category, name_key, icon, param }
}

pub const CATALOG: &[ActionDef] = &[
    def("nav.next_page", Category::Navigation, "action.next_page", icons::ARROW_RIGHT, None),
    def("nav.prev_page", Category::Navigation, "action.prev_page", icons::ARROW_LEFT, None),
    def("nav.goto_page", Category::Navigation, "action.goto_page", icons::LAYERS, Some(Param::Page)),
    def("nav.folder", Category::Navigation, "action.folder", icons::FOLDER, None),
    def("nav.profile", Category::Navigation, "action.switch_profile", icons::USER, Some(Param::Profile)),
    def("sys.open_app", Category::System, "action.open_app", icons::APP_WINDOW, Some(Param::Path)),
    def("sys.open_url", Category::System, "action.open_url", icons::GLOBE, Some(Param::Url)),
    def("sys.hotkey", Category::System, "action.hotkey", icons::KEYBOARD, Some(Param::Hotkey)),
    def("sys.text", Category::System, "action.text", icons::TYPE, Some(Param::Text)),
    def("sys.command", Category::System, "action.command", icons::TERMINAL, Some(Param::Path)),
    def("media.play_pause", Category::Media, "action.play_pause", icons::PLAY, None),
    def("media.next", Category::Media, "action.next_track", icons::SKIP_FORWARD, None),
    def("media.prev", Category::Media, "action.prev_track", icons::SKIP_BACK, None),
    def("media.vol_up", Category::Media, "action.volume_up", icons::VOLUME_2, None),
    def("media.vol_down", Category::Media, "action.volume_down", icons::VOLUME_1, None),
    def("media.mute", Category::Media, "action.mute", icons::VOLUME_X, None),
    def("media.mic_mute", Category::Media, "action.mic_mute", icons::MIC_OFF, None),
    def("dev.brightness_up", Category::Device, "action.brightness_up", icons::SUN_MEDIUM, None),
    def("dev.brightness_down", Category::Device, "action.brightness_down", icons::SUN_DIM, None),
    def("live.clock", Category::Live, "action.clock", icons::CLOCK, None),
    def("live.cpu", Category::Live, "action.cpu", icons::CPU, None),
    def("live.ram", Category::Live, "action.ram", icons::MEMORY_STICK, None),
];

pub fn find(id: &str) -> Option<&'static ActionDef> {
    CATALOG.iter().find(|a| a.id == id)
}

pub fn in_category(c: Category) -> impl Iterator<Item = &'static ActionDef> {
    CATALOG.iter().filter(move |a| a.category == c)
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
            assert!(crate::i18n::STRINGS.iter().any(|(k, _, _)| *k == a.name_key), "{}", a.name_key);
        }
    }
}
