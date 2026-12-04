//! Animations on the device itself.
//!
//! * Connect: a short bismuth-colored sweep across the keys, then the content appears.
//! * Page / folder / profile change: keys switch in a left-to-right wave, each one
//!   briefly dimmed before it shows full brightness.
//! * Page change: the whole deck slides like one surface (next page from the right).
//! * Press: the pressed key's image shrinks slightly until it is released, and its
//!   icon plays a short animation that fits the action (spin, hop or pulse).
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
const SLIDE_TIME: f32 = 0.24;
/// Slide frames are sent at most this often (USB bandwidth).
const SLIDE_FRAME: f32 = 0.03;

/// Icon animation played when a key is pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressFx {
    /// Full turn: timers, refresh-like actions.
    Spin,
    /// Short hop: navigation.
    Hop,
    /// Grow and settle: everything else.
    Pulse,
}

impl PressFx {
    pub fn for_action(action: &str) -> Option<Self> {
        match action {
            "" | "placeholder" => None,
            "live.stopwatch" | "live.countdown" | "nav.next_profile" | "sys.http" | "live.counter" => Some(Self::Spin),
            a if a.starts_with("nav.") => Some(Self::Hop),
            _ => Some(Self::Pulse),
        }
    }

    fn duration(self) -> f32 {
        match self {
            Self::Spin => 0.5,
            Self::Hop => 0.3,
            Self::Pulse => 0.28,
        }
    }

    /// (angle, scale %, dy) at progress `t` (0–1), in coarse steps so frames repeat.
    fn at(self, t: f32) -> (i16, u8, i8) {
        let bump = (t * std::f32::consts::PI).sin();
        match self {
            Self::Spin => {
                let e = 1.0 - (1.0 - t).powi(3);
                (((e * 360.0 / 15.0).round() * 15.0) as i16 % 360, 0, 0)
            }
            Self::Hop => (0, 0, -((bump * 6.0).round() as i8)),
            Self::Pulse => (0, (100.0 + (bump * 16.0 / 2.0).round() * 2.0) as u8, 0),
        }
    }
}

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
    /// Page slide: start, direction (+1 = to the next page), what the deck showed before.
    slide: Option<(Instant, i8, Vec<Option<KeyImage>>)>,
    last_slide_frame: Option<Instant>,
    /// Content image of every key as last synced (the "old page" of a slide).
    pub contents: Vec<Option<KeyImage>>,
    down: Vec<bool>,
    press_at: HashMap<usize, (Instant, PressFx)>,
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

    /// Tell the animator which page is shown. A change slides (`slide_dir`, for pages of
    /// the same profile) or starts the wave (folders, profiles).
    pub fn view(&mut self, view: (usize, usize), slide_dir: impl Fn((usize, usize), (usize, usize)) -> Option<i8>) {
        if let Some(old) = self.view
            && old != view
            && self.enabled
        {
            match slide_dir(old, view) {
                Some(dir) => {
                    self.slide = Some((Instant::now(), dir, self.contents.clone()));
                    self.last_slide_frame = None;
                    self.wave = None;
                }
                None => self.wave = Some(Instant::now()),
            }
        }
        self.view = Some(view);
    }

    /// Note whether key `k` is down; a new press starts its icon animation.
    pub fn press(&mut self, k: usize, down: bool, action: &str) {
        if self.down.len() <= k {
            self.down.resize(k + 1, false);
        }
        if down && !self.down[k] && self.enabled
            && let Some(fx) = PressFx::for_action(action)
        {
            self.press_at.insert(k, (Instant::now(), fx));
        }
        self.down[k] = down;
    }

    /// Icon transform of key `k` now; `None` when it is not animating.
    pub fn icon_fx(&mut self, k: usize) -> Option<(i16, u8, i8)> {
        let (t0, fx) = *self.press_at.get(&k)?;
        let t = t0.elapsed().as_secs_f32() / fx.duration();
        if t >= 1.0 {
            self.press_at.remove(&k);
            return None;
        }
        Some(fx.at(t))
    }

    /// The slide frame of key `k`, if a slide is running and a new frame is due.
    /// `Some(None)` means: sliding, but no new frame yet.
    pub fn slide_frame(&mut self, layout: KeyLayout, k: usize, new: &[Option<KeyImage>]) -> Option<Option<KeyImage>> {
        let (t0, dir, old) = self.slide.as_ref()?;
        let e = t0.elapsed().as_secs_f32() / SLIDE_TIME;
        if e >= 1.0 {
            self.slide = None;
            return None;
        }
        let due = self.last_slide_frame.is_none_or(|t| t.elapsed().as_secs_f32() >= SLIDE_FRAME);
        if !due {
            return Some(None);
        }
        let p = 1.0 - (1.0 - e).powi(3); // ease-out
        let cols = layout.cols as usize;
        let (row, col) = layout.position(k as u8);
        let (row, col) = (row as usize, col as usize);
        // The two pages side by side form one strip; the deck is a window onto it.
        let (first, second, pos) = if *dir > 0 {
            (old.as_slice(), new, col as f32 + p * cols as f32)
        } else {
            (new, old.as_slice(), col as f32 + (1.0 - p) * cols as f32)
        };
        let strip = |i: usize| -> Option<&KeyImage> {
            let (pages, c) = if i < cols { (first, i) } else { (second, i - cols) };
            pages.get(row * cols + c).and_then(Option::as_ref)
        };
        let size = layout.key_size;
        let i = pos.floor() as usize;
        let shift = ((pos - i as f32) * size as f32).round() as u32;
        let mut img = RgbImage::from_pixel(size, size, Rgb([0, 0, 0]));
        if let Some(a) = strip(i) {
            let part = imageops::crop_imm(&*a.image, shift.min(size), 0, size - shift.min(size), size).to_image();
            imageops::overlay(&mut img, &part, 0, 0);
        }
        if shift > 0
            && let Some(b) = strip(i + 1)
        {
            let part = imageops::crop_imm(&*b.image, 0, 0, shift, size).to_image();
            imageops::overlay(&mut img, &part, (size - shift) as i64, 0);
        }
        Some(Some(KeyImage::new(img)))
    }

    /// Call once per sync after all keys: closes the current slide frame.
    pub fn slide_sent(&mut self) {
        if self.slide.is_some() {
            self.last_slide_frame = Some(Instant::now());
        }
    }

    pub fn sliding(&self) -> bool {
        self.slide.is_some()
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
        a.view((0, 0), |_, _| None);
        a.view((0, 1), |_, _| None);
        assert_eq!(a.frame(layout(), 4, true), (Frame::Content, false));
    }

    #[test]
    fn wave_holds_far_keys_and_press_shrinks() {
        let mut a = DeckAnim::new(true);
        a.view((0, 0), |_, _| None);
        assert_eq!(a.frame(layout(), 4, true).0, Frame::Pressed);
        a.view((0, 1), |_, _| None);
        let (f, running) = a.frame(layout(), 4, false); // last column
        assert!(running);
        assert_eq!(f, Frame::Hold);
        let (f, _) = a.frame(layout(), 0, false); // first column starts dim
        assert_eq!(f, Frame::Dim);
    }

    #[test]
    fn slide_shows_both_pages() {
        let mut a = DeckAnim::new(true);
        let red = KeyImage::new(RgbImage::from_pixel(72, 72, Rgb([255, 0, 0])));
        let blue = KeyImage::new(RgbImage::from_pixel(72, 72, Rgb([0, 0, 255])));
        a.contents = vec![Some(red); 15];
        a.view((0, 0), |_, _| None);
        a.view((0, 1), |_, _| Some(1));
        assert!(a.sliding());
        let new = vec![Some(blue); 15];
        // Right at the start the deck still shows the old page.
        let img = a.slide_frame(layout(), 4, &new).unwrap().unwrap();
        assert_eq!(img.image.get_pixel(0, 0).0[0], 255);
    }

    #[test]
    fn press_fx_spins_and_ends() {
        assert_eq!(PressFx::for_action("live.stopwatch"), Some(PressFx::Spin));
        assert_eq!(PressFx::for_action("nav.next_page"), Some(PressFx::Hop));
        assert_eq!(PressFx::Spin.at(0.0).0, 0);
        assert!(PressFx::Spin.at(0.5).0 > 90);
        assert_eq!(PressFx::Pulse.at(0.0).1, 100);
        let mut a = DeckAnim::new(true);
        a.press(2, true, "live.stopwatch");
        assert!(a.icon_fx(2).is_some());
        assert!(a.icon_fx(3).is_none());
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
