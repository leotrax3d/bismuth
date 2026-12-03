//! Device layer: HID protocol, device models, background thread with hot-plug.

pub mod image_cache;
pub mod mk2;
pub mod model;
pub mod thread;

pub use mk2::Mk2;
pub use model::{DeckModel, ImageFormat, KeyLayout};
pub use thread::{DeviceCommand, DeviceEvent, DeviceHandle, DeviceInfo, KeyImage};

/// Elgato USB vendor id.
pub const ELGATO_VID: u16 = 0x0FD9;

/// All device models Bismuth knows about.
pub fn known_models() -> Vec<Box<dyn DeckModel>> {
    vec![Box::new(Mk2)]
}

/// Find the model matching a USB vendor/product id.
pub fn model_for(vid: u16, pid: u16) -> Option<Box<dyn DeckModel>> {
    known_models()
        .into_iter()
        .find(|m| m.vendor_id() == vid && m.product_id() == pid)
}
