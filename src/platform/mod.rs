//! OS specific helpers: launching things, the active window, autostart, tray, app icons.

pub mod audio;
pub mod executor;
pub mod install;
pub mod tray;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as os;
#[cfg(windows)]
use windows as os;

use crossbeam_channel::{Receiver, unbounded};
pub use executor::Executor;
use std::time::Duration;

/// Whether the official Elgato software appears to be running (used to explain a busy device).
pub fn elgato_app_running() -> bool {
    #[cfg(windows)]
    {
        os::process_running("StreamDeck.exe")
    }
    #[cfg(target_os = "linux")]
    {
        os::process_running("streamdeck")
    }
}

pub fn open_url(url: &str) -> Result<(), String> {
    let url = if url.contains("://") || url.starts_with("mailto:") {
        url.to_owned()
    } else {
        format!("https://{url}")
    };
    os::shell_open(&url)
}

/// Start a program or open a file/folder with its default application.
pub fn open_app(path: &str) -> Result<(), String> {
    os::shell_open(path.trim().trim_matches('"'))
}

/// Run a shell command line (`cmd /C` on Windows, `sh -c` on Linux).
pub fn run_command(cmd: &str) -> Result<(), String> {
    os::run_command(cmd)
}

/// Start this exe (or the installed copy) with the system, minimized to the tray.
pub fn lock_screen() -> Result<(), String> {
    #[cfg(windows)]
    return os::run_command("rundll32.exe user32.dll,LockWorkStation");
    #[cfg(not(windows))]
    return os::run_command("loginctl lock-session || xdg-screensaver lock");
}

/// Minimize or (un)maximize the foreground window.
pub fn window(maximize: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsZoomed, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE, ShowWindow};
        unsafe {
            let h = GetForegroundWindow();
            if h.is_null() {
                return Err("no window".into());
            }
            let cmd = if !maximize {
                SW_MINIMIZE
            } else if IsZoomed(h) != 0 {
                SW_RESTORE
            } else {
                SW_MAXIMIZE
            };
            ShowWindow(h, cmd);
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        os::run_command(if maximize {
            "wmctrl -r :ACTIVE: -b toggle,maximized_vert,maximized_horz"
        } else {
            "xdotool getactivewindow windowminimize"
        })
    }
}

pub fn sleep() -> Result<(), String> {
    #[cfg(windows)]
    return os::run_command(
        "powershell -NoProfile -WindowStyle Hidden -Command \"Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Application]::SetSuspendState('Suspend', $false, $false)\"",
    );
    #[cfg(not(windows))]
    return os::run_command("systemctl suspend");
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let exe = if install::running_installed() || !install::installed_exe().is_file() {
        std::env::current_exe().map_err(|e| e.to_string())?
    } else {
        install::installed_exe()
    };
    set_autostart_for(&exe, on)
}

pub fn set_autostart_for(exe: &std::path::Path, on: bool) -> Result<(), String> {
    os::set_autostart(exe, on)
}

/// The program's icon (Windows .exe/.dll/.ico; `None` elsewhere).
pub fn exe_icon(path: &str, size: u32) -> Option<image::RgbaImage> {
    os::exe_icon(path.trim().trim_matches('"'), size)
}

/// Extract the icon of `path` into the icon cache and return the PNG path.
pub fn cache_exe_icon(path: &str) -> Option<String> {
    let img = exe_icon(path, 128)?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&path.trim().to_lowercase(), &mut h);
    let file = crate::profile::store::icons_dir()
        .join(format!("{:016x}.png", std::hash::Hasher::finish(&h)));
    std::fs::create_dir_all(file.parent()?).ok()?;
    img.save(&file).ok()?;
    Some(file.to_string_lossy().into_owned())
}

/// Executable name of the focused window (lower case), polled on a background thread.
/// Sends each change; `wake` is called after sending.
pub fn watch_active_app(wake: impl Fn() + Send + 'static) -> Receiver<String> {
    let (tx, rx) = unbounded();
    std::thread::Builder::new()
        .name("bismuth-focus".into())
        .spawn(move || {
            let mut last = None;
            loop {
                let now = os::active_app();
                if now.is_some() && now != last {
                    if tx.send(now.clone().unwrap_or_default()).is_err() {
                        return;
                    }
                    wake();
                    last = now;
                }
                std::thread::sleep(Duration::from_millis(700));
            }
        })
        .expect("spawn focus thread");
    rx
}

/// File name of our own executable (lower case), so focusing Bismuth does not switch profiles.
pub fn own_exe_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()))
        .unwrap_or_default()
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn extracts_exe_icon() {
        let img = super::exe_icon(r"C:\Windows\System32\notepad.exe", 128).expect("notepad has an icon");
        assert!(img.width() >= 32 && img.height() >= 32);
        assert!(img.pixels().any(|p| p.0[3] > 0), "icon is not fully transparent");
    }
}
