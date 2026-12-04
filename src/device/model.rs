//! The `DeckModel` trait describes everything that differs between Stream Deck models.
//! UI, renderer and profiles must only ever use this trait – never hard-coded 5×3.

use image::RgbImage;

/// Encoding the device expects for key images.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageFormat {
    Jpeg,
}

/// Geometry of the key grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyLayout {
    pub rows: u8,
    pub cols: u8,
    /// Edge length of a (square) key image in pixels.
    pub key_size: u32,
}

impl KeyLayout {
    pub fn key_count(&self) -> usize {
        self.rows as usize * self.cols as usize
    }
    /// Grid id stored in profiles, e.g. `3x5`.
    pub fn grid(&self) -> String {
        format!("{}x{}", self.rows, self.cols)
    }
    /// (row, col) of a key index (left-to-right, top-to-bottom).
    pub fn position(&self, key: u8) -> (u8, u8) {
        (key / self.cols, key % self.cols)
    }
}

pub trait DeckModel: Send + Sync + std::fmt::Debug {
    fn name(&self) -> &'static str;
    fn vendor_id(&self) -> u16;
    fn product_id(&self) -> u16;
    fn layout(&self) -> KeyLayout;
    fn image_format(&self) -> ImageFormat;

    /// Size of one output report including the report id.
    fn image_report_len(&self) -> usize;
    /// Size of the input buffer to read.
    fn input_report_len(&self) -> usize;
    /// Length of feature reports.
    fn feature_report_len(&self) -> usize;

    /// Transform an upright key image into what the device expects (rotation/flip)
    /// and encode it.
    fn encode_key_image(&self, img: &RgbImage) -> Vec<u8>;
    /// Split encoded image data for `key` into output reports.
    fn image_reports(&self, key: u8, data: &[u8]) -> Vec<Vec<u8>>;
    /// Parse an input report into pressed states, one per key. `None` if not a key report.
    fn parse_input(&self, report: &[u8]) -> Option<Vec<bool>>;

    fn brightness_report(&self, percent: u8) -> Vec<u8>;
    fn reset_report(&self) -> Vec<u8>;
    fn firmware_report_id(&self) -> u8;
    fn serial_report_id(&self) -> u8;
    /// Extract a printable string from a firmware/serial feature report.
    fn parse_string_report(&self, report_id: u8, report: &[u8]) -> String;
}
