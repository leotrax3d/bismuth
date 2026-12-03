use eframe::egui::{ScrollArea, Ui};

/// Vertical scroll area with the theme's thin floating scrollbar.
pub fn scroll_area<R>(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, add)
        .inner
}
