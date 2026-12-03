//! OS specific helpers.

#[cfg(windows)]
mod windows;
#[cfg(target_os = "linux")]
mod linux;

/// Whether the official Elgato software appears to be running (used to explain a busy device).
pub fn elgato_app_running() -> bool {
    #[cfg(windows)]
    {
        windows::process_running("StreamDeck.exe")
    }
    #[cfg(target_os = "linux")]
    {
        linux::process_running("streamdeck")
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        false
    }
}
