//! Lumi 课光 desktop app (Slint). `--uninstall` (or the name 卸载Lumi.exe) is the
//! uninstaller; the 卸载Lumi.exe in the install folder is xxt-uninstall, which starts this exe with
//! `--uninstall`; `--setup` is the setup program (setup.rs, started by Lumi-Setup-*.exe).
//! `--worker` / `--list-courses` / `--selftest` make it the task
//! process (xxt_worker). On Linux the program is `lumi` (installed by install.sh), `--cli` runs
//! it without a window.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

slint::include_modules!();

mod adaptive;
mod app;
mod fields;
mod glass;
mod hotfixbadge;
mod localmodels;
mod look;
#[cfg(target_os = "macos")]
mod macglass;
#[cfg(target_os = "macos")]
mod macsys;
mod prefs;
mod preview;
#[cfg(feature = "promo")]
mod promo;
mod screenread;
#[cfg(target_os = "linux")]
mod screenread_linux;
#[cfg(windows)]
mod screenread_win;
#[cfg(windows)]
mod setup;
mod tray;
mod uiscript;
#[cfg(windows)]
mod uninstall;
#[cfg(unix)]
mod unixsock;
#[cfg(target_os = "linux")]
mod unixsys;
mod updater;
mod videoproxy;
mod winsys;
mod worker;

use app::{with_app, App};
use slint::winit_030::{winit, WinitWindowAccessor};
use slint::ComponentHandle;
use std::io::Write;

pub use xxt_winsetup::UNINSTALL_EXE;

/// Installed by the setup program / install.sh (its marker file is next to the exe)? On macOS: an app
/// bundle that was copied from the disk image.
pub fn installed() -> bool {
    #[cfg(target_os = "macos")]
    return std::env::current_exe().is_ok_and(|p| macsys::installed_bundle(&p));
    #[cfg(not(target_os = "macos"))]
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(xxt_winsetup::MARKER).exists()))
        .unwrap_or(false)
}

/// One line in %APPDATA%\Lumi\gui.log (where problems of the installed app are looked up).
pub fn gui_log(line: &str) {
    let path = app::data_dir().join("gui.log");
    let _ = std::fs::create_dir_all(app::data_dir());
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 2 * 1024 * 1024) {
        let _ = std::fs::write(&path, "");
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{} {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), line);
    }
}

fn with_winit<T>(a: &App, f: impl FnOnce(&winit::window::Window) -> T) -> Option<T> {
    a.w.window().with_winit_window(f)
}

/// `then` as soon as the window is there, after 3 s without one too. macOS makes it only after the first turns
/// of the event loop: round corners and 液态玻璃 set before that are lost.
fn when_there(tries: u32, then: impl FnOnce(&mut App) + 'static) {
    slint::Timer::single_shot(std::time::Duration::from_millis(if tries == 0 { 1 } else { 10 }), move || {
        with_app(move |a| {
            if tries >= 300 || a.w.window().has_winit_window() {
                then(a)
            } else {
                when_there(tries + 1, then)
            }
        })
    });
}

/// Minimized (Linux and macOS preview: no decoding while minimized).
#[cfg_attr(windows, allow(dead_code))]
pub fn minimized(a: &App) -> bool {
    with_winit(a, |w| w.is_minimized().unwrap_or(false)).unwrap_or(false)
}

pub fn hwnd(a: &App) -> isize {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    with_winit(a, |w| match w.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        // Linux: the X11 window the preview is put into (none under native Wayland)
        Ok(RawWindowHandle::Xlib(h)) => h.window as isize,
        Ok(RawWindowHandle::Xcb(h)) => h.window.get() as isize,
        // macOS: the window's NSView
        Ok(RawWindowHandle::AppKit(h)) => h.ns_view.as_ptr() as isize,
        _ => 0,
    })
    .unwrap_or(0)
}

/// Linux before the window: no screen at all → say how to use the command line; with both X11
/// (XWayland) and Wayland, use X11 so the video preview can be put into the window
/// (`LUMI_WAYLAND=1` keeps native Wayland, without preview).
#[cfg(target_os = "linux")]
fn linux_display() -> Result<(), String> {
    let has = |v: &str| std::env::var_os(v).is_some_and(|s| !s.is_empty());
    if !has("DISPLAY") && !has("WAYLAND_DISPLAY") {
        return Err("没有找到图形界面（DISPLAY / WAYLAND_DISPLAY 都没有设置）。\n\
                    没有屏幕的电脑请用命令行: lumi --cli help"
            .into());
    }
    if has("DISPLAY") && has("WAYLAND_DISPLAY") && std::env::var("LUMI_WAYLAND").as_deref() != Ok("1") {
        std::env::remove_var("WAYLAND_DISPLAY");
    }
    // winit loads the keyboard library at run time and panics when it is missing
    let lib = if has("WAYLAND_DISPLAY") {
        "libxkbcommon.so.0"
    } else {
        "libxkbcommon-x11.so.0"
    };
    // SAFETY: a system library with no load-time code beyond its constructors, dropped at once
    if unsafe { libloading::Library::new(lib) }.is_err() {
        return Err(format!(
            "缺少键盘库 {lib}，窗口打不开。安装后重新打开：\n\
             Ubuntu / Debian: sudo apt install libxkbcommon-x11-0\n\
             Fedora: sudo dnf install libxkbcommon-x11    Arch: sudo pacman -S libxkbcommon-x11\n\
             没有屏幕也可以用命令行: lumi --cli help"
        ));
    }
    Ok(())
}

fn sync_maximized(a: &App) {
    let max = with_winit(a, |w| w.is_maximized()).unwrap_or(false);
    a.w.global::<Ctl>().set_maximized(max);
    winsys::round_corners(hwnd(a), !max);
    // the glass behind the window has corners of its own there
    #[cfg(target_os = "macos")]
    glass::apply(a);
}

/// 界面动画 is on and the window is on screen: worth animating.
fn animating(a: &App) -> bool {
    a.w.global::<Theme>().get_motion() && a.w.window().is_visible()
}

/// Fade the content out (170 ms), then do `then`; immediately without motion.
fn fade_out_then(a: &mut App, then: impl FnOnce(&mut App) + 'static) {
    if !animating(a) || a.w.global::<Ctl>().get_leaving() {
        then(a);
        return;
    }
    a.w.global::<Ctl>().set_leaving(true);
    slint::Timer::single_shot(std::time::Duration::from_millis(180), move || with_app(then));
}

pub fn show_window(a: &mut App) {
    let _ = a.w.show();
    // back from the tray: the content fades in again
    a.w.global::<Ctl>().set_leaving(false);
    with_winit(a, |w| {
        w.set_minimized(false);
        w.focus_window();
    });
    a.w.global::<Theme>().set_on_screen(true);
    preview::show(a);
}

pub fn hide_to_tray(a: &mut App) {
    fade_out_then(a, hide_now);
}

fn hide_now(a: &mut App) {
    let _ = a.w.hide();
    a.w.global::<Theme>().set_on_screen(false);
    preview::show(a);
    #[cfg(target_os = "macos")]
    macsys::hide_app();
    tray::hint_once();
}

pub fn window_minimize(a: &mut App) {
    fade_out_then(a, |a| {
        with_winit(a, |w| w.set_minimized(true));
        // restoring from the taskbar cannot be seen here: be whole again while minimized
        slint::Timer::single_shot(std::time::Duration::from_millis(60), || {
            with_app(|a| a.w.global::<Ctl>().set_leaving(false))
        });
    });
}

/// Maximize / restore: a quick dip, one resize, then fade and settle back
/// (resizing this window frame by frame is expensive, so the size itself is not animated).
pub fn window_toggle_maximize(a: &mut App) {
    let toggle = |a: &mut App| {
        with_winit(a, |w| w.set_maximized(!w.is_maximized()));
        sync_maximized(a);
    };
    if !animating(a) {
        toggle(a);
        return;
    }
    a.w.global::<Ctl>().set_max_dip(true);
    slint::Timer::single_shot(std::time::Duration::from_millis(90), move || {
        with_app(move |a| {
            toggle(a);
            a.w.global::<Ctl>().set_max_dip(false);
        })
    });
}

pub fn window_drag(a: &mut App) {
    with_winit(a, |w| {
        let _ = w.drag_window();
    });
    // dragging a maximized window restores it
    slint::Timer::single_shot(std::time::Duration::from_millis(50), || with_app(|a| sync_maximized(a)));
}

pub fn window_resize(a: &mut App, side: &str) {
    use winit::window::ResizeDirection as D;
    let d = match side {
        "n" => D::North,
        "s" => D::South,
        "e" => D::East,
        "w" => D::West,
        "ne" => D::NorthEast,
        "nw" => D::NorthWest,
        "se" => D::SouthEast,
        _ => D::SouthWest,
    };
    with_winit(a, |w| {
        let _ = w.drag_resize_window(d);
    });
}

/// The window size kept from last time.
fn saved_size() -> Option<(f32, f32)> {
    match (prefs::get_i64("window/width", 0), prefs::get_i64("window/height", 0)) {
        (w, h) if w > 0 && h > 0 => Some((w as f32, h as f32)),
        _ => None,
    }
}

pub fn flash_window(a: &App) {
    with_winit(a, |w| {
        w.request_user_attention(Some(winit::window::UserAttentionType::Informational))
    });
}

/// The title bar's ×, Alt+F4 or the taskbar: ask / to the tray / quit (ui/closeAction).
pub fn request_close(a: &mut App) {
    match a.w.global::<Ctl>().get_close_action().as_str() {
        // no tray icon (Explorer not running, notification area refused it): hiding would leave
        // a running app with no window and no way back, so close instead
        "tray" if !tray::available() => quit(a),
        "tray" => hide_to_tray(a),
        "quit" => quit(a),
        _ => {
            show_window(a);
            a.w.global::<Ctl>().set_close_open(true);
        }
    }
}

fn save_window_size(a: &App) {
    let max = with_winit(a, |w| w.is_maximized()).unwrap_or(false);
    prefs::set_bool("window/maximized", max);
    if !max {
        let scale = a.w.window().scale_factor();
        let size = a.w.window().size();
        prefs::set("window/width", &((size.width as f32 / scale) as i64).to_string());
        prefs::set("window/height", &((size.height as f32 / scale) as i64).to_string());
    }
}

pub fn quit(a: &mut App) {
    if a.quitting {
        return;
    }
    if animating(a) && !a.w.global::<Ctl>().get_leaving() {
        fade_out_then(a, quit);
        return;
    }
    a.quitting = true;
    if a.w.window().is_visible() {
        save_window_size(a);
    }
    a.shutdown();
    tray::remove();
    let _ = a.w.hide();
    let _ = slint::quit_event_loop();
}

fn tray_icon_rgba() -> (Vec<u8>, i32, i32) {
    let bytes = include_bytes!("../ui/assets/icon32.png");
    let decoder = png::Decoder::new(std::io::Cursor::new(&bytes[..]));
    let Ok(mut reader) = decoder.read_info() else {
        return (vec![0; 32 * 32 * 4], 32, 32);
    };
    let mut buf = vec![0; reader.output_buffer_size().unwrap_or(32 * 32 * 4)];
    let Ok(info) = reader.next_frame(&mut buf) else {
        return (vec![0; 32 * 32 * 4], 32, 32);
    };
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
        png::ColorType::Rgb => buf[..info.buffer_size()].chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        _ => vec![0; (info.width * info.height * 4) as usize],
    };
    (rgba, info.width as i32, info.height as i32)
}

fn main() {
    // the task process: before anything of the window (single instance, logs, DPI)
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = xxt_worker::dispatch(&args) {
        std::process::exit(code);
    }
    #[cfg(windows)]
    if args.get(1).is_some_and(|a| a == "--setup") {
        std::process::exit(setup::entry(&args));
    }
    let exe_name = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default();
    #[cfg(windows)]
    if exe_name.eq_ignore_ascii_case(UNINSTALL_EXE) || args.iter().any(|a| a == "--uninstall") {
        std::process::exit(uninstall::entry(&args));
    }
    #[cfg(target_os = "macos")]
    let _ = exe_name;
    #[cfg(target_os = "linux")]
    {
        let _ = exe_name;
        if args.iter().any(|a| a == "--uninstall") {
            println!("卸载: 运行安装目录里的 install.sh --uninstall（通常是 ~/.local/lib/lumi/install.sh --uninstall）");
            std::process::exit(2);
        }
        if let Err(e) = linux_display() {
            eprintln!("{e}");
            std::process::exit(2);
        }
    }
    if winsys::activate_running_instance() {
        return;
    }
    let started = std::time::Instant::now();
    // first start after an old install: app::data_dir() moves %APPDATA%\ChaoxingDesktop to
    // %APPDATA%\Lumi; the interface preferences are copied to their new registry place
    xxt_core::paths::set_data_dir(app::data_dir());
    // Linux and macOS: the key for saved accounts (keyring or data.key), before settings are read
    if let Err(e) = xxt_worker::load_data_key(&app::data_dir()) {
        gui_log(&format!("data key: {e}"));
    }
    if prefs::migrate_legacy() {
        gui_log("preferences copied from the old install");
    }
    xxt_core::telemetry::install_panic_hook("app.crash");
    std::panic::set_hook({
        let prev = std::panic::take_hook();
        Box::new(move |info| {
            gui_log(&format!("panic: {info}"));
            prev(info);
        })
    });
    gui_log(&format!("start Lumi 课光 {}", app::APP_VERSION));
    // tests: what the core notes in the window's own process (屏幕读题) goes to a file too
    #[cfg(debug_assertions)]
    if std::env::var_os("XXTPLUS_CORE_LOG").is_some() {
        xxt_core::log::init_file(&app::data_dir());
    }
    // an installed copy that lost its 应用和功能 entry (or it is old / points elsewhere) gets it back
    #[cfg(windows)]
    if installed() {
        std::thread::spawn(|| {
            if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
                if xxt_winsetup::ensure_registered(&dir, app::APP_VERSION) {
                    gui_log("registered in Apps & features again");
                }
                // old files the installer could not remove while they were in use
                xxt_winsetup::remove_leftovers(&dir);
                // and what is left of an old install
                if !xxt_winsetup::legacy::cleanup(&dir, std::time::Instant::now()) {
                    gui_log("parts of the old install are still in use");
                }
            }
        });
    }

    // if this fails, the first window picks the same backend by itself
    #[cfg(target_os = "linux")]
    let _ = slint::BackendSelector::new()
        .with_winit_custom_application_handler(adaptive::FitScreen)
        .select();
    let w = AppWindow::new().expect("window");
    // fit the screen: a share of it on first start, a saved size shrunk if the screen got smaller
    // (Linux: `adaptive::FitScreen`, a moment later)
    let work = winsys::work_area();
    let (width, height) = adaptive::initial_size(saved_size(), work.map(|(_, _, w, h, _)| (w, h)));
    w.window().set_size(slint::LogicalSize::new(width, height));
    if let Some((x, y, aw, ah, scale)) = work {
        let (cx, cy) = adaptive::centered((x, y), (aw, ah), (width, height));
        w.window()
            .set_position(slint::PhysicalPosition::new((cx * scale) as i32, (cy * scale) as i32));
    }
    App::install(w.clone_strong());
    // the splash: 启动动画 and 界面动画 on; not for screenshot scripts or promo recordings
    w.global::<Ctl>().set_splash_run(
        prefs::get_bool("ui/splash", true)
            && prefs::get_bool("ui/animations", true)
            && (std::env::var_os("XXTPLUS_UI_SCRIPT").is_none()
                || (cfg!(debug_assertions) && std::env::var("XXTPLUS_SPLASH").as_deref() == Ok("1")))
            && !cfg!(feature = "promo"),
    );

    w.window().on_close_requested(|| {
        with_app(request_close);
        slint::CloseRequestResponse::KeepWindowShown
    });
    winsys::serve_instance_pipe(|| app::ui(show_window));
    videoproxy::set_on_problem(|url, status, reason| app::ui(move |a| a.on_preview_problem(&url, status, &reason)));

    let (rgba, iw, ih) = tray_icon_rgba();
    tray::install(&rgba, iw, ih);

    // tests: open the window off-screen (screenshots without covering anything)
    #[cfg(debug_assertions)]
    if let Ok(origin) = std::env::var("XXTPLUS_TEST_ORIGIN") {
        xxt_core::http::test_origin::set(Some(&origin));
    }
    if let Some((x, y)) = std::env::var("XXTPLUS_WINDOW_POS").ok().and_then(|v| {
        let (x, y) = v.split_once(',')?;
        Some((x.trim().parse::<i32>().ok()?, y.trim().parse::<i32>().ok()?))
    }) {
        w.window().set_position(slint::PhysicalPosition::new(x, y));
    }
    w.show().expect("show");
    let maximized = prefs::get_bool("window/maximized", false);
    when_there(0, move |a| {
        if maximized {
            with_winit(a, |w| w.set_maximized(true));
        }
        sync_maximized(a);
        glass::apply(a);
        updater::check_on_startup(a);
        screenread::refresh_hotkey(a);
        hotfixbadge::watch(a);
        worker::refresh_hotfix(|label, notice| {
            app::ui(move |a| {
                a.ctl().set_core_version(label.into());
                hotfixbadge::finished(a, notice);
            })
        });
        uiscript::start();
        #[cfg(feature = "promo")]
        promo::start(
            &a.w,
            promo::Hooks {
                ui: Box::new(|step: &str| {
                    let step = step.to_string();
                    with_app(move |a| uiscript::do_step(a, &step))
                }),
                dark: {
                    let w = a.w.as_weak();
                    Box::new(move || w.upgrade().is_some_and(|w| w.global::<Theme>().get_dark()))
                },
                quit: Box::new(|| with_app(quit)),
            },
        );
        // no 液态玻璃 without one
        let card = if i_slint_renderer_femtovg::glass::ready() {
            ""
        } else {
            ", no graphics card"
        };
        gui_log(&format!("startup: {:.2}s{card}", started.elapsed().as_secs_f64()));
        xxt_core::telemetry::timing("perf.startup_s", started.elapsed().as_secs_f64());
    });
    // tray tooltip and run state
    let tip = slint::Timer::default();
    tip.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(2), || {
        with_app(|a| {
            let c = a.w.global::<Ctl>();
            tray::set_tip(&format!("Lumi 课光 · {}", c.get_status()), a.has_run());
        })
    });
    slint::run_event_loop_until_quit().expect("event loop");
}
