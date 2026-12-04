//! Runs [`OsTask`]s on their own thread: launching programs, synthetic keyboard input
//! (hotkeys, text, media keys) and sounds. The UI only sends; it never waits.

use crate::actions::hotkey::{self, KeyPart, Modifier, Named};
use crate::actions::{MediaKey, OsTask};
use crossbeam_channel::{Receiver, Sender, unbounded};
use enigo::{Direction, Enigo, Key, Keyboard};
use std::time::Duration;

/// Result of a task that failed, for a toast.
#[derive(Debug, Clone)]
pub struct TaskError(pub String);

pub struct Executor {
    tx: Sender<Vec<(u32, OsTask)>>,
    errors: Receiver<TaskError>,
}

impl Executor {
    pub fn spawn(wake: impl Fn() + Send + 'static) -> Self {
        let (tx, rx) = unbounded::<Vec<(u32, OsTask)>>();
        let (etx, errors) = unbounded();
        std::thread::Builder::new()
            .name("bismuth-exec".into())
            .spawn(move || {
                let mut w = Worker::default();
                for batch in rx {
                    for (delay, task) in batch {
                        if delay > 0 {
                            std::thread::sleep(Duration::from_millis(delay.min(60_000) as u64));
                        }
                        let result = match &task {
                            OsTask::Plugin(spec) => crate::actions::plugins::press(spec, &wake),
                            _ => w.run(&task),
                        };
                        if let Err(e) = result {
                            log::warn!("{task:?}: {e}");
                            let _ = etx.send(TaskError(e));
                            wake();
                        }
                    }
                }
            })
            .expect("spawn executor thread");
        Self { tx, errors }
    }

    pub fn run(&self, tasks: Vec<(u32, OsTask)>) {
        let _ = self.tx.send(tasks);
    }

    pub fn errors(&self) -> Vec<TaskError> {
        self.errors.try_iter().collect()
    }
}

#[derive(Default)]
struct Worker {
    enigo: Option<Enigo>,
    audio: Option<rodio::MixerDeviceSink>,
    players: Vec<rodio::Player>,
}

impl Worker {
    fn enigo(&mut self) -> Result<&mut Enigo, String> {
        if self.enigo.is_none() {
            self.enigo = Some(Enigo::new(&enigo::Settings::default()).map_err(|e| e.to_string())?);
        }
        Ok(self.enigo.as_mut().expect("just set"))
    }

    fn run(&mut self, task: &OsTask) -> Result<(), String> {
        match task {
            OsTask::OpenApp(p) => super::open_app(p),
            OsTask::OpenUrl(u) => super::open_url(u),
            OsTask::Command(c) => super::run_command(c),
            OsTask::Hotkey(h) => {
                let hk = hotkey::parse(h)?;
                let mods: Vec<Key> = hk.modifiers.iter().map(|m| modifier(*m)).collect();
                let key = hk.key.map(key_part).transpose()?;
                self.chord(&mods, key)
            }
            OsTask::Text(t) => self.enigo()?.text(t).map_err(|e| e.to_string()),
            OsTask::Media(m) => self.media(*m),
            OsTask::PlaySound(p) => self.play(p),
            OsTask::StopSounds => {
                self.players.drain(..).for_each(|p| p.stop());
                Ok(())
            }
            OsTask::Http(r) => http(r),
            OsTask::Lock => super::lock_screen(),
            OsTask::AppVolume(app, d) => super::audio::change_app(app, *d as f32 / 100.0),
            OsTask::AppMute(app) => super::audio::toggle_app_mute(app),
            OsTask::Window(max) => super::window(*max),
            OsTask::SetVolume(p) => super::audio::set_volume(*p as f32 / 100.0),
            OsTask::Plugin(_) => Ok(()), // handled by the executor loop
            OsTask::Sleep => super::sleep(),
            // Windows: snipping overlay (Win+Shift+S); Linux: the desktop's Print handler.
            #[cfg(windows)]
            OsTask::Screenshot => self.chord(&[Key::Meta, Key::Shift], Some(Key::Unicode('s'))),
            #[cfg(not(windows))]
            OsTask::Screenshot => self.chord(&[], Some(Key::PrintScr)),
        }
    }

    /// Press modifiers, click the key, then release the modifiers in reverse order.
    /// Modifiers are released even if a step fails, so nothing stays held down.
    fn chord(&mut self, mods: &[Key], key: Option<Key>) -> Result<(), String> {
        let e = self.enigo()?;
        let mut pressed = Vec::new();
        let mut result = Ok(());
        for m in mods {
            match e.key(*m, Direction::Press) {
                Ok(()) => pressed.push(*m),
                Err(err) => {
                    result = Err(err.to_string());
                    break;
                }
            }
        }
        if result.is_ok()
            && let Some(k) = key
        {
            result = e.key(k, Direction::Click).map_err(|e| e.to_string());
        }
        for m in pressed.iter().rev() {
            if let Err(err) = e.key(*m, Direction::Release) {
                result = result.and(Err(err.to_string()));
            }
        }
        result
    }

    fn media(&mut self, m: MediaKey) -> Result<(), String> {
        let key = match m {
            MediaKey::PlayPause => Key::MediaPlayPause,
            MediaKey::Next => Key::MediaNextTrack,
            MediaKey::Prev => Key::MediaPrevTrack,
            MediaKey::VolumeUp => Key::VolumeUp,
            MediaKey::VolumeDown => Key::VolumeDown,
            MediaKey::Mute => Key::VolumeMute,
            MediaKey::Stop => Key::MediaStop,
            #[cfg(all(unix, not(target_os = "macos")))]
            MediaKey::MicMute => Key::MicMute,
            // Windows has no mic-mute key; Win+Alt+K is the system-wide call mute (Windows 11).
            #[cfg(not(all(unix, not(target_os = "macos"))))]
            MediaKey::MicMute => {
                // Mute the default microphone itself; the call hotkey is only the fallback.
                if super::audio::toggle_mic().is_ok() {
                    return Ok(());
                }
                return self.chord(&[Key::Meta, Key::Alt], Some(Key::Unicode('k')));
            }
        };
        self.chord(&[], Some(key))
    }

    fn play(&mut self, path: &str) -> Result<(), String> {
        if self.audio.is_none() {
            let mut sink =
                rodio::DeviceSinkBuilder::open_default_sink().map_err(|e| e.to_string())?;
            sink.log_on_drop(false);
            self.audio = Some(sink);
        }
        let file = std::fs::File::open(path).map_err(|e| format!("{path}: {e}"))?;
        let player = rodio::play(
            self.audio.as_ref().expect("just set").mixer(),
            std::io::BufReader::new(file),
        )
        .map_err(|e| e.to_string())?;
        self.players.retain(|p| !p.empty());
        self.players.push(player);
        Ok(())
    }
}

/// `[METHOD ]URL[ BODY]`, e.g. `POST https://ha.local/api/webhook/x {"on":true}`.
pub fn parse_request(r: &str) -> (String, String, String) {
    let r = r.trim();
    let (method, rest) = match r.split_once(char::is_whitespace) {
        Some((m, rest)) if m.chars().all(|c| c.is_ascii_uppercase()) => (m.to_owned(), rest.trim_start()),
        _ => ("GET".to_owned(), r),
    };
    let (url, body) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
    (method, url.to_owned(), body.trim().to_owned())
}

fn http(r: &str) -> Result<(), String> {
    let (method, url, body) = parse_request(r);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .into();
    let ct = if body.starts_with('{') || body.starts_with('[') { "application/json" } else { "text/plain" };
    let res = match method.as_str() {
        "GET" => agent.get(&url).call(),
        "DELETE" => agent.delete(&url).call(),
        "POST" => agent.post(&url).header("Content-Type", ct).send(body.as_str()),
        "PUT" => agent.put(&url).header("Content-Type", ct).send(body.as_str()),
        "PATCH" => agent.patch(&url).header("Content-Type", ct).send(body.as_str()),
        m => return Err(format!("HTTP method {m}")),
    };
    res.map(|_| ()).map_err(|e| format!("{url}: {e}"))
}

fn modifier(m: Modifier) -> Key {
    match m {
        Modifier::Ctrl => Key::Control,
        Modifier::Shift => Key::Shift,
        Modifier::Alt => Key::Alt,
        Modifier::Meta => Key::Meta,
    }
}

fn key_part(k: KeyPart) -> Result<Key, String> {
    Ok(match k {
        KeyPart::Char(c) => Key::Unicode(c),
        KeyPart::Named(n) => match n {
            Named::Enter => Key::Return,
            Named::Tab => Key::Tab,
            Named::Escape => Key::Escape,
            Named::Space => Key::Space,
            Named::Backspace => Key::Backspace,
            Named::Delete => Key::Delete,
            Named::Insert => Key::Insert,
            Named::Home => Key::Home,
            Named::End => Key::End,
            Named::PageUp => Key::PageUp,
            Named::PageDown => Key::PageDown,
            Named::Up => Key::UpArrow,
            Named::Down => Key::DownArrow,
            Named::Left => Key::LeftArrow,
            Named::Right => Key::RightArrow,
            Named::PrintScreen => Key::PrintScr,
            Named::F(n) => function_key(n).ok_or_else(|| format!("F{n}"))?,
        },
    })
}

fn function_key(n: u8) -> Option<Key> {
    const KEYS: [Key; 20] = [
        Key::F1,
        Key::F2,
        Key::F3,
        Key::F4,
        Key::F5,
        Key::F6,
        Key::F7,
        Key::F8,
        Key::F9,
        Key::F10,
        Key::F11,
        Key::F12,
        Key::F13,
        Key::F14,
        Key::F15,
        Key::F16,
        Key::F17,
        Key::F18,
        Key::F19,
        Key::F20,
    ];
    #[cfg(any(windows, all(unix, not(target_os = "macos"))))]
    if (21..=24).contains(&n) {
        return Some([Key::F21, Key::F22, Key::F23, Key::F24][n as usize - 21]);
    }
    KEYS.get((n as usize).checked_sub(1)?).copied()
}

#[cfg(test)]
mod tests {
    #[test]
    fn request_parsing() {
        use super::parse_request as p;
        assert_eq!(p("https://x.org/a"), ("GET".into(), "https://x.org/a".into(), String::new()));
        assert_eq!(p("POST https://x.org {\"a\": 1}"), ("POST".into(), "https://x.org".into(), "{\"a\": 1}".into()));
    }
}
