use std::process::{Command, Stdio};

pub fn process_running(name: &str) -> bool {
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return false;
    };
    dir.flatten().any(|e| {
        std::fs::read_to_string(e.path().join("comm"))
            .map(|c| c.trim().eq_ignore_ascii_case(name))
            .unwrap_or(false)
    })
}

fn detached(cmd: &mut Command) -> Result<(), String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub fn shell_open(target: &str) -> Result<(), String> {
    detached(Command::new("xdg-open").arg(target))
}

pub fn run_command(cmd: &str) -> Result<(), String> {
    detached(Command::new("sh").arg("-c").arg(cmd))
}

/// Executable name of the active X11 window (via `_NET_ACTIVE_WINDOW` and `_NET_WM_PID`).
/// Wayland offers no such query, so this returns `None` there.
pub fn active_app() -> Option<String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt};
    thread_local! {
        static CONN: Option<(x11rb::rust_connection::RustConnection, usize)> = x11rb::connect(None).ok();
    }
    CONN.with(|c| {
        let (conn, screen) = c.as_ref()?;
        let root = conn.setup().roots.get(*screen)?.root;
        let atom = |name: &[u8]| {
            conn.intern_atom(false, name)
                .ok()?
                .reply()
                .ok()
                .map(|r| r.atom)
        };
        let active = conn
            .get_property(
                false,
                root,
                atom(b"_NET_ACTIVE_WINDOW")?,
                AtomEnum::WINDOW,
                0,
                1,
            )
            .ok()?
            .reply()
            .ok()?;
        let win = active.value32()?.next()?;
        if win == 0 {
            return None;
        }
        let pid = conn
            .get_property(false, win, atom(b"_NET_WM_PID")?, AtomEnum::CARDINAL, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        let pid = pid.value32()?.next()?;
        let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
        exe.file_name().map(|n| n.to_string_lossy().to_lowercase())
    })
}

pub fn exe_icon(_path: &str, _size: u32) -> Option<image::RgbaImage> {
    None
}

fn autostart_file() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
        .unwrap_or_default();
    base.join("autostart").join("bismuth.desktop")
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let f = autostart_file();
    if !on {
        return match std::fs::remove_file(&f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let text = format!(
        "[Desktop Entry]\nType=Application\nName=Bismuth\nExec=\"{}\" --minimized\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    );
    crate::profile::store::write_atomic(&f, text.as_bytes()).map_err(|e| e.to_string())
}
