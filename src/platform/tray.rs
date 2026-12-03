//! Tray icon (Windows: notification area via `tray-icon`; Linux: StatusNotifierItem via `ksni`).
//! Menu: show window, quit. A left click shows the window.

use crossbeam_channel::{Receiver, Sender, unbounded};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    Show,
    Quit,
}

pub struct Tray {
    rx: Receiver<TrayEvent>,
    #[cfg(windows)]
    _icon: tray_icon::TrayIcon,
}

impl Tray {
    /// `wake` must make the app run its logic (e.g. `ctx.request_repaint`).
    pub fn new(
        show_label: &str,
        quit_label: &str,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let (tx, rx) = unbounded();
        imp::create(tx, rx, show_label, quit_label, std::sync::Arc::new(wake))
    }

    pub fn poll(&self) -> Vec<TrayEvent> {
        self.rx.try_iter().collect()
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::sync::Arc;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    pub fn create(
        tx: Sender<TrayEvent>,
        rx: Receiver<TrayEvent>,
        show_label: &str,
        quit_label: &str,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Tray, String> {
        let show = MenuItem::new(show_label, true, None);
        let quit = MenuItem::new(quit_label, true, None);
        let menu = Menu::new();
        menu.append(&show).map_err(|e| e.to_string())?;
        menu.append(&quit).map_err(|e| e.to_string())?;
        let icon = tray_icon::Icon::from_rgba(crate::theme::app_icon::rgba(32), 32, 32)
            .map_err(|e| e.to_string())?;
        let tray = TrayIconBuilder::new()
            .with_tooltip("Bismuth")
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .map_err(|e| e.to_string())?;

        let (show_id, quit_id) = (show.id().clone(), quit.id().clone());
        let (tx2, wake2) = (tx.clone(), wake.clone());
        MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
            let ev = if e.id == show_id {
                TrayEvent::Show
            } else if e.id == quit_id {
                TrayEvent::Quit
            } else {
                return;
            };
            let _ = tx2.send(ev);
            wake2();
        })));
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            let show = matches!(
                e,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            );
            if show {
                let _ = tx.send(TrayEvent::Show);
                wake();
            }
        }));
        Ok(Tray { rx, _icon: tray })
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use ksni::blocking::TrayMethods;
    use std::sync::Arc;

    struct Item {
        tx: Sender<TrayEvent>,
        wake: Arc<dyn Fn() + Send + Sync>,
        show: String,
        quit: String,
    }

    impl Item {
        fn send(&self, e: TrayEvent) {
            let _ = self.tx.send(e);
            (self.wake)();
        }
    }

    impl ksni::Tray for Item {
        fn id(&self) -> String {
            "bismuth".into()
        }
        fn title(&self) -> String {
            "Bismuth".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            // RGBA → ARGB (network byte order).
            let mut data = crate::theme::app_icon::rgba(32);
            data.chunks_exact_mut(4).for_each(|p| p.rotate_right(1));
            vec![ksni::Icon {
                width: 32,
                height: 32,
                data,
            }]
        }
        fn activate(&mut self, _x: i32, _y: i32) {
            self.send(TrayEvent::Show);
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::StandardItem;
            vec![
                StandardItem {
                    label: self.show.clone(),
                    activate: Box::new(|t: &mut Self| t.send(TrayEvent::Show)),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: self.quit.clone(),
                    activate: Box::new(|t: &mut Self| t.send(TrayEvent::Quit)),
                    ..Default::default()
                }
                .into(),
            ]
        }
    }

    pub fn create(
        tx: Sender<TrayEvent>,
        rx: Receiver<TrayEvent>,
        show_label: &str,
        quit_label: &str,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Tray, String> {
        let item = Item {
            tx,
            wake,
            show: show_label.to_owned(),
            quit: quit_label.to_owned(),
        };
        // The handle may be dropped: the service keeps running.
        item.spawn().map_err(|e| e.to_string())?;
        Ok(Tray { rx })
    }
}
