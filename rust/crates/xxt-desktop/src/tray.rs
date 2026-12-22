//! 系统托盘: icon with 显示主窗口 / 开始运行·停止运行 / 退出, click to show the
//! window, balloon messages. Windows: Shell_NotifyIcon on a message-only window of the UI thread.
//! Linux: a StatusNotifierItem (ksni; KDE, most desktops, GNOME with the AppIndicator extension)
//! and desktop notifications; without a tray host `available()` is false and closing quits.
//! macOS: a menu bar icon (tray-icon).

#[cfg(windows)]
mod imp {
    use std::cell::Cell;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const WM_TRAY: u32 = WM_APP + 1;
    const ID_SHOW: usize = 1;
    const ID_RUN: usize = 2;
    const ID_QUIT: usize = 3;
    const ID_SCREEN: usize = 4;

    thread_local! {
        static HWND_: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
        static ICON: Cell<HICON> = const { Cell::new(std::ptr::null_mut()) };
        static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
        static RUNNING: Cell<bool> = const { Cell::new(false) };
        // the icon is in the notification area (Shell_NotifyIcon succeeded)
        static ADDED: Cell<bool> = const { Cell::new(false) };
    }

    /// The tray icon is there: hiding the window to it leaves a way back.
    pub fn available() -> bool {
        ADDED.with(Cell::get)
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn copy(dst: &mut [u16], s: &str) {
        let w: Vec<u16> = s.encode_utf16().take(dst.len() - 1).collect();
        dst[..w.len()].copy_from_slice(&w);
        dst[w.len()] = 0;
    }

    fn data() -> NOTIFYICONDATAW {
        let mut d: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        d.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = HWND_.with(Cell::get);
        d.uID = 1;
        d
    }

    fn add() {
        let mut d = data();
        d.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        d.uCallbackMessage = WM_TRAY;
        d.hIcon = ICON.with(Cell::get);
        copy(&mut d.szTip, "Lumi 课光");
        let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &d) } != 0;
        ADDED.with(|c| c.set(ok));
    }

    /// HICON from RGBA pixels.
    fn icon_from_rgba(rgba: &[u8], w: i32, h: i32) -> HICON {
        let bgra: Vec<u8> = rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
        unsafe {
            let color = CreateBitmap(w, h, 1, 32, bgra.as_ptr() as _);
            let mask_bytes = vec![0u8; ((w + 15) / 16 * 2 * h) as usize];
            let mask = CreateBitmap(w, h, 1, 1, mask_bytes.as_ptr() as _);
            let info = ICONINFO {
                fIcon: 1,
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: mask,
                hbmColor: color,
            };
            let icon = CreateIconIndirect(&info);
            DeleteObject(color);
            DeleteObject(mask);
            icon
        }
    }

    unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == WM_TRAY {
            match lp as u32 {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK => crate::app::with_app(crate::show_window),
                WM_RBUTTONUP | WM_CONTEXTMENU => menu(hwnd),
                _ => {}
            }
            return 0;
        }
        if msg != 0 && msg == TASKBAR_CREATED.with(Cell::get) {
            add(); // Explorer restarted
            return 0;
        }
        DefWindowProcW(hwnd, msg, wp, lp)
    }

    fn menu(hwnd: HWND) {
        unsafe {
            let m = CreatePopupMenu();
            AppendMenuW(m, MF_STRING, ID_SHOW, wide("显示主窗口").as_ptr());
            let run = if RUNNING.with(Cell::get) { "停止运行" } else { "开始运行" };
            AppendMenuW(m, MF_STRING, ID_RUN, wide(run).as_ptr());
            AppendMenuW(m, MF_STRING, ID_SCREEN, wide("屏幕读题").as_ptr());
            AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
            AppendMenuW(m, MF_STRING, ID_QUIT, wide("退出 Lumi 课光").as_ptr());
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                m,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                hwnd,
                std::ptr::null(),
            );
            DestroyMenu(m);
            match cmd as usize {
                ID_SHOW => crate::app::with_app(crate::show_window),
                ID_RUN => crate::app::with_app(|a| {
                    if a.has_run() {
                        a.w.global::<crate::Ctl>().invoke_stop();
                    } else {
                        crate::show_window(a);
                        a.w.global::<crate::Ctl>().invoke_start();
                    }
                }),
                ID_QUIT => crate::app::with_app(crate::quit),
                // after the menu closes the page under it is in front again
                ID_SCREEN => crate::app::ui(crate::screenread::start),
                _ => {}
            }
        }
    }

    use slint::ComponentHandle;

    pub fn install(rgba: &[u8], w: i32, h: i32) {
        unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            let class = wide("LumiTray");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc_),
                hInstance: inst,
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            };
            RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                wide("Lumi 课光 tray").as_ptr(),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                std::ptr::null_mut(),
                inst,
                std::ptr::null(),
            );
            if hwnd.is_null() {
                return;
            }
            HWND_.with(|c| c.set(hwnd));
            TASKBAR_CREATED.with(|c| c.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr())));
            ICON.with(|c| c.set(icon_from_rgba(rgba, w, h)));
        }
        add();
    }

    pub fn set_tip(text: &str, running: bool) {
        RUNNING.with(|c| c.set(running));
        if HWND_.with(Cell::get).is_null() {
            return;
        }
        let mut d = data();
        d.uFlags = NIF_TIP;
        copy(&mut d.szTip, text);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &d);
        }
    }

    pub fn notify(title: &str, message: &str) {
        if HWND_.with(Cell::get).is_null() {
            return;
        }
        let mut d = data();
        d.uFlags = NIF_INFO;
        copy(&mut d.szInfoTitle, title);
        copy(&mut d.szInfo, message);
        d.dwInfoFlags = NIIF_INFO;
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &d);
        }
    }

    pub fn remove() {
        if HWND_.with(Cell::get).is_null() {
            return;
        }
        let d = data();
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &d);
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use ksni::blocking::{Handle, TrayMethods};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Mutex;

    static RUNNING: AtomicBool = AtomicBool::new(false);
    /// a tray host shows the icon (the watcher is there)
    static SHOWN: AtomicBool = AtomicBool::new(false);
    static HANDLE: Mutex<Option<Handle<Tray>>> = Mutex::new(None);

    struct Tray {
        icon: ksni::Icon,
        tip: String,
    }

    impl ksni::Tray for Tray {
        fn id(&self) -> String {
            "lumi".into()
        }
        fn title(&self) -> String {
            "Lumi 课光".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            vec![self.icon.clone()]
        }
        fn tool_tip(&self) -> ksni::ToolTip {
            ksni::ToolTip {
                title: self.tip.clone(),
                ..Default::default()
            }
        }
        fn activate(&mut self, _x: i32, _y: i32) {
            crate::app::ui(crate::show_window);
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::StandardItem;
            let running = RUNNING.load(Ordering::Relaxed);
            vec![
                StandardItem {
                    label: "显示主窗口".into(),
                    activate: Box::new(|_| crate::app::ui(crate::show_window)),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: if running { "停止运行" } else { "开始运行" }.into(),
                    activate: Box::new(|_| {
                        crate::app::ui(|a| {
                            use slint::ComponentHandle;
                            if a.has_run() {
                                a.w.global::<crate::Ctl>().invoke_stop();
                            } else {
                                crate::show_window(a);
                                a.w.global::<crate::Ctl>().invoke_start();
                            }
                        })
                    }),
                    ..Default::default()
                }
                .into(),
                StandardItem {
                    label: "屏幕读题".into(),
                    activate: Box::new(|_| crate::app::ui(crate::screenread::start)),
                    ..Default::default()
                }
                .into(),
                ksni::MenuItem::Separator,
                StandardItem {
                    label: "退出".into(),
                    activate: Box::new(|_| crate::app::ui(crate::quit)),
                    ..Default::default()
                }
                .into(),
            ]
        }
        fn watcher_online(&self) {
            SHOWN.store(true, Ordering::Relaxed);
        }
        fn watcher_offline(&self, _reason: ksni::OfflineReason) -> bool {
            SHOWN.store(false, Ordering::Relaxed);
            // keep serving: the host may come back (desktop restarted)
            true
        }
    }

    /// RGBA → the ARGB (network byte order) the protocol wants.
    fn argb(rgba: &[u8]) -> Vec<u8> {
        rgba.as_chunks::<4>().0.iter().flat_map(|p| [p[3], p[0], p[1], p[2]]).collect()
    }

    pub fn install(rgba: &[u8], w: i32, h: i32) {
        let tray = Tray {
            icon: ksni::Icon {
                width: w,
                height: h,
                data: argb(rgba),
            },
            tip: "Lumi 课光".into(),
        };
        // fails when there is no tray host at all (GNOME without the extension, no desktop)
        if let Ok(handle) = tray.spawn() {
            SHOWN.store(true, Ordering::Relaxed);
            *HANDLE.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);
        }
    }

    pub fn available() -> bool {
        SHOWN.load(Ordering::Relaxed)
    }

    pub fn set_tip(text: &str, running: bool) {
        RUNNING.store(running, Ordering::Relaxed);
        if let Some(h) = HANDLE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let text = text.to_string();
            h.update(move |t| {
                if t.tip != text {
                    t.tip = text;
                }
            });
        }
    }

    pub fn notify(title: &str, message: &str) {
        crate::unixsys::notify(title, message);
    }

    pub fn remove() {
        if let Some(h) = HANDLE.lock().unwrap_or_else(|e| e.into_inner()).take() {
            let _ = h.shutdown();
        }
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn icon_pixels_become_argb() {
            assert_eq!(super::argb(&[1, 2, 3, 4, 5, 6, 7, 8]), vec![4, 1, 2, 3, 8, 5, 6, 7]);
        }
    }
}

/// macOS: an icon in the menu bar.
#[cfg(target_os = "macos")]
mod imp {
    use std::cell::RefCell;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

    struct Tray {
        icon: TrayIcon,
        run: MenuItem,
    }

    thread_local! {
        static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
    }

    fn build(rgba: Vec<u8>, w: i32, h: i32) -> Result<Tray, String> {
        let text = |e: &dyn std::fmt::Display| e.to_string();
        let run = MenuItem::with_id("run", "开始运行", true, None);
        let menu = Menu::with_items(&[
            &MenuItem::with_id("show", "显示主窗口", true, None),
            &run,
            &PredefinedMenuItem::separator(),
            &MenuItem::with_id("quit", "退出", true, None),
        ])
        .map_err(|e| text(&e))?;
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(|e: MenuEvent| match e.id().as_ref() {
            "show" => crate::app::ui(crate::show_window),
            "run" => crate::app::ui(|a| {
                use slint::ComponentHandle;
                if a.has_run() {
                    a.w.global::<crate::Ctl>().invoke_stop();
                } else {
                    crate::show_window(a);
                    a.w.global::<crate::Ctl>().invoke_start();
                }
            }),
            "quit" => crate::app::ui(crate::quit),
            _ => {}
        })));
        let icon = TrayIconBuilder::new()
            .with_icon(Icon::from_rgba(rgba, w as u32, h as u32).map_err(|e| text(&e))?)
            .with_tooltip("Lumi 课光")
            .with_menu(Box::new(menu))
            .build()
            .map_err(|e| text(&e))?;
        Ok(Tray { icon, run })
    }

    /// The menu bar takes icons only once the event loop runs.
    pub fn install(rgba: &[u8], w: i32, h: i32) {
        let rgba = rgba.to_vec();
        slint::Timer::single_shot(std::time::Duration::ZERO, move || match build(rgba, w, h) {
            Ok(t) => TRAY.with(|c| *c.borrow_mut() = Some(t)),
            Err(e) => crate::gui_log(&format!("menu bar icon: {e}")),
        });
    }

    pub fn available() -> bool {
        TRAY.with(|t| t.borrow().is_some())
    }

    pub fn set_tip(text: &str, running: bool) {
        TRAY.with(|t| {
            if let Some(t) = t.borrow().as_ref() {
                let _ = t.icon.set_tooltip(Some(text));
                t.run.set_text(if running { "停止运行" } else { "开始运行" });
            }
        });
    }

    pub fn notify(title: &str, message: &str) {
        crate::macsys::notify(title, message);
    }

    pub fn remove() {
        TRAY.with(|t| t.borrow_mut().take());
    }
}

pub use imp::{available, install, notify, remove, set_tip};

/// The first time the window goes to the tray, say where the app went.
pub fn hint_once() {
    if crate::prefs::get_bool("ui/trayHintShown", false) {
        return;
    }
    crate::prefs::set_bool("ui/trayHintShown", true);
    notify(
        "Lumi 课光 仍在后台运行",
        if cfg!(target_os = "macos") {
            "任务会继续进行。点程序坞或菜单栏里的图标可以重新打开窗口，菜单栏图标里可以退出。"
        } else {
            "任务会继续进行。点击托盘图标可以重新打开窗口，右键可退出。"
        },
    );
}
