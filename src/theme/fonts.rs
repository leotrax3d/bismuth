//! Embedded Inter (UI text) and Lucide (icons).

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId, TextStyle};
use std::collections::BTreeMap;
use std::sync::Arc;

pub const MEDIUM: &str = "Inter-Medium";
pub const SEMIBOLD: &str = "Inter-SemiBold";
pub const ICONS: &str = "Lucide";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    SemiBold,
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let add = |fonts: &mut FontDefinitions, name: &str, bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    add(&mut fonts, "Inter", include_bytes!("../../assets/fonts/Inter-Regular.ttf"));
    add(&mut fonts, MEDIUM, include_bytes!("../../assets/fonts/Inter-Medium.ttf"));
    add(&mut fonts, SEMIBOLD, include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"));
    add(&mut fonts, ICONS, include_bytes!("../../assets/fonts/lucide.ttf"));

    // Inter first; Lucide as fallback so icon codepoints work inside normal text.
    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "Inter".to_owned());
    prop.push(ICONS.to_owned());
    let fallback: Vec<String> = prop.clone();
    for name in [MEDIUM, SEMIBOLD] {
        let mut list = vec![name.to_owned()];
        list.extend(fallback.iter().skip(1).cloned());
        fonts.families.insert(FontFamily::Name(name.into()), list);
    }
    fonts.families.insert(FontFamily::Name(ICONS.into()), vec![ICONS.to_owned()]);
    ctx.set_fonts(fonts);
}

pub fn font(size: f32, weight: Weight) -> FontId {
    let family = match weight {
        Weight::Regular => FontFamily::Proportional,
        Weight::Medium => FontFamily::Name(MEDIUM.into()),
        Weight::SemiBold => FontFamily::Name(SEMIBOLD.into()),
    };
    FontId::new(size, family)
}

pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(ICONS.into()))
}

pub fn text_styles() -> BTreeMap<TextStyle, FontId> {
    [
        (TextStyle::Small, font(12.0, Weight::Regular)),
        (TextStyle::Body, font(14.0, Weight::Regular)),
        (TextStyle::Button, font(14.0, Weight::Medium)),
        (TextStyle::Heading, font(24.0, Weight::SemiBold)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into()
}
