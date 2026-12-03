//! Per-user installation (no admin rights): the running exe copies itself.
//!
//! Windows: `%LOCALAPPDATA%\Programs\Bismuth\bismuth.exe`, Start-menu/desktop shortcuts,
//! an entry in "Installed apps" (HKCU uninstall key, runs `bismuth.exe --uninstall`).
//! Linux: `~/.local/bin/bismuth`, a `.desktop` launcher and icon in `~/.local/share`.
//! Profiles and settings live elsewhere (`profile::store::config_dir`) and are kept.

use std::path::{Path, PathBuf};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub start_menu: bool,
    pub desktop: bool,
    pub autostart: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { start_menu: true, desktop: false, autostart: false }
    }
}

/// What is installed already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub exe: PathBuf,
    pub version: String,
}

pub fn install_dir() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("Programs").join("Bismuth")
    }
    #[cfg(not(windows))]
    {
        home().join(".local").join("bin")
    }
}

#[cfg(not(windows))]
fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

pub fn installed_exe() -> PathBuf {
    install_dir().join(if cfg!(windows) { "bismuth.exe" } else { "bismuth" })
}

fn version_file() -> PathBuf {
    #[cfg(windows)]
    {
        install_dir().join("version.txt")
    }
    #[cfg(not(windows))]
    {
        crate::profile::store::config_dir().join("installed-version.txt")
    }
}

pub fn detect() -> Option<Installed> {
    let exe = installed_exe();
    exe.is_file().then(|| Installed { version: std::fs::read_to_string(version_file()).unwrap_or_default().trim().to_owned(), exe })
}

/// Whether this process is the installed copy.
pub fn running_installed() -> bool {
    let (Ok(me), Ok(inst)) = (std::env::current_exe().and_then(|p| p.canonicalize()), installed_exe().canonicalize()) else {
        return false;
    };
    me == inst
}

/// Compare dotted versions numerically (`0.10.0` > `0.9.3`).
pub fn newer(a: &str, b: &str) -> bool {
    let parse = |v: &str| v.split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    parse(a) > parse(b)
}

/// Progress reported while installing.
pub type Progress<'a> = &'a dyn Fn(&'static str);

pub fn install(opts: &Options, progress: Progress) -> Result<PathBuf, String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let dir = install_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    progress("install.step.stop");
    stop_running();
    progress("install.step.copy");
    let target = installed_exe();
    copy_exe(&me, &target)?;
    std::fs::write(version_file(), VERSION).map_err(|e| e.to_string())?;
    progress("install.step.shortcuts");
    os::shortcuts(&target, opts)?;
    progress("install.step.register");
    os::register(&target)?;
    super::set_autostart_for(&target, opts.autostart)?;
    progress("install.step.done");
    Ok(target)
}

/// Copy, retrying briefly while a just-closed old copy still holds the file.
fn copy_exe(from: &Path, to: &Path) -> Result<(), String> {
    if from.canonicalize().ok() == to.canonicalize().ok() {
        return Ok(());
    }
    let tmp = to.with_extension("new");
    std::fs::copy(from, &tmp).map_err(|e| e.to_string())?;
    let mut last = String::new();
    for _ in 0..20 {
        match std::fs::rename(&tmp, to) {
            Ok(()) => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(to, std::fs::Permissions::from_mode(0o755));
                }
                return Ok(());
            }
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    let _ = std::fs::remove_file(&tmp);
    Err(last)
}

/// End other running Bismuth processes so the exe can be replaced.
fn stop_running() {
    os::stop_others();
}

/// Remove shortcuts, registration, autostart and the program. Profiles are kept unless
/// `remove_data` is set.
pub fn uninstall(remove_data: bool) -> Result<(), String> {
    let _ = super::set_autostart_for(&installed_exe(), false);
    os::remove_shortcuts();
    os::unregister();
    let _ = std::fs::remove_file(version_file());
    if remove_data {
        let _ = std::fs::remove_dir_all(crate::profile::store::config_dir());
    }
    os::remove_program()
}

pub fn launch(exe: &Path) -> Result<(), String> {
    std::process::Command::new(exe).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(windows)]
mod os {
    use super::Options;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;

    const NO_WINDOW: u32 = 0x0800_0000;
    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Bismuth";

    fn powershell(script: &str, env: &[(&str, &str)]) -> Result<(), String> {
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]).creation_flags(NO_WINDOW);
        for (k, v) in env {
            c.env(k, v);
        }
        let out = c.output().map_err(|e| e.to_string())?;
        if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_owned()) }
    }

    fn start_menu_link() -> std::path::PathBuf {
        std::env::var_os("APPDATA").map(std::path::PathBuf::from).unwrap_or_default().join(r"Microsoft\Windows\Start Menu\Programs\Bismuth.lnk")
    }

    pub fn shortcuts(exe: &Path, o: &Options) -> Result<(), String> {
        remove_shortcuts();
        let mut links = Vec::new();
        if o.start_menu {
            links.push(start_menu_link().to_string_lossy().into_owned());
        }
        if o.desktop {
            links.push("DESKTOP".into());
        }
        if links.is_empty() {
            return Ok(());
        }
        // Paths travel in environment variables: no quoting problems.
        let script = r#"$sh = New-Object -ComObject WScript.Shell
foreach ($l in $env:BISMUTH_LINKS.Split('|')) {
  if ($l -eq 'DESKTOP') { $l = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Bismuth.lnk' }
  $s = $sh.CreateShortcut($l); $s.TargetPath = $env:BISMUTH_EXE; $s.WorkingDirectory = Split-Path $env:BISMUTH_EXE
  $s.IconLocation = $env:BISMUTH_EXE; $s.Description = 'Bismuth'; $s.Save()
}"#;
        powershell(script, &[("BISMUTH_LINKS", &links.join("|")), ("BISMUTH_EXE", &exe.to_string_lossy())])
    }

    pub fn remove_shortcuts() {
        let _ = std::fs::remove_file(start_menu_link());
        let _ = powershell(
            "Remove-Item -ErrorAction SilentlyContinue (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Bismuth.lnk')",
            &[],
        );
    }

    fn reg(args: &[&str]) -> Result<(), String> {
        let out = Command::new("reg").args(args).creation_flags(NO_WINDOW).output().map_err(|e| e.to_string())?;
        if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_owned()) }
    }

    pub fn register(exe: &Path) -> Result<(), String> {
        let exe_s = exe.to_string_lossy();
        let dir = exe.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
        let size_kb = (std::fs::metadata(exe).map(|m| m.len()).unwrap_or(0) / 1024).to_string();
        let uninstall = format!("\"{exe_s}\" --uninstall");
        for (name, kind, value) in [
            ("DisplayName", "REG_SZ", "Bismuth"),
            ("DisplayVersion", "REG_SZ", super::VERSION),
            ("Publisher", "REG_SZ", "Bismuth contributors"),
            ("DisplayIcon", "REG_SZ", &exe_s),
            ("InstallLocation", "REG_SZ", &dir),
            ("UninstallString", "REG_SZ", &uninstall),
            ("EstimatedSize", "REG_DWORD", &size_kb),
            ("NoModify", "REG_DWORD", "1"),
            ("NoRepair", "REG_DWORD", "1"),
        ] {
            reg(&["add", KEY, "/v", name, "/t", kind, "/d", value, "/f"])?;
        }
        Ok(())
    }

    pub fn unregister() {
        let _ = reg(&["delete", KEY, "/f"]);
    }

    pub fn stop_others() {
        let me = std::process::id().to_string();
        let _ = Command::new("taskkill")
            .args(["/F", "/FI", "IMAGENAME eq bismuth.exe", "/FI", &format!("PID ne {me}")])
            .creation_flags(NO_WINDOW)
            .output();
        std::thread::sleep(std::time::Duration::from_millis(300));
    }

    /// The running exe cannot delete itself: a hidden shell removes the folder after we exit.
    pub fn remove_program() -> Result<(), String> {
        let dir = super::install_dir();
        Command::new("cmd")
            .arg("/C")
            .raw_arg(format!("ping -n 3 127.0.0.1 >nul & rmdir /s /q \"{}\"", dir.display()))
            .creation_flags(NO_WINDOW)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

#[cfg(not(windows))]
mod os {
    use super::{Options, home};
    use std::path::{Path, PathBuf};

    fn desktop_file() -> PathBuf {
        home().join(".local/share/applications/bismuth.desktop")
    }

    fn icon_file() -> PathBuf {
        home().join(".local/share/icons/hicolor/256x256/apps/bismuth.png")
    }

    pub fn shortcuts(exe: &Path, o: &Options) -> Result<(), String> {
        remove_shortcuts();
        let icon = icon_file();
        std::fs::create_dir_all(icon.parent().unwrap_or(Path::new("."))).map_err(|e| e.to_string())?;
        image::RgbaImage::from_raw(256, 256, crate::theme::app_icon::rgba(256))
            .ok_or("icon")?
            .save(&icon)
            .map_err(|e| e.to_string())?;
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=Bismuth\nComment=Stream Deck controller\nExec=\"{}\"\nIcon=bismuth\nCategories=Utility;\nTerminal=false\n",
            exe.display()
        );
        if o.start_menu {
            crate::profile::store::write_atomic(&desktop_file(), entry.as_bytes()).map_err(|e| e.to_string())?;
        }
        if o.desktop
            && let Some(d) = std::env::var_os("XDG_DESKTOP_DIR").map(PathBuf::from).or_else(|| Some(home().join("Desktop")))
            && d.is_dir()
        {
            crate::profile::store::write_atomic(&d.join("bismuth.desktop"), entry.as_bytes()).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn remove_shortcuts() {
        let _ = std::fs::remove_file(desktop_file());
        let _ = std::fs::remove_file(home().join("Desktop/bismuth.desktop"));
    }

    pub fn register(_exe: &Path) -> Result<(), String> {
        Ok(())
    }

    pub fn unregister() {
        let _ = std::fs::remove_file(icon_file());
    }

    pub fn stop_others() {
        let me = std::process::id();
        let Ok(rd) = std::fs::read_dir("/proc") else { return };
        for e in rd.flatten() {
            let Ok(pid) = e.file_name().to_string_lossy().parse::<u32>() else { continue };
            if pid != me && std::fs::read_to_string(e.path().join("comm")).is_ok_and(|c| c.trim() == "bismuth") {
                let _ = std::process::Command::new("kill").arg(pid.to_string()).status();
            }
        }
    }

    pub fn remove_program() -> Result<(), String> {
        // Unix can delete a running binary.
        std::fs::remove_file(super::installed_exe()).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_compare() {
        assert!(super::newer("0.10.0", "0.9.3"));
        assert!(super::newer("1.0.0", "0.99"));
        assert!(!super::newer("0.1.0", "0.1.0"));
        assert!(super::newer("0.1.0", ""));
    }
}
