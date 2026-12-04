//! The device runs on its own thread. The UI talks to it through channels only
//! and never blocks. Hot-plug is handled by polling the HID device list; the
//! desired device state (images, brightness) is replayed after every reconnect.

use super::image_cache::{ImageCache, ImageHash, hash_pixels};
use super::model::{DeckModel, KeyLayout};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, TryRecvError, unbounded};
use hidapi::{HidApi, HidDevice};
use image::RgbImage;
use std::collections::HashSet;
use std::ffi::CString;
use std::sync::{Arc, Mutex};

/// Devices already opened by some device thread (by HID path), so that several
/// threads each serve a different deck.
pub type Claims = Arc<Mutex<HashSet<CString>>>;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const SCAN_INTERVAL: Duration = Duration::from_millis(1000);
const READ_TIMEOUT_MS: i32 = 10;
const ENCODE_CACHE: usize = 256;

/// An upright RGB key image (any size, scaled to the model's key size).
#[derive(Debug, Clone)]
pub struct KeyImage {
    pub image: Arc<RgbImage>,
    hash: ImageHash,
}

impl KeyImage {
    pub fn new(image: RgbImage) -> Self {
        let hash = hash_pixels(image.width(), image.height(), image.as_raw());
        Self { image: Arc::new(image), hash }
    }
    pub fn solid(size: u32, rgb: [u8; 3]) -> Self {
        Self::new(RgbImage::from_pixel(size, size, image::Rgb(rgb)))
    }
    pub fn hash(&self) -> ImageHash {
        self.hash
    }
}

#[derive(Debug, Clone)]
pub enum DeviceCommand {
    SetKeyImage { key: u8, image: KeyImage },
    ClearKey(u8),
    ClearAll,
    SetBrightness(u8),
    Reset,
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInfo {
    pub model_name: &'static str,
    pub layout: KeyLayout,
    pub serial: String,
    pub firmware: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceEvent {
    /// Searching; no supported device is plugged in.
    Searching,
    Connected(DeviceInfo),
    Disconnected,
    /// A device is present but could not be opened (typically held by the Elgato app).
    Busy { model_name: &'static str, elgato_app_running: bool },
    KeyDown(u8),
    KeyUp(u8),
    Error(String),
}

/// Handle owned by the UI (or any other client).
pub struct DeviceHandle {
    tx: Sender<DeviceCommand>,
    rx: Receiver<DeviceEvent>,
    thread: Option<JoinHandle<()>>,
}

impl DeviceHandle {
    /// Spawn the device thread. `wake` is called after every event (e.g. to request a repaint).
    pub fn spawn(wake: impl Fn() + Send + 'static) -> Self {
        Self::spawn_shared(Claims::default(), wake)
    }

    /// A device thread that skips decks other threads sharing `claims` already serve.
    pub fn spawn_shared(claims: Claims, wake: impl Fn() + Send + 'static) -> Self {
        let (tx, cmd_rx) = unbounded();
        let (evt_tx, rx) = unbounded();
        let thread = std::thread::Builder::new()
            .name("bismuth-device".into())
            .spawn(move || Worker::new(cmd_rx, evt_tx, Box::new(wake), claims).run())
            .expect("spawning device thread");
        Self { tx, rx, thread: Some(thread) }
    }

    pub fn send(&self, cmd: DeviceCommand) {
        let _ = self.tx.send(cmd);
    }

    /// Non-blocking: all events that arrived since the last call.
    pub fn poll(&self) -> Vec<DeviceEvent> {
        self.rx.try_iter().collect()
    }

    pub fn events(&self) -> &Receiver<DeviceEvent> {
        &self.rx
    }
}

impl Drop for DeviceHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(DeviceCommand::Shutdown);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Connection {
    dev: HidDevice,
    path: CString,
    model: Box<dyn DeckModel>,
    pressed: Vec<bool>,
    cache: ImageCache,
}

/// What the user wants the device to show, kept across reconnects.
#[derive(Default)]
struct Desired {
    images: Vec<Option<KeyImage>>,
    brightness: Option<u8>,
}

enum Flow {
    Continue,
    Exit,
}

struct Worker {
    cmds: Receiver<DeviceCommand>,
    events: Sender<DeviceEvent>,
    wake: Box<dyn Fn() + Send>,
    desired: Desired,
    last_status: Option<DeviceEvent>,
    claims: Claims,
}

impl Worker {
    fn new(cmds: Receiver<DeviceCommand>, events: Sender<DeviceEvent>, wake: Box<dyn Fn() + Send>, claims: Claims) -> Self {
        Self { cmds, events, wake, desired: Desired::default(), last_status: None, claims }
    }

    fn claimed(&self) -> HashSet<CString> {
        self.claims.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn emit(&self, e: DeviceEvent) {
        let _ = self.events.send(e);
        (self.wake)();
    }

    /// Emit status events only when they change (avoids spamming every scan).
    fn status(&mut self, e: DeviceEvent) {
        if self.last_status.as_ref() != Some(&e) {
            self.last_status = Some(e.clone());
            self.emit(e);
        }
    }

    fn run(mut self) {
        let mut api = match HidApi::new() {
            Ok(api) => api,
            Err(e) => {
                self.emit(DeviceEvent::Error(format!("HID init failed: {e}")));
                return;
            }
        };
        loop {
            if let Some(mut conn) = self.try_connect(&mut api) {
                let flow = self.serve(&mut conn);
                self.claims.lock().unwrap_or_else(|e| e.into_inner()).remove(&conn.path);
                drop(conn);
                self.status(DeviceEvent::Disconnected);
                if matches!(flow, Flow::Exit) {
                    return;
                }
            }
            // Wait for the next scan while still accepting commands.
            let deadline = Instant::now() + SCAN_INTERVAL;
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                match self.cmds.recv_timeout(left) {
                    Ok(cmd) => {
                        if matches!(self.apply_offline(cmd), Flow::Exit) {
                            return;
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            if let Err(e) = api.refresh_devices() {
                log::warn!("HID refresh failed: {e}");
            }
        }
    }

    fn try_connect(&mut self, api: &mut HidApi) -> Option<Connection> {
        let taken = self.claimed();
        let found = api.device_list().filter(|d| !taken.contains(d.path())).find_map(|d| {
            super::model_for(d.vendor_id(), d.product_id()).map(|m| (d.clone(), m))
        });
        let Some((info, model)) = found else {
            self.status(DeviceEvent::Searching);
            return None;
        };
        let dev = match info.open_device(api) {
            Ok(dev) => dev,
            Err(e) => {
                log::debug!("open {} failed: {e}", model.name());
                self.status(DeviceEvent::Busy {
                    model_name: model.name(),
                    elgato_app_running: crate::platform::elgato_app_running(),
                });
                return None;
            }
        };
        let path = info.path().to_owned();
        {
            // Another thread may have opened it in the meantime.
            let mut claims = self.claims.lock().unwrap_or_else(|e| e.into_inner());
            if !claims.insert(path.clone()) {
                return None;
            }
        }
        let layout = model.layout();
        let mut conn = Connection {
            dev,
            path,
            pressed: vec![false; layout.key_count()],
            cache: ImageCache::new(layout.key_count(), ENCODE_CACHE),
            model,
        };
        let firmware = read_string(&conn, conn.model.firmware_report_id());
        let serial = read_string(&conn, conn.model.serial_report_id());
        self.desired.images.resize(layout.key_count(), None);
        // Fresh state: clear, then replay what the user wants.
        let _ = conn.dev.send_feature_report(&conn.model.reset_report());
        conn.cache.invalidate_device();
        self.status(DeviceEvent::Connected(DeviceInfo {
            model_name: conn.model.name(),
            layout,
            serial,
            firmware,
        }));
        if let Err(e) = self.replay(&mut conn) {
            log::warn!("replay failed: {e}");
            return None;
        }
        Some(conn)
    }

    fn replay(&mut self, conn: &mut Connection) -> hidapi::HidResult<()> {
        if let Some(b) = self.desired.brightness {
            conn.dev.send_feature_report(&conn.model.brightness_report(b))?;
        }
        for (key, img) in self.desired.images.iter().enumerate() {
            if let Some(img) = img {
                write_image(conn, key as u8, img)?;
            }
        }
        Ok(())
    }

    fn serve(&mut self, conn: &mut Connection) -> Flow {
        let mut buf = vec![0u8; conn.model.input_report_len()];
        loop {
            // 1. Commands (non-blocking)
            loop {
                match self.cmds.try_recv() {
                    Ok(cmd) => match self.apply_online(conn, cmd) {
                        Ok(Flow::Continue) => {}
                        Ok(Flow::Exit) => return Flow::Exit,
                        Err(e) => {
                            log::info!("device write failed, disconnected: {e}");
                            return Flow::Continue;
                        }
                    },
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return Flow::Exit,
                }
            }
            // 2. Input (short timeout keeps commands responsive)
            match conn.dev.read_timeout(&mut buf, READ_TIMEOUT_MS) {
                Ok(0) => {}
                Ok(n) => {
                    if let Some(state) = conn.model.parse_input(&buf[..n]) {
                        for (k, (now, before)) in state.iter().zip(conn.pressed.iter_mut()).enumerate() {
                            if *now != *before {
                                *before = *now;
                                self.emit(if *now { DeviceEvent::KeyDown(k as u8) } else { DeviceEvent::KeyUp(k as u8) });
                            }
                        }
                    }
                }
                Err(e) => {
                    log::info!("device read failed, disconnected: {e}");
                    return Flow::Continue;
                }
            }
        }
    }

    fn remember(&mut self, cmd: &DeviceCommand) {
        match cmd {
            DeviceCommand::SetKeyImage { key, image } => {
                let k = *key as usize;
                if self.desired.images.len() <= k {
                    self.desired.images.resize(k + 1, None);
                }
                self.desired.images[k] = Some(image.clone());
            }
            DeviceCommand::ClearKey(key) => {
                if let Some(s) = self.desired.images.get_mut(*key as usize) {
                    *s = None;
                }
            }
            DeviceCommand::ClearAll | DeviceCommand::Reset => {
                self.desired.images.iter_mut().for_each(|s| *s = None)
            }
            DeviceCommand::SetBrightness(b) => self.desired.brightness = Some(*b),
            DeviceCommand::Shutdown => {}
        }
    }

    fn apply_offline(&mut self, cmd: DeviceCommand) -> Flow {
        let exit = matches!(cmd, DeviceCommand::Shutdown);
        self.remember(&cmd);
        if exit { Flow::Exit } else { Flow::Continue }
    }

    fn apply_online(&mut self, conn: &mut Connection, cmd: DeviceCommand) -> hidapi::HidResult<Flow> {
        self.remember(&cmd);
        let size = conn.model.layout().key_size;
        match cmd {
            DeviceCommand::SetKeyImage { key, image } => {
                if (key as usize) < conn.pressed.len() {
                    write_image(conn, key, &image)?;
                }
            }
            DeviceCommand::ClearKey(key) => {
                if (key as usize) < conn.pressed.len() {
                    write_image(conn, key, &KeyImage::solid(size, [0, 0, 0]))?;
                }
            }
            DeviceCommand::ClearAll => {
                let black = KeyImage::solid(size, [0, 0, 0]);
                for key in 0..conn.pressed.len() {
                    write_image(conn, key as u8, &black)?;
                }
            }
            DeviceCommand::SetBrightness(b) => {
                conn.dev.send_feature_report(&conn.model.brightness_report(b))?;
            }
            DeviceCommand::Reset => {
                conn.dev.send_feature_report(&conn.model.reset_report())?;
                conn.cache.invalidate_device();
            }
            DeviceCommand::Shutdown => return Ok(Flow::Exit),
        }
        Ok(Flow::Continue)
    }
}

fn write_image(conn: &mut Connection, key: u8, img: &KeyImage) -> hidapi::HidResult<()> {
    if conn.cache.is_on_device(key as usize, img.hash()) {
        return Ok(());
    }
    let model = &conn.model;
    let data = conn.cache.get_or_encode(img.hash(), || model.encode_key_image(&img.image));
    for report in model.image_reports(key, &data) {
        conn.dev.write(&report)?;
    }
    conn.cache.mark_on_device(key as usize, img.hash());
    Ok(())
}

fn read_string(conn: &Connection, report_id: u8) -> String {
    let mut buf = vec![0u8; conn.model.feature_report_len()];
    buf[0] = report_id;
    match conn.dev.get_feature_report(&mut buf) {
        Ok(n) => conn.model.parse_string_report(report_id, &buf[..n]),
        Err(e) => {
            log::debug!("feature report {report_id:#04x} failed: {e}");
            String::new()
        }
    }
}
