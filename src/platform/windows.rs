use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::process::Command;
use windows_sys::Win32::Foundation::{CloseHandle, HWND};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, ReleaseDC,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, GetForegroundWindow, GetIconInfo, GetWindowThreadProcessId, HICON, ICONINFO,
    PrivateExtractIconsW,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn wide(s: &str) -> Vec<u16> {
    std::ffi::OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn process_running(exe: &str) -> bool {
    Command::new("tasklist")
        .args(["/FI", &format!("IMAGENAME eq {exe}"), "/NH"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .to_lowercase()
                .contains(&exe.to_lowercase())
        })
        .unwrap_or(false)
}

/// Open a file, folder, URL or program through the shell (`start`), without a console window.
pub fn shell_open(target: &str) -> Result<(), String> {
    Command::new("cmd")
        .args(["/C", "start", ""])
        .raw_arg(format!("\"{}\"", target.replace('"', "")))
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub fn run_command(cmd: &str) -> Result<(), String> {
    Command::new("cmd")
        .arg("/C")
        .raw_arg(cmd)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// File name of the foreground window's executable, lower case (e.g. `obs64.exe`).
pub fn active_app() -> Option<String> {
    unsafe {
        let hwnd: HWND = GetForegroundWindow();
        if hwnd.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == 0 {
            return None;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        std::path::Path::new(&path)
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
    }
}

/// The program's icon as RGBA (largest up to `size`), from an .exe/.dll/.ico.
pub fn exe_icon(path: &str, size: u32) -> Option<image::RgbaImage> {
    unsafe {
        let w = wide(path);
        let mut icon: HICON = std::ptr::null_mut();
        let mut id = 0u32;
        let n = PrivateExtractIconsW(
            w.as_ptr(),
            0,
            size as i32,
            size as i32,
            &mut icon,
            &mut id,
            1,
            0,
        );
        if n == 0 || n == u32::MAX || icon.is_null() {
            return None;
        }
        let img = hicon_to_rgba(icon);
        DestroyIcon(icon);
        img
    }
}

unsafe fn hicon_to_rgba(icon: HICON) -> Option<image::RgbaImage> {
    unsafe {
        let mut info = ICONINFO::default();
        if GetIconInfo(icon, &mut info) == 0 {
            return None;
        }
        let cleanup = |info: &ICONINFO| {
            DeleteObject(info.hbmColor as _);
            DeleteObject(info.hbmMask as _);
        };
        if info.hbmColor.is_null() {
            cleanup(&info);
            return None;
        }
        let mut bm = BITMAP::default();
        GetObjectW(
            info.hbmColor as _,
            size_of::<BITMAP>() as i32,
            &mut bm as *mut _ as *mut _,
        );
        let (w, h) = (bm.bmWidth.max(0) as u32, bm.bmHeight.max(0) as u32);
        if w == 0 || h == 0 || w > 1024 || h > 1024 {
            cleanup(&info);
            return None;
        }
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(std::ptr::null_mut());
        let lines = GetDIBits(
            dc,
            info.hbmColor,
            0,
            h,
            px.as_mut_ptr() as *mut _,
            &mut bmi,
            DIB_RGB_COLORS,
        );
        ReleaseDC(std::ptr::null_mut(), dc);
        cleanup(&info);
        if lines == 0 {
            return None;
        }
        // BGRA → RGBA. Old icons have no alpha channel: treat them as opaque.
        let has_alpha = px.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
        for p in px.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
            if !has_alpha {
                p[3] = 255;
            }
        }
        image::RgbaImage::from_raw(w, h, px)
    }
}

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

pub fn set_autostart(on: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut cmd = Command::new("reg");
    if on {
        cmd.args(["add", RUN_KEY, "/v", "Bismuth", "/t", "REG_SZ", "/f", "/d"])
            .arg(format!("\"{}\" --minimized", exe.display()));
    } else {
        cmd.args(["delete", RUN_KEY, "/v", "Bismuth", "/f"]);
    }
    let out = cmd
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    // Deleting a value that does not exist is fine.
    if out.status.success() || !on {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}
