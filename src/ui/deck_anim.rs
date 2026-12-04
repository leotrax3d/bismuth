//! Animations on the device itself.
//!
//! * Connect: a short bismuth-colored sweep across the keys, then the content appears.
//! * Page / folder / profile change: keys switch in a left-to-right wave, each one
//!   briefly dimmed before it shows full brightness.
//! * Press: the pressed key's image shrinks slightly until it is released.
//!
//! Frames are only sent when they change, so a settled deck costs nothing.

use crate::device::{KeyImage, KeyLayout};
use crate::theme;
use image::{Rgb, RgbImage, imageops};
use std::collections::HashMap;
use std::hash::{BuildHasher, BuildHasherDefault};
use std::time::{Duration, Instant};

const WAVE_STEP: f32 = 0.02; // per column
const DIM_TIME: f32 = 0.04;
const INTRO_STEP: f32 = 0.03; // per column
const INTRO_KEY: f32 = 0.25; // glow of one key
const INTRO_LEVELS: f32 = 6.0;
const PRESS_SCALE: f32 = 0.94;

/// What a key shows in one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Frame {
    /// The key's normal image.
    Content,
    /// The content at reduced brightness (wave).
    Dim,
    /// The content scaled down (pressed).
    Pressed,
    /// Off (before the intro reaches the key).
    Black,
    /// Intro glow: color position (0–255) and brightness level.
    Glow(u8, u8),
    /// Keep whatever the device shows (wave not here yet).
    Hold,
}

#[derive(Default)]
pub struct DeckAnim {
    pub enabled: bool,
    intro: Option<Instant>,
    view: Option<(usize, usize)>,
    wave: Option<Instant>,
    fx: HashMap<(u64, Frame), KeyImage>,
}

impl DeckAnim {
    pub fn new(enabled: bool) -> Self {
        Self { enabled, ..Default::default() }
    }

    /// Play the connect sweep.
    pub fn intro(&mut self) {
        if self.enabled {
            self.intro = Some(Instant::now());
        }
    }

    /// Tell the animator which page is shown; a change starts the wave.
    pub fn view(&mut self, view: (usize, usize)) {
        if self.view.is_some_and(|v| v != view) && self.enabled {
            self.wave = Some(Instant::now());
        }
        self.view = Some(view);
    }

    /// Frame of key `k` now, and whether an animation is still running.
    pub fn frame(&mut self, layout: KeyLayout, k: usize, pressed: bool) -> (Frame, bool) {
        if !self.enabled {
            return (Frame::Content, false);
        }
        let (row, col) = layout.position(k as u8);
        let (row, col) = (row as f32, col as f32);
        if let Some(t0) = self.intro {
            let e = t0.elapsed().as_secs_f32();
            let total = INTRO_STEP * (layout.cols as f32 - 1.0) + 0.03 * (layout.rows as f32 - 1.0) + INTRO_KEY;
            if e >= total {
                self.intro = None;
            } else {
                let p = (e - col * INTRO_STEP - row * 0.03) / INTRO_KEY;
                let frame = if p <= 0.0 {
                    Frame::Black
                } else if p < 1.0 {
                    let level = ((p * std::f32::consts::PI).sin() * INTRO_LEVELS).round() as u8;
                    let hue = ((col + row * 0.5) / (layout.cols as f32 + 1.0) * 255.0) as u8;
                    Frame::Glow(hue, level)
                } else {
                    Frame::Content
                };
                return (frame, true);
            }
        }
        if let Some(t0) = self.wave {
            let e = t0.elapsed().as_secs_f32();
            if e >= WAVE_STEP * (layout.cols as f32 - 1.0) + DIM_TIME {
                self.wave = None;
            } else {
                let local = e - col * WAVE_STEP;
                let frame = if local < 0.0 {
                    Frame::Hold
                } else if local < DIM_TIME {
                    Frame::Dim
                } else {
                    Frame::Content
                };
                return (frame, true);
            }
        }
        (if pressed { Frame::Pressed } else { Frame::Content }, false)
    }

    /// The image for `frame`, derived from the key's normal image.
    pub fn image(&mut self, frame: Frame, content: &KeyImage, content_hash: u64) -> KeyImage {
        match frame {
            Frame::Content | Frame::Hold => return content.clone(),
            _ => {}
        }
        if self.fx.len() > 256 {
            self.fx.clear();
        }
        let key = match frame {
            // Glow and black do not depend on the content.
            Frame::Black | Frame::Glow(..) => (0, frame),
            _ => (content_hash, frame),
        };
        self.fx
            .entry(key)
            .or_insert_with(|| {
                let src = &content.image;
                let size = src.width();
                KeyImage::new(match frame {
                    Frame::Dim => {
                        let mut img = (**src).clone();
                        img.pixels_mut().for_each(|p| p.0 = p.0.map(|c| (c as u16 * 70 / 100) as u8));
                        img
                    }
                    Frame::Pressed => {
                        let s = ((size as f32) * PRESS_SCALE).round() as u32;
                        let small = imageops::resize(&**src, s, s, imageops::FilterType::Triangle);
                        let mut img = RgbImage::from_pixel(size, size, Rgb([0, 0, 0]));
                        let o = ((size - s) / 2) as i64;
                        imageops::overlay(&mut img, &small, o, o);
                        img
                    }
                    Frame::Glow(hue, level) => {
                        let c = theme::shimmer(hue as f32 / 255.0);
                        let b = level as f32 / INTRO_LEVELS * 0.45;
                        let rgb = [c.r(), c.g(), c.b()].map(|v| (v as f32 * b) as u8);
                        RgbImage::from_pixel(size, size, Rgb(rgb))
                    }
                    _ => RgbImage::from_pixel(size, size, Rgb([0, 0, 0])),
                })
            })
            .clone()
    }
}

/// Id of what a key shows: its content and the frame applied to it.
pub fn frame_hash(content_hash: u64, frame: Frame) -> u64 {
    BuildHasherDefault::<std::collections::hash_map::DefaultHasher>::default().hash_one((content_hash, frame))
}

/// How soon the next frame is due while animating.
pub const FRAME: Duration = Duration::from_millis(16);

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> KeyLayout {
        KeyLayout { rows: 3, cols: 5, key_size: 72 }
    }

    #[test]
    fn disabled_is_always_content() {
        let mut a = DeckAnim::new(false);
        a.intro();
        a.view((0, 0));
        a.view((0, 1));
        assert_eq!(a.frame(layout(), 4, true), (Frame::Content, false));
    }

    #[test]
    fn wave_holds_far_keys_and_press_shrinks() {
        let mut a = DeckAnim::new(true);
        a.view((0, 0));
        assert_eq!(a.frame(layout(), 4, true).0, Frame::Pressed);
        a.view((0, 1));
        let (f, running) = a.frame(layout(), 4, false); // last column
        assert!(running);
        assert_eq!(f, Frame::Hold);
        let (f, _) = a.frame(layout(), 0, false); // first column starts dim
        assert_eq!(f, Frame::Dim);
    }

    #[test]
    fn effects_keep_size() {
        let mut a = DeckAnim::new(true);
        let c = KeyImage::new(RgbImage::from_pixel(72, 72, Rgb([200, 100, 50])));
        for f in [Frame::Dim, Frame::Pressed, Frame::Black, Frame::Glow(10, 3)] {
            assert_eq!(a.image(f, &c, 1).image.dimensions(), (72, 72));
        }
        assert_eq!(a.image(Frame::Dim, &c, 1).image.get_pixel(0, 0).0, [140, 70, 35]);
    }
}
