//! Small Windows helpers: single instance (a named pipe, the same as old installs), keep-awake, rounded
//! corners, opening folders / links, full paths of system programs. On Linux the same functions
//! come from `unixsys.rs`, on macOS from `macsys.rs`.

use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;

#[cfg(windows)]
pub fn pipe_name() -> String {
    let user = std::env::var("USERNAME")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "user".into());
    // a test copy (own settings organisation) never reaches the user's running app
    match std::env::var("CHAOXING_DESKTOP_SETTINGS_ORG").ok().filter(|s| !s.trim().is_empty()) {
        Some(org) => format!(r"\\.\pipe\lumi-gui-{user}-{}", org.trim()),
        None => format!(r"\\.\pipe\lumi-gui-{user}"),
    }
}

#[cfg(windows)]
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Another copy is running (this version or an old install): ask it to show its window.
#[cfg(windows)]
pub fn activate_running_instance() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, GENERIC_WRITE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, WriteFile, OPEN_EXISTING};
    unsafe {
        let h = CreateFileW(
            wide(&pipe_name()).as_ptr(),
            GENERIC_WRITE,
            0,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        );
        if h == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut written = 0u32;
        WriteFile(h, b"show".as_ptr(), 4, &mut written, std::ptr::null_mut());
        CloseHandle(h);
        true
    }
}

/// Serve the pipe: every connection is a "show yourself" request.
#[cfg(windows)]
pub fn serve_instance_pipe(on_show: impl Fn() + Send + 'static) {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_INBOUND;
    use windows_sys::Win32::System::Pipes::*;
    std::thread::spawn(move || {
        let name = wide(&pipe_name());
        loop {
            let h = unsafe {
                CreateNamedPipeW(
                    name.as_ptr(),
                    PIPE_ACCESS_INBOUND,
                    PIPE_TYPE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                    PIPE_UNLIMITED_INSTANCES,
                    512,
                    512,
                    0,
                    std::ptr::null(),
                )
            };
            if h == INVALID_HANDLE_VALUE {
                return;
            }
            unsafe {
                ConnectNamedPipe(h, std::ptr::null_mut());
            }
            on_show();
            unsafe {
                DisconnectNamedPipe(h);
                CloseHandle(h);
            }
        }
    });
}

#[cfg(unix)]
pub use crate::unixsock::{activate_running_instance, serve_instance_pipe};

/// Work area of the monitor under the mouse (where the app was just started from), in logical
/// pixels: (x, y, width, height, scale). None when it cannot be read.
#[cfg(windows)]
pub fn work_area() -> Option<(f32, f32, f32, f32, f32)> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if mon.is_null() || GetMonitorInfoW(mon, &mut info) == 0 {
            return None;
        }
        let (mut dx, mut dy) = (96u32, 96u32);
        let scale = if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) == 0 {
            dx as f32 / 96.0
        } else {
            1.0
        };
        let r = info.rcWork;
        let w = (r.right - r.left) as f32 / scale;
        let h = (r.bottom - r.top) as f32 / scale;
        (w > 0.0 && h > 0.0).then_some((r.left as f32 / scale, r.top as f32 / scale, w, h, scale))
    }
}

#[cfg(target_os = "macos")]
pub use crate::macsys::work_area;

#[cfg(not(any(windows, target_os = "macos")))]
pub fn work_area() -> Option<(f32, f32, f32, f32, f32)> {
    None
}

/// Keep the system awake while a run is active (the screen may still turn off). Applies to the
/// calling thread: call from the UI thread.
pub fn keep_awake(on: bool) -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Power::*;
        let flags = if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
        return SetThreadExecutionState(flags) != 0;
    }
    #[cfg(target_os = "linux")]
    return crate::unixsys::keep_awake(on);
    #[cfg(target_os = "macos")]
    return crate::macsys::keep_awake(on);
    #[allow(unreachable_code)]
    {
        let _ = on;
        false
    }
}

/// Windows 11 and macOS: round (or square while maximized) a frameless window's corners. Returns the
/// radius (0 on Windows 10, which has no rounded corners).
pub fn round_corners(hwnd: isize, rounded: bool) -> f32 {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
        const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
        let value: u32 = if rounded { 2 } else { 1 };
        let ok = DwmSetWindowAttribute(hwnd as _, DWMWA_WINDOW_CORNER_PREFERENCE, &value as *const u32 as _, 4) == 0;
        return if ok && rounded { 8.0 } else { 0.0 };
    }
    #[cfg(target_os = "macos")]
    return crate::macsys::round_corners(hwnd, rounded);
    #[allow(unreachable_code)]
    {
        let _ = (hwnd, rounded);
        0.0
    }
}

/// Open a folder, a file or an https link with its default program.
pub fn open(target: &str) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        ShellExecuteW(
            std::ptr::null_mut(),
            wide("open").as_ptr(),
            wide(target).as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
    #[cfg(target_os = "linux")]
    crate::unixsys::open(target);
    #[cfg(target_os = "macos")]
    crate::macsys::open(target);
}

pub fn open_url(url: &str) {
    if url.starts_with("https://") || url.starts_with("http://127.0.0.1") {
        open(url);
    }
}

pub fn open_path(p: &Path) {
    open(&p.to_string_lossy());
}

/// C:\Windows\System32\<name>: never just the name (Windows would look next to the exe first).
#[cfg(windows)]
pub fn system_exe(name: &str) -> PathBuf {
    let root = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join(name)
}

/// Shown in logs and settings instead of the real path (screenshots would show the user name).
#[cfg(windows)]
pub const DATA_DIR_TEXT: &str = r"%APPDATA%\Lumi";
#[cfg(target_os = "macos")]
pub const DATA_DIR_TEXT: &str = "~/Library/Application Support/Lumi";
#[cfg(not(any(windows, target_os = "macos")))]
pub const DATA_DIR_TEXT: &str = "~/.local/share/Lumi";

/// Who can read the saved account (settings page, disclaimer).
#[cfg(windows)]
pub const SECRET_NOTE: &str = "账号信息加密保存在本机（只有当前 Windows 用户能解密）";
#[cfg(target_os = "macos")]
pub const SECRET_NOTE: &str = "账号信息加密保存在本机（密钥在只有你能读的密钥文件里）";
#[cfg(not(any(windows, target_os = "macos")))]
pub const SECRET_NOTE: &str = "账号信息加密保存在本机（密钥在系统密钥环或只有你能读的密钥文件里）";

/// Put text on the clipboard (日志面板“复制当前日志”). False when the clipboard is busy.
#[cfg(windows)]
pub fn set_clipboard(text: &str) -> bool {
    use windows_sys::Win32::Foundation::GlobalFree;
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_UNICODETEXT: u32 = 13;
    // CRLF line ends: Notepad and chat boxes paste "\n" alone fine, older editors do not
    let wide: Vec<u16> = text
        .replace("\r\n", "\n")
        .replace('\n', "\r\n")
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        EmptyClipboard();
        let bytes = wide.len() * 2;
        let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        let mut ok = false;
        if !mem.is_null() {
            let p = GlobalLock(mem) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
                GlobalUnlock(mem);
                // the clipboard owns the memory once this succeeds
                ok = !SetClipboardData(CF_UNICODETEXT, mem).is_null();
            }
            if !ok {
                GlobalFree(mem);
            }
        }
        CloseClipboard();
        ok
    }
}

#[cfg(target_os = "macos")]
pub use crate::macsys::set_clipboard;
#[cfg(target_os = "linux")]
pub use crate::unixsys::set_clipboard;
