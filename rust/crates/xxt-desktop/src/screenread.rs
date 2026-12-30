//! 屏幕读题 on the desktop: the hotkey / tray entry / the page's 读题, the panel, and a thread that
//! runs `xxt_core::screenread::run` against the window the user had in front. The 屏幕读题 page of
//! the main window shows the same reading as the panel.

use crate::app::{self, App};
use crate::{Ctl, ScreenCount, ScreenItem, ScreenPanel, Theme};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use xxt_core::screenread::{self as core, Options};

static BUSY: AtomicBool = AtomicBool::new(false);
/// 停止 was pressed.
static STOP: AtomicBool = AtomicBool::new(false);

fn stopped() -> bool {
    STOP.load(Ordering::SeqCst)
}

thread_local! {
    static PANEL: RefCell<Option<ScreenPanel>> = const { RefCell::new(None) };
    /// The questions of the reading, the same list in the panel and on the page. Kept, so that only
    /// what is new or changed is drawn anew.
    static ITEMS: Rc<VecModel<ScreenItem>> = Rc::new(VecModel::default());
    /// The panel is small (收起), and where the user left it.
    static SMALL: Cell<bool> = const { Cell::new(false) };
    static LEFT_AT: Cell<Option<slint::PhysicalPosition>> = const { Cell::new(None) };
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

/// The colours of a picture in cells of 8 by 8 pixels, RGB (`Screen::tint`). `rgba`: its rows.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn cells(w: usize, h: usize, rgba: &[u8]) -> Vec<u8> {
    const CELL: usize = 8;
    let mut out = Vec::new();
    for y in (0..(h + 1).saturating_sub(CELL)).step_by(CELL) {
        for x in (0..(w + 1).saturating_sub(CELL)).step_by(CELL) {
            for c in 0..3 {
                let sum: u32 = (0..CELL * CELL)
                    .map(|i| rgba[((y + i / CELL) * w + x + i % CELL) * 4 + c] as u32)
                    .sum();
                out.push((sum / (CELL * CELL) as u32) as u8);
            }
        }
    }
    out
}

fn with_panel(f: impl FnOnce(&ScreenPanel)) {
    // cloned: what f does may come back here
    let w = PANEL.with(|p| p.borrow().as_ref().map(|w| w.clone_strong()));
    if let Some(w) = w {
        f(&w);
    }
}

/// The panel's size, in logical pixels.
fn size(small: bool) -> (f32, f32) {
    let room = crate::winsys::work_area().map_or(800.0, |a| a.3);
    if small {
        (196.0, 52.0)
    } else {
        (372.0, 312f32.min(room - 60.0))
    }
}

/// 收起 / 展开: the upper right corner stays where it is, and the window grows or shrinks to its new size.
fn fold(small: bool) {
    thread_local! {
        static GLIDE: slint::Timer = slint::Timer::default();
    }
    SMALL.set(small);
    with_panel(|w| {
        let to = size(small);
        let win = w.window();
        let (at, scale) = (win.position(), win.scale_factor());
        let now = win.size().to_logical(scale);
        let from = (now.width, now.height);
        let right = at.x as f32 + from.0 * scale;
        w.set_small(small);
        let put = move |t: f32| {
            with_panel(|w| {
                let (pw, ph) = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
                w.window().set_size(slint::LogicalSize::new(pw, ph));
                w.window()
                    .set_position(slint::PhysicalPosition::new((right - pw * scale) as i32, at.y));
            })
        };
        if !w.global::<Theme>().get_motion() {
            GLIDE.with(|g| g.stop());
            return put(1.0);
        }
        let begun = std::time::Instant::now();
        GLIDE.with(|g| {
            g.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(16), move || {
                let t = (begun.elapsed().as_secs_f32() / 0.28).min(1.0);
                put(1.0 - (1.0 - t).powi(4));
                if t >= 1.0 {
                    GLIDE.with(|g| g.stop());
                }
            })
        });
    });
}

/// Where the pictured window is on the screen, in pixels.
#[cfg(windows)]
static UNDER_AT: parking_lot::Mutex<[f64; 4]> = parking_lot::Mutex::new([0.0; 4]);
/// The panel's ground is of glass: pictures of the page are wanted.
static PANES: AtomicBool = AtomicBool::new(false);

/// The page under the panel's glass stays where it is while the panel is moved.
fn follow() {
    #[cfg(windows)]
    with_panel(|w| {
        let win = w.window();
        if w.global::<Theme>().get_panes() == 0 || !win.is_visible() {
            return;
        }
        let (at, scale, [x, y, uw, uh]) = (win.position(), win.scale_factor(), *UNDER_AT.lock());
        if uw <= 0.0 {
            return;
        }
        let px = |v: f64| v as f32 / scale;
        w.set_under_x(px(x - f64::from(at.x)));
        w.set_under_y(px(y - f64::from(at.y)));
        w.set_under_width(px(uw));
        w.set_under_height(px(uh));
    });
}

/// A new picture of the page's window for the panel's glass; from the reading's thread.
#[cfg(windows)]
fn picture_under(screen: &crate::screenread_win::WinScreen) {
    let Some((w, h, rgb, at, light)) = screen.small_picture() else {
        return;
    };
    app::ui(move |_| {
        *UNDER_AT.lock() = at;
        let buffer = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::clone_from_slice(&rgb, w, h);
        with_panel(|p| {
            p.set_under(slint::Image::from_rgb8(buffer));
            p.set_under_dim((0.14 / light.max(0.01)).clamp(0.14, 1.0));
        });
        follow();
    });
}

fn panel(a: &App) -> Option<ScreenPanel> {
    PANEL.with(|p| {
        if p.borrow().is_none() {
            let w = ScreenPanel::new().ok()?;
            w.set_items(ModelRc::from(ITEMS.with(|i| i.clone())));
            w.on_reread(|| app::ui(start));
            w.on_stop(stop);
            w.on_fold(fold);
            w.on_drag(|| {
                with_panel(|w| {
                    use slint::winit_030::WinitWindowAccessor;
                    w.window().with_winit_window(|w| {
                        let _ = w.drag_window();
                    });
                })
            });
            w.on_close_panel(|| {
                with_panel(|w| {
                    LEFT_AT.set(Some(w.window().position()));
                    let _ = w.hide();
                })
            });
            *p.borrow_mut() = Some(w);
        }
        let w = p.borrow().as_ref()?.clone_strong();
        let t = a.w.global::<Theme>();
        crate::look::apply(&w.global::<Theme>());
        w.global::<Theme>().set_motion(t.get_motion());
        w.global::<Theme>().set_glass(t.get_glass());
        w.global::<Theme>().set_glass_panes(t.get_glass_panes());
        PANES.store(t.get_panes() > 0, Ordering::SeqCst);
        w.set_hotkey(a.w.global::<Ctl>().get_screen_hotkey());
        Some(w)
    })
}

/// Show the panel at the right edge of the screen, where it covers the least of a page; where the
/// user left it, when they moved it.
fn open(w: &ScreenPanel) {
    if w.window().is_visible() {
        return;
    }
    let small = SMALL.get();
    let (pw, ph) = size(small);
    w.set_small(small);
    w.window().set_size(slint::LogicalSize::new(pw, ph));
    // tests: off the screen like the main window
    let test = std::env::var("XXTPLUS_WINDOW_POS")
        .is_ok()
        .then_some(slint::PhysicalPosition::new(20000, 20000));
    let at = test.or(LEFT_AT.get()).or_else(|| {
        #[cfg(not(target_os = "linux"))]
        let (x, y, sw, sh, scale) = crate::winsys::work_area()?;
        // without a place it lands on the page (the upper left corner) and hides the options
        #[cfg(target_os = "linux")]
        let (x, y, sw, sh, scale) = {
            let scale = w.window().scale_factor();
            let [x, y, w, h] = crate::screenread_linux::work_area()?.map(|v| v as f32 / scale);
            (x, y, w, h, scale)
        };
        let (left, top) = (x + sw - pw - 24.0, y + (sh - ph) / 2.0);
        Some(slint::PhysicalPosition::new((left * scale) as i32, (top * scale) as i32))
    });
    if let Some(at) = at {
        w.window().set_position(at);
    }
    let _ = w.show();
    thread_local! {
        static FOLLOW: slint::Timer = slint::Timer::default();
    }
    FOLLOW.with(|t| t.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(40), follow));
    // its window exists only now
    slint::Timer::single_shot(std::time::Duration::from_millis(0), || {
        with_panel(|w| {
            #[cfg(windows)]
            crate::winsys::round_corners(panel_hwnd(w), true);
            let _ = w;
        })
    });
}

/// 停止: the step in hand is finished, nothing more is clicked, typed or handed in.
pub fn stop() {
    STOP.store(true, Ordering::SeqCst);
    with_panel(|w| w.set_stopping(true));
}

fn count(items: &[ScreenItem]) -> ScreenCount {
    let of = |states: &[&str]| items.iter().filter(|i| states.contains(&i.state.as_str())).count() as i32;
    let filled = of(&["filled", "unconfirmed"]);
    let shown = items.iter().filter(|i| i.state == "read" && !i.answer.is_empty()).count() as i32;
    let (unsure, failed) = (of(&["unsure"]), of(&["failed"]));
    ScreenCount {
        total: items.len() as i32,
        done: filled + unsure + failed + shown,
        filled,
        unsure,
        failed,
        at: 0,
    }
}

/// The question the panel shows: while it reads the last one something is known about, afterwards the first
/// one the user has to look at.
fn shown(items: &[ScreenItem], busy: bool) -> i32 {
    let known = items.iter().rposition(|i| i.state != "read" || !i.answer.is_empty());
    let open = items.iter().position(|i| i.state == "unsure" || i.state == "failed");
    let last = items.len().saturating_sub(1);
    if busy { known.unwrap_or(0) } else { open.unwrap_or(last) }.min(last) as i32
}

/// One report of the reading, on the panel and on the 屏幕读题 page.
fn show(a: &App, v: &serde_json::Value) {
    let c = a.w.global::<Ctl>();
    let phase = v["phase"].as_str();
    let message = slint::SharedString::from(v["message"].as_str().unwrap_or(""));
    if let Some(items) = v["items"].as_array() {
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
        let n = ScreenCount {
            at: shown(&rows, BUSY.load(Ordering::SeqCst) || a.w.global::<Ctl>().get_screen_busy()),
            ..count(&rows)
        };
        c.set_screen_count(n.clone());
        with_panel(|w| w.set_count(n));
        ITEMS.with(|have| {
            while have.row_count() > rows.len() {
                have.remove(have.row_count() - 1);
            }
            for (i, row) in rows.into_iter().enumerate() {
                match have.row_data(i) {
                    Some(old) if old == row => {}
                    Some(_) => have.set_row_data(i, row),
                    None => have.push(row),
                }
            }
            c.set_screen_items(ModelRc::from(have.clone()));
        });
    }
    if let Some(phase) = phase {
        c.set_screen_phase(phase.into());
    }
    c.set_screen_message(message.clone());
    with_panel(|w| {
        if let Some(phase) = phase {
            w.set_phase(phase.into());
        }
        w.set_message(message);
    });
}

fn set_busy(a: &App, busy: bool) {
    a.w.global::<Ctl>().set_screen_busy(busy);
    with_panel(|w| {
        w.set_busy(busy);
        w.set_stopping(false);
    });
}

/// The interface script's `screen-demo[=small]` (uiscript.rs): the panel with a made-up reading.
pub fn demo(a: &App, how: &str) {
    let Some(w) = panel(a) else { return };
    let q = |no: i64, title: &str, answer: &str, source: &str, state: &str| serde_json::json!({"no": no, "title": title, "answer": answer, "source": source, "state": state});
    let mut items = vec![
        q(1, "京剧形成的标志性开端事件是（　）。", "A 徽班进京", "tiku", "filled"),
        q(2, "下列属于哺乳动物的是（　）。", "A 鲸；C 蝙蝠", "ai", "filled"),
        q(3, "长江流入____海，黄河流入____海。", "东；渤", "ai", "filled"),
        q(4, "某地区 2023 年的常住人口是多少？", "", "", "unsure"),
    ];
    if how != "done" {
        items.push(q(5, "请写出一年的四个季节。", "", "", "read"));
    }
    set_busy(a, how != "done" && how != "error");
    let v = match how {
        "done" => serde_json::json!({"phase": "not_submitted", "message": "已填写完，没找到交卷按钮，请自己交卷", "items": items}),
        "error" => serde_json::json!({"phase": "error", "message": "没有在页面上找到题目。请先打开题目页面，再读题", "items": []}),
        "start" => serde_json::json!({"phase": "reading", "message": "正在读取页面…", "items": []}),
        _ => serde_json::json!({"phase": "answering", "message": "找到 1 道题", "items": items}),
    };
    show(a, &v);
    open(&w);
    if w.get_small() != (how == "small") {
        fold(how == "small");
    }
}

/// The interface script's `screen-under=<png>`: this picture as the page under the panel's glass.
pub fn demo_under(path: &str) {
    if let Ok(image) = slint::Image::load_from_path(std::path::Path::new(path)) {
        let size = image.size();
        with_panel(|w| {
            w.set_under(image);
            w.set_under_width(size.width as f32);
            w.set_under_height(size.height as f32);
            w.set_under_dim(0.16);
        });
    }
}

/// The interface script's `snap-panel=<name>`.
pub fn snapshot() -> Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>> {
    let mut out = None;
    with_panel(|w| out = w.window().take_snapshot().ok());
    out
}

/// 读题 on the 屏幕读题 page: the page being read is behind Lumi, so Lumi goes to the taskbar first
/// and reads the window that comes to the front.
pub fn read_behind(a: &mut App) {
    crate::window_minimize(a);
    when_away(0);
}

/// Start once another window is in front, a second and a half at most.
fn when_away(tries: u32) {
    slint::Timer::single_shot(std::time::Duration::from_millis(150), move || {
        app::ui(move |a| {
            #[cfg(windows)]
            let away = ![0, crate::hwnd(a)].contains(&crate::screenread_win::foreground());
            #[cfg(not(windows))]
            let away = tries >= 5;
            if (away && tries >= 2) || tries >= 10 {
                start(a);
            } else {
                when_away(tries + 1);
            }
        })
    });
}

/// Not made for macOS yet: its page, hotkey and 新功能 step are left out there.
pub const AVAILABLE: bool = cfg!(not(target_os = "macos"));

/// The hotkey, the tray entry and the panel's 重新读取.
pub fn start(a: &mut App) {
    begin(a, None);
}

/// The programs the user has read questions in: 自动读题 looks at no other.
const READ_IN: &str = "screen/readIn";
static AUTO: AtomicBool = AtomicBool::new(false);

/// 自动读题: every moment, look whether the window in front shows questions that were not read yet. A page that
/// stays the same is looked at less often.
fn watch() {
    static RUNNING: AtomicBool = AtomicBool::new(false);
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let (mut last, mut same) = (0usize, 0u32);
        while AUTO.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(1500 + 500 * u64::from(same.min(6))));
            if BUSY.load(Ordering::SeqCst) || !AUTO.load(Ordering::SeqCst) {
                continue;
            }
            let known = crate::prefs::get_or(READ_IN, "");
            let Some((target, size, found)) = look(&known) else {
                (last, same) = (0, 0);
                continue;
            };
            same = if size == last { same + 1 } else { 0 };
            last = size;
            if found {
                crate::gui_log("屏幕读题：自动读题发现新的题目");
                app::ui(move |a| begin(a, Some(target)));
            }
        }
        RUNNING.store(false, Ordering::SeqCst);
        // switched on again just now
        if AUTO.load(Ordering::SeqCst) {
            watch();
        }
    });
}

/// The window in front, how much is in it, and whether there are new questions. None: not one to look at.
fn look(known: &str) -> Option<(isize, usize, bool)> {
    use core::Screen;
    #[cfg(windows)]
    {
        let fg = crate::screenread_win::foreground();
        let name = crate::screenread_win::program_of(fg);
        if fg == 0 || name.is_empty() || !known.split(',').any(|k| k == name) {
            return None;
        }
        let s = crate::screenread_win::WinScreen::new(fg).ok()?.snapshot().ok()?;
        Some((fg, s.outline_size(), core::new_exam(&s)))
    }
    #[cfg(target_os = "linux")]
    {
        // it only ever looks at a browser's page
        if known.is_empty() {
            return None;
        }
        let s = crate::screenread_linux::AtspiScreen::new().ok()?.snapshot().ok()?;
        Some((0, s.outline_size(), core::new_exam(&s)))
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (known, |s: &mut dyn Screen| s.snapshot());
        None
    }
}

/// `auto`: 自动读题 found questions in this window; otherwise the user asked for a reading.
fn begin(a: &mut App, auto: Option<isize>) {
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
    let target = if let Some(found) = auto {
        found
    } else {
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
    STOP.store(false, Ordering::SeqCst);
    crate::gui_log("屏幕读题：开始读取");
    // which kind of window it was, for a page that cannot be read
    #[cfg(windows)]
    crate::gui_log(&format!("屏幕读题：窗口 {}", crate::screenread_win::describe(target)));
    #[cfg(windows)]
    LAST.with(|l| l.set(target));
    if auto.is_none() {
        #[cfg(windows)]
        let name = crate::screenread_win::program_of(target);
        #[cfg(not(windows))]
        let name = "browser".to_string();
        let known = crate::prefs::get_or(READ_IN, "");
        if !name.is_empty() && !known.split(',').any(|k| k == name) {
            crate::prefs::set(READ_IN, format!("{known},{name}").trim_start_matches(','));
        }
    }
    let Some(w) = panel(a) else {
        BUSY.store(false, Ordering::SeqCst);
        return;
    };
    set_busy(a, true);
    show(a, &serde_json::json!({"phase": "reading", "message": "正在读取页面…", "items": []}));
    open(&w);
    let ini = a.config();
    std::thread::spawn(move || {
        let tiku = xxt_core::answer::Tiku::for_screen(&ini);
        let opts = Options {
            by_itself: auto.is_some(),
            ..Options::from_ini(&ini)
        };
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
    let mut said = String::new();
    #[cfg(windows)]
    let (glass, mut pictured) = (crate::screenread_win::WinScreen::new(target).ok(), None::<std::time::Instant>);
    let mut report = |v: serde_json::Value| {
        #[cfg(windows)]
        if let Some(s) = glass.as_ref().filter(|_| PANES.load(Ordering::SeqCst)) {
            if pictured.is_none_or(|t| t.elapsed().as_millis() > 600) {
                picture_under(s);
                pictured = Some(std::time::Instant::now());
            }
        }
        // the stages, not the questions
        let stage = format!(
            "屏幕读题：{} {}",
            v["phase"].as_str().unwrap_or(""),
            v["message"].as_str().unwrap_or("")
        );
        if stage != said {
            crate::gui_log(&stage);
            said = stage;
        }
        app::ui(move |a| show(a, &v))
    };
    #[cfg(windows)]
    {
        let mut screen = crate::screenread_win::WinScreen::new(target)?;
        core::run(&mut screen, tiku, opts, &stopped, &mut report).map(|_| ())
    }
    #[cfg(target_os = "linux")]
    {
        let _ = target;
        let mut screen = crate::screenread_linux::AtspiScreen::new()?;
        core::run(&mut screen, tiku, opts, &stopped, &mut report).map(|_| ())
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (target, tiku, opts, &mut report, stopped());
        Err("这个系统上还没有屏幕读题".into())
    }
}

#[cfg(windows)]
thread_local! {
    static LAST: Cell<isize> = const { Cell::new(0) };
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
    AUTO.store(AVAILABLE && core::auto(&ini), Ordering::SeqCst);
    if AUTO.load(Ordering::SeqCst) {
        watch();
    }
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
    use super::{cells, parse_hotkey};

    #[test]
    fn a_picture_in_cells() {
        // 20 by 10: two whole cells, the first red, the second half white and half black
        let mut px = vec![0u8; 20 * 10 * 4];
        for y in 0..10 {
            for x in 0..20 {
                let c = if x < 8 {
                    [200, 0, 0, 255]
                } else if x < 12 {
                    [255; 4]
                } else {
                    [0, 0, 0, 255]
                };
                px[(y * 20 + x) * 4..][..4].copy_from_slice(&c);
            }
        }
        assert_eq!(cells(20, 10, &px), vec![200, 0, 0, 127, 127, 127]);
        assert!(cells(5, 5, &px).is_empty());
    }

    #[test]
    fn the_question_that_is_shown() {
        let q = |state: &str, answer: &str| crate::ScreenItem {
            state: state.into(),
            answer: answer.into(),
            ..Default::default()
        };
        let items = [q("filled", "A"), q("unsure", ""), q("read", "B"), q("read", "")];
        assert_eq!(super::shown(&items, true), 2, "the last one something is known about");
        assert_eq!(super::shown(&items, false), 1, "the first one to look at");
        assert_eq!(super::shown(&items[..1], false), 0);
        assert_eq!(super::shown(&[], true), 0);
    }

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
