//! 屏幕读题 on the desktop: the hotkey / tray entry / the page's 读题, the panel, and a thread that
//! runs `xxt_core::screenread::run` against the window the user had in front. The 屏幕读题 page of
//! the main window shows the same reading as the panel.

use crate::app::{self, App};
use crate::{Ctl, ScreenItem, ScreenPanel, Theme};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use xxt_core::screenread::{self as core, Options};

static BUSY: AtomicBool = AtomicBool::new(false);

thread_local! {
    static PANEL: RefCell<Option<ScreenPanel>> = const { RefCell::new(None) };
}

/// A PNG data URL from RGBA pixels (the screenshot fallback).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn png_data_url(w: u32, h: u32, rgba: &[u8]) -> Option<String> {
    use base64::Engine;
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().ok()?;
        wr.write_image_data(rgba).ok()?;
    }
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(out)
    ))
}

fn panel(a: &App) -> Option<ScreenPanel> {
    PANEL.with(|p| {
        if p.borrow().is_none() {
            let w = ScreenPanel::new().ok()?;
            w.on_reread(|| app::ui(start));
            w.on_close_panel(|| {
                PANEL.with(|p| {
                    if let Some(w) = p.borrow().as_ref() {
                        let _ = w.hide();
                    }
                })
            });
            *p.borrow_mut() = Some(w);
        }
        let w = p.borrow().as_ref()?.clone_strong();
        let t = a.w.global::<Theme>();
        w.global::<Theme>().set_dark(t.get_dark());
        w.global::<Theme>().set_motion(t.get_motion());
        Some(w)
    })
}

/// One report of the reading, on the panel and on the 屏幕读题 page.
fn show(a: &App, v: &serde_json::Value) {
    let c = a.w.global::<Ctl>();
    let phase = v["phase"].as_str();
    let message = slint::SharedString::from(v["message"].as_str().unwrap_or(""));
    let items = v["items"].as_array().map(|items| {
        let rows: Vec<ScreenItem> = items
            .iter()
            .map(|i| ScreenItem {
                no: i["no"].as_i64().unwrap_or(0) as i32,
                title: i["title"].as_str().unwrap_or("").into(),
                answer: i["answer"].as_str().unwrap_or("").into(),
                source: i["source"].as_str().unwrap_or("").into(),
                state: i["state"].as_str().unwrap_or("").into(),
            })
            .collect();
        ModelRc::new(VecModel::from(rows))
    });
    if let Some(phase) = phase {
        c.set_screen_phase(phase.into());
    }
    c.set_screen_message(message.clone());
    if let Some(items) = &items {
        c.set_screen_items(items.clone());
    }
    PANEL.with(|p| {
        let Some(w) = p.borrow().as_ref().map(|w| w.clone_strong()) else {
            return;
        };
        if let Some(phase) = phase {
            w.set_phase(phase.into());
        }
        w.set_message(message);
        if let Some(items) = items {
            w.set_items(items);
        }
    })
}

fn set_busy(a: &App, busy: bool) {
    a.w.global::<Ctl>().set_screen_busy(busy);
    PANEL.with(|p| {
        if let Some(w) = p.borrow().as_ref() {
            w.set_busy(busy);
        }
    });
}

/// 读题 on the 屏幕读题 page: the page being read is behind Lumi, so Lumi goes to the taskbar first
/// and reads the window that comes to the front.
pub fn read_behind(a: &mut App) {
    crate::window_minimize(a);
    slint::Timer::single_shot(std::time::Duration::from_millis(900), || app::ui(start));
}

/// Not made for macOS yet: its page, hotkey and 新功能 step are left out there.
pub const AVAILABLE: bool = cfg!(not(target_os = "macos"));

/// The hotkey, the tray entry and the panel's 重新读取.
pub fn start(a: &mut App) {
    if !AVAILABLE {
        return;
    }
    if !core::enabled(&a.config()) {
        crate::show_window(a);
        a.ctl().set_page("screen".into());
        a.toast("请先在“屏幕读题”页打开屏幕读题");
        return;
    }
    #[cfg(windows)]
    let target = {
        // the panel itself when 重新读取 is clicked: read the window that was read last time
        let fg = crate::screenread_win::foreground();
        let ours = fg == crate::hwnd(a) || PANEL.with(|p| p.borrow().as_ref().is_some_and(|w| fg == panel_hwnd(w)));
        if ours {
            LAST.with(|l| l.get())
        } else {
            fg
        }
    };
    #[cfg(not(windows))]
    let target = 0isize;
    #[cfg(windows)]
    if target == 0 {
        a.toast("先切到题目页面，再按快捷键读题");
        return;
    }
    if BUSY.swap(true, Ordering::SeqCst) {
        crate::gui_log("屏幕读题：上一次还没读完");
        return;
    }
    crate::gui_log("屏幕读题：开始读取");
    #[cfg(windows)]
    LAST.with(|l| l.set(target));
    let Some(w) = panel(a) else {
        BUSY.store(false, Ordering::SeqCst);
        return;
    };
    set_busy(a, true);
    show(a, &serde_json::json!({"phase": "reading", "message": "正在读取页面…", "items": []}));
    let _ = w.show();
    let ini = a.config();
    std::thread::spawn(move || {
        let tiku = xxt_core::answer::Tiku::from_config(&ini);
        let opts = Options::from_ini(&ini);
        let result = read(target, &tiku, opts);
        BUSY.store(false, Ordering::SeqCst);
        app::ui(move |a| {
            set_busy(a, false);
            if let Err(e) = result {
                crate::gui_log(&format!("屏幕读题：{e}"));
                show(a, &serde_json::json!({"phase": "error", "message": e}));
            }
        });
    });
}

fn read(target: isize, tiku: &xxt_core::answer::Tiku, opts: Options) -> Result<(), String> {
    let mut report = |v: serde_json::Value| {
        // the stages, not the questions
        crate::gui_log(&format!(
            "屏幕读题：{} {}",
            v["phase"].as_str().unwrap_or(""),
            v["message"].as_str().unwrap_or("")
        ));
        app::ui(move |a| show(a, &v))
    };
    #[cfg(windows)]
    {
        let mut screen = crate::screenread_win::WinScreen::new(target)?;
        core::run(&mut screen, tiku, opts, &mut report).map(|_| ())
    }
    #[cfg(target_os = "linux")]
    {
        let _ = target;
        let mut screen = crate::screenread_linux::AtspiScreen::new()?;
        core::run(&mut screen, tiku, opts, &mut report).map(|_| ())
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (target, tiku, opts, &mut report);
        Err("这个系统上还没有屏幕读题".into())
    }
}

#[cfg(windows)]
thread_local! {
    static LAST: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
}

#[cfg(windows)]
fn panel_hwnd(w: &ScreenPanel) -> isize {
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::WinitWindowAccessor;
    w.window()
        .with_winit_window(|win| match win.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
            _ => 0,
        })
        .unwrap_or(0)
}

// ------------------------------------------------------------------ hotkey

/// "Ctrl+Alt+Q" -> (modifiers, virtual key). None when it cannot be a hotkey.
pub fn parse_hotkey(text: &str) -> Option<(u32, u32)> {
    const ALT: u32 = 1;
    const CTRL: u32 = 2;
    const SHIFT: u32 = 4;
    const WIN: u32 = 8;
    let mut mods = 0;
    let mut key = None;
    for part in text.split('+').map(|p| p.trim().to_ascii_uppercase()) {
        match part.as_str() {
            "CTRL" | "CONTROL" => mods |= CTRL,
            "ALT" => mods |= ALT,
            "SHIFT" => mods |= SHIFT,
            "WIN" | "SUPER" | "META" => mods |= WIN,
            p if p.len() == 1 && p.chars().all(|c| c.is_ascii_alphanumeric()) => key = Some(p.as_bytes()[0] as u32),
            p if p.starts_with('F') && p.len() <= 3 => {
                let n: u32 = p[1..].parse().ok()?;
                if (1..=12).contains(&n) {
                    key = Some(0x70 + n - 1);
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    }
    // a bare letter would take that key away from every program
    if mods & (CTRL | ALT | WIN) == 0 {
        return None;
    }
    key.map(|k| (mods, k))
}

#[cfg(windows)]
mod hotkey {
    use parking_lot::Mutex;
    use windows_sys::Win32::System::Threading::GetCurrentThreadId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetMessageW, PostThreadMessageW, MSG, WM_HOTKEY, WM_QUIT};

    static THREAD: Mutex<Option<u32>> = Mutex::new(None);

    pub fn set(keys: Option<(u32, u32)>) -> Result<(), String> {
        if let Some(t) = THREAD.lock().take() {
            unsafe { PostThreadMessageW(t, WM_QUIT, 0, 0) };
        }
        let Some((mods, vk)) = keys else { return Ok(()) };
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let ok = RegisterHotKey(std::ptr::null_mut(), 1, mods | MOD_NOREPEAT, vk) != 0;
            crate::gui_log(&format!(
                "屏幕读题：注册快捷键 {mods:#x}+{vk:#x} {}",
                if ok { "成功" } else { "失败" }
            ));
            let _ = tx.send((ok, GetCurrentThreadId()));
            if !ok {
                return;
            }
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if msg.message == WM_HOTKEY {
                    crate::gui_log("屏幕读题：快捷键");
                    crate::app::ui(super::start);
                }
            }
            UnregisterHotKey(std::ptr::null_mut(), 1);
        });
        match rx.recv() {
            Ok((true, t)) => {
                *THREAD.lock() = Some(t);
                Ok(())
            }
            _ => Err("快捷键已被别的程序占用，请换一个".into()),
        }
    }
}

/// Register (or drop) the hotkey from the settings; called at start and after every save.
pub fn refresh_hotkey(a: &mut App) {
    let ini = a.config();
    let keys = if core::enabled(&ini) {
        parse_hotkey(&core::hotkey(&ini))
    } else {
        None
    };
    #[cfg(windows)]
    {
        static SHOWN: parking_lot::Mutex<String> = parking_lot::Mutex::new(String::new());
        let text = core::hotkey(&ini);
        if let Err(e) = hotkey::set(keys) {
            let mut shown = SHOWN.lock();
            if *shown != text {
                *shown = text;
                drop(shown);
                a.toast(&format!("屏幕读题：{e}"));
            }
        } else if core::enabled(&ini) && keys.is_none() {
            a.toast("屏幕读题的快捷键要带 Ctrl、Alt 或 Win，例如 Ctrl+Alt+Q");
        }
    }
    #[cfg(target_os = "macos")]
    let _ = keys;
    #[cfg(target_os = "linux")]
    if let Err(e) = crate::screenread_linux::set_hotkey(keys) {
        crate::gui_log(&format!("屏幕读题：{e}"));
    }
}

#[cfg(test)]
mod tests {
    use super::parse_hotkey;

    #[test]
    fn hotkeys() {
        assert_eq!(parse_hotkey("Ctrl+Alt+Q"), Some((3, b'Q' as u32)));
        assert_eq!(parse_hotkey(" ctrl + shift + f9 "), Some((6, 0x78)));
        assert_eq!(parse_hotkey("Win+1"), Some((8, b'1' as u32)));
        assert_eq!(parse_hotkey("Q"), None, "a bare key is refused");
        assert_eq!(parse_hotkey("Shift+Q"), None);
        assert_eq!(parse_hotkey("Ctrl+Alt+Enter"), None);
        assert_eq!(parse_hotkey("Ctrl+F13"), None);
    }
}
