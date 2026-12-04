//! System audio: master/mic mute state and per-app volume.
//!
//! Windows uses the WASAPI session API, Linux `pactl` (PulseAudio / PipeWire).

/// One app that is currently playing audio.
#[derive(Debug, Clone, PartialEq)]
pub struct AppAudio {
    /// Lower-case executable name without extension, e.g. `spotify`.
    pub name: String,
    pub volume: f32,
    pub muted: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioState {
    pub volume: f32,
    pub muted: bool,
    pub mic_muted: Option<bool>,
    pub apps: Vec<AppAudio>,
}

impl AudioState {
    /// The app matching `query` (case-insensitive, by name part), if it is playing.
    pub fn app(&self, query: &str) -> Option<&AppAudio> {
        let q = normalize(query);
        if q.is_empty() {
            return None;
        }
        self.apps.iter().find(|a| a.name == q).or_else(|| self.apps.iter().find(|a| a.name.contains(&q)))
    }
}

/// `C:\…\Spotify.exe` / `Spotify` → `spotify`.
pub fn normalize(s: &str) -> String {
    let base = s.trim().rsplit(['/', '\\']).next().unwrap_or("");
    let base = base.strip_suffix(".exe").or_else(|| base.strip_suffix(".EXE")).unwrap_or(base);
    base.to_lowercase()
}

#[cfg(windows)]
mod imp {
    use super::{AppAudio, AudioState, normalize};
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        EDataFlow, IAudioSessionControl2, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume,
        MMDeviceEnumerator, eCapture, eConsole, eRender,
    };
    use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows::core::{Interface, PWSTR};

    type R<T> = windows::core::Result<T>;

    fn device(flow: EDataFlow) -> R<IMMDevice> {
        unsafe {
            // Harmless when COM is already initialized on this thread.
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            e.GetDefaultAudioEndpoint(flow, eConsole)
        }
    }

    fn endpoint(flow: EDataFlow) -> R<IAudioEndpointVolume> {
        unsafe { device(flow)?.Activate(CLSCTX_ALL, None) }
    }

    fn process_name(pid: u32) -> Option<String> {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
            let _ = CloseHandle(h);
            ok.then(|| normalize(&String::from_utf16_lossy(&buf[..len as usize])))
        }
    }

    /// Every audio session with its app name.
    fn sessions() -> R<Vec<(String, ISimpleAudioVolume)>> {
        unsafe {
            let mgr: IAudioSessionManager2 = device(eRender)?.Activate(CLSCTX_ALL, None)?;
            let list = mgr.GetSessionEnumerator()?;
            let mut out = Vec::new();
            for i in 0..list.GetCount()? {
                let Ok(ctl) = list.GetSession(i) else { continue };
                let Ok(ctl2) = ctl.cast::<IAudioSessionControl2>() else { continue };
                let pid = ctl2.GetProcessId().unwrap_or(0);
                if pid == 0 {
                    continue; // system sounds
                }
                let (Some(name), Ok(vol)) = (process_name(pid), ctl.cast::<ISimpleAudioVolume>()) else { continue };
                out.push((name, vol));
            }
            Ok(out)
        }
    }

    pub fn snapshot() -> Option<AudioState> {
        let out = endpoint(eRender).ok()?;
        unsafe {
            let mut apps: Vec<AppAudio> = Vec::new();
            for (name, vol) in sessions().unwrap_or_default() {
                if apps.iter().any(|a| a.name == name) {
                    continue;
                }
                apps.push(AppAudio {
                    name,
                    volume: vol.GetMasterVolume().unwrap_or(0.0),
                    muted: vol.GetMute().map(|b| b.as_bool()).unwrap_or(false),
                });
            }
            Some(AudioState {
                volume: out.GetMasterVolumeLevelScalar().unwrap_or(0.0),
                muted: out.GetMute().map(|b| b.as_bool()).unwrap_or(false),
                mic_muted: endpoint(eCapture).ok().and_then(|m| m.GetMute().ok()).map(|b| b.as_bool()),
                apps,
            })
        }
    }

    fn matching(app: &str) -> Result<Vec<ISimpleAudioVolume>, String> {
        let all = sessions().map_err(|e| e.to_string())?;
        let q = normalize(app);
        let exact: Vec<_> = all.iter().filter(|(n, _)| *n == q).map(|(_, v)| v.clone()).collect();
        let found = if exact.is_empty() {
            all.into_iter().filter(|(n, _)| !q.is_empty() && n.contains(&q)).map(|(_, v)| v).collect()
        } else {
            exact
        };
        if found.is_empty() { Err(format!("{app}: no audio")) } else { Ok(found) }
    }

    pub fn change_app(app: &str, delta: f32) -> Result<(), String> {
        for v in matching(app)? {
            unsafe {
                let cur = v.GetMasterVolume().unwrap_or(0.0);
                v.SetMasterVolume((cur + delta).clamp(0.0, 1.0), std::ptr::null()).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub fn toggle_app_mute(app: &str) -> Result<(), String> {
        let list = matching(app)?;
        unsafe {
            let muted = list[0].GetMute().map(|b| b.as_bool()).unwrap_or(false);
            for v in list {
                v.SetMute(!muted, std::ptr::null()).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }

    pub fn set_volume(v: f32) -> Result<(), String> {
        let ep = endpoint(eRender).map_err(|e| e.to_string())?;
        unsafe { ep.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null()).map_err(|e| e.to_string()) }
    }

    pub fn toggle_mic() -> Result<(), String> {
        let ep = endpoint(eCapture).map_err(|e| e.to_string())?;
        unsafe {
            let m = ep.GetMute().map_err(|e| e.to_string())?.as_bool();
            ep.SetMute(!m, std::ptr::null()).map_err(|e| e.to_string())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::{AppAudio, AudioState, normalize};
    use std::process::Command;

    fn pactl(args: &[&str]) -> Option<String> {
        let out = Command::new("pactl").args(args).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn percent(s: &str) -> Option<f32> {
        let p = s.find('%')?;
        let start = s[..p].rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + 1);
        s[start..p].parse::<f32>().ok().map(|v| v / 100.0)
    }

    fn mute(s: &str) -> bool {
        s.contains("yes")
    }

    /// (index, app name, volume, muted) of every playing stream.
    fn inputs() -> Vec<(String, AppAudio)> {
        let Some(text) = pactl(&["list", "sink-inputs"]) else { return Vec::new() };
        let mut out = Vec::new();
        for block in text.split("Sink Input #").skip(1) {
            let idx = block.lines().next().unwrap_or("").trim().to_owned();
            let mut app = AppAudio { name: String::new(), volume: 0.0, muted: false };
            let mut name = String::new();
            for line in block.lines().map(str::trim) {
                if let Some(v) = line.strip_prefix("Mute:") {
                    app.muted = mute(v);
                } else if line.starts_with("Volume:") {
                    app.volume = percent(line).unwrap_or(0.0);
                } else if let Some(v) = line.strip_prefix("application.process.binary = ") {
                    app.name = normalize(v.trim_matches('"'));
                } else if let Some(v) = line.strip_prefix("application.name = ") {
                    name = normalize(v.trim_matches('"'));
                }
            }
            if app.name.is_empty() {
                app.name = name;
            }
            out.push((idx, app));
        }
        out
    }

    pub fn snapshot() -> Option<AudioState> {
        let volume = percent(&pactl(&["get-sink-volume", "@DEFAULT_SINK@"])?)?;
        let mut apps: Vec<AppAudio> = Vec::new();
        for (_, a) in inputs() {
            if !apps.iter().any(|b| b.name == a.name) {
                apps.push(a);
            }
        }
        Some(AudioState {
            volume,
            muted: pactl(&["get-sink-mute", "@DEFAULT_SINK@"]).is_some_and(|s| mute(&s)),
            mic_muted: pactl(&["get-source-mute", "@DEFAULT_SOURCE@"]).map(|s| mute(&s)),
            apps,
        })
    }

    fn matching(app: &str) -> Result<Vec<String>, String> {
        let q = normalize(app);
        let all = inputs();
        let mut found: Vec<String> = all.iter().filter(|(_, a)| a.name == q).map(|(i, _)| i.clone()).collect();
        if found.is_empty() {
            found = all.into_iter().filter(|(_, a)| !q.is_empty() && a.name.contains(&q)).map(|(i, _)| i).collect();
        }
        if found.is_empty() { Err(format!("{app}: no audio")) } else { Ok(found) }
    }

    pub fn change_app(app: &str, delta: f32) -> Result<(), String> {
        let step = format!("{:+.0}%", delta * 100.0);
        for i in matching(app)? {
            pactl(&["set-sink-input-volume", &i, &step]).ok_or("pactl failed")?;
        }
        Ok(())
    }

    pub fn toggle_app_mute(app: &str) -> Result<(), String> {
        for i in matching(app)? {
            pactl(&["set-sink-input-mute", &i, "toggle"]).ok_or("pactl failed")?;
        }
        Ok(())
    }

    pub fn set_volume(v: f32) -> Result<(), String> {
        let p = format!("{:.0}%", v.clamp(0.0, 1.0) * 100.0);
        pactl(&["set-sink-volume", "@DEFAULT_SINK@", &p]).map(|_| ()).ok_or_else(|| "pactl failed".into())
    }

    pub fn toggle_mic() -> Result<(), String> {
        pactl(&["set-source-mute", "@DEFAULT_SOURCE@", "toggle"]).map(|_| ()).ok_or_else(|| "pactl failed".into())
    }
}

pub use imp::{change_app, set_volume, snapshot, toggle_app_mute, toggle_mic};

/// Whether a camera is in use right now (Windows privacy registry), `None` if unknown.
pub fn camera_in_use() -> Option<bool> {
    #[cfg(windows)]
    {
        windows_camera()
    }
    #[cfg(not(windows))]
    {
        // Any process holding /dev/video* open.
        let mut found = false;
        for p in std::fs::read_dir("/proc").ok()?.flatten() {
            let Ok(fds) = std::fs::read_dir(p.path().join("fd")) else { continue };
            if fds.flatten().any(|f| {
                std::fs::read_link(f.path()).is_ok_and(|l| l.to_string_lossy().starts_with("/dev/video"))
            }) {
                found = true;
                break;
            }
        }
        Some(found)
    }
}

#[cfg(windows)]
fn windows_camera() -> Option<bool> {
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, RRF_RT_REG_QWORD, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
    };
    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }
    /// True if any app below `key` has started but not stopped using the camera.
    unsafe fn scan(key: HKEY, depth: u32) -> bool {
        let mut i = 0;
        loop {
            let mut name = [0u16; 512];
            let mut len = name.len() as u32;
            let r = unsafe {
                RegEnumKeyExW(key, i, name.as_mut_ptr(), &mut len, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut())
            };
            if r != 0 {
                return false;
            }
            i += 1;
            let mut stop: u64 = 1;
            let mut size = 8u32;
            let value = wide("LastUsedTimeStop");
            let got = unsafe {
                RegGetValueW(key, name.as_ptr(), value.as_ptr(), RRF_RT_REG_QWORD, std::ptr::null_mut(), (&mut stop as *mut u64).cast(), &mut size)
            };
            if got == 0 && stop == 0 {
                return true;
            }
            if depth > 0 {
                let mut sub: HKEY = std::ptr::null_mut();
                if unsafe { RegOpenKeyExW(key, name.as_ptr(), 0, KEY_READ, &mut sub) } == 0 {
                    let hit = unsafe { scan(sub, depth - 1) };
                    unsafe { RegCloseKey(sub) };
                    if hit {
                        return true;
                    }
                }
            }
        }
    }
    let path = wide(r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\webcam");
    let mut key: HKEY = std::ptr::null_mut();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_READ, &mut key) != 0 {
            return None;
        }
        let hit = scan(key, 1);
        RegCloseKey(key);
        Some(hit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_normalized() {
        assert_eq!(normalize(r"C:\Program Files\Spotify\Spotify.exe"), "spotify");
        assert_eq!(normalize("Discord"), "discord");
        let s = AudioState {
            apps: vec![AppAudio { name: "discordptb".into(), volume: 0.5, muted: false }],
            ..Default::default()
        };
        assert!(s.app("Discord").is_some());
        assert!(s.app("").is_none());
    }
}

#[cfg(test)]
mod live_tests {
    /// Reads the real audio state (run with `--ignored`).
    #[test]
    #[ignore]
    fn reads_system_state() {
        let s = super::snapshot().expect("audio state");
        println!("{s:?} camera={:?}", super::camera_in_use());
    }
}
