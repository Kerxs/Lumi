//! Video preview: a WebView2 child window (wry) laid over the video area of the
//! run panel. Pages and videos come from the local proxy (videoproxy.rs), which adds the Referer
//! the CDN wants. On Linux the web view (WebKitGTK) lives in a helper program, `lumi-preview`
//! (crates/xxt-preview), put into this window's X11 window; `lumi` itself does not link GTK, so a
//! system without WebKitGTK still runs everything except the picture.
//!
//! WebView2 fixes its visibility when it is created: a view made while hidden keeps
//! `document.visibilityState == "hidden"` and Chromium does not load `<video>`. So the view only
//! exists while it is on screen and every show creates a fresh one (opened at the task's
//! position) — never keep a hidden view around.

use crate::app::App;
use crate::Ctl;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::collections::HashMap;

/// The proxy address for these upstream addresses (None: not a 超星 address).
pub fn register(sources: &[String]) -> Option<String> {
    crate::videoproxy::register(sources)
}

/// Logical pixels inside the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[derive(Default)]
struct Preview {
    view: Option<view::View>,
    /// page address the view shows, without the #position part
    url: String,
    /// titles in the page: one (single) or every tile (grid)
    titles: Vec<String>,
    rect: (f32, f32, f32, f32),
    area_visible: bool,
    /// local video address -> its page on the proxy
    pages: HashMap<String, String>,
    /// grid page for this list of local addresses
    grid: Option<(Vec<String>, String)>,
    poll: Option<slint::Timer>,
    iconic: bool,
    broken: bool,
}

thread_local! {
    static P: RefCell<Preview> = RefCell::new(Preview::default());
}

/// Called by the run panel with the video rectangle (logical pixels) and whether it is showing.
pub fn place(a: &mut App, x: f32, y: f32, w: f32, h: f32, visible: bool) {
    P.with(|p| {
        let mut p = p.borrow_mut();
        p.rect = (x, y, w, h);
        p.area_visible = visible;
    });
    show(a);
}

/// Bring the view in line with the app: create, navigate, move or drop it.
pub fn show(a: &mut App) {
    start_poll();
    let hwnd = crate::hwnd(a);
    let ctl = a.w.global::<Ctl>();
    let mode = ctl.get_preview_mode().to_string();
    let paused = ctl.get_paused();
    let minimized = hwnd != 0 && view::iconic(a, hwnd);
    let on_screen = hwnd != 0 && a.w.window().is_visible() && !minimized;
    let mut failed = None;
    P.with(|cell| {
        let mut p = cell.borrow_mut();
        p.iconic = minimized;
        let wanted = if mode == "off" || a.videos.is_empty() {
            None
        } else {
            Some(page_for(&mut p, a, &mode))
        };
        let Some((url, at, titles)) = wanted.filter(|_| p.area_visible && on_screen && !p.broken) else {
            p.view = None;
            p.url.clear();
            p.titles.clear();
            return;
        };
        let (x, y, w, h) = p.rect;
        let bounds = Bounds {
            x: x as f64 + 1.0,
            y: y as f64 + 1.0,
            w: (w as f64 - 2.0).max(1.0),
            h: (h as f64 - 2.0).max(1.0),
        };
        let full = format!("{url}#{at}{}", if paused { "&p=1" } else { "" });
        match &p.view {
            None => match view::create(hwnd, &full, bounds) {
                Ok(v) => p.view = Some(v),
                Err(e) => {
                    // no web view on this system (or it failed): keep the placeholder, say it once
                    p.broken = true;
                    failed = Some(e);
                    return;
                }
            },
            Some(v) => {
                if p.url != url {
                    v.load(&full);
                }
                v.place(bounds);
            }
        }
        p.url = url;
        p.titles = titles;
    });
    if let Some(e) = failed {
        crate::gui_log(&format!("preview: web view unavailable: {e}"));
        a.toast(view::MISSING);
    }
}

/// The page to show and its `#t=…` part: the selected video, or a grid of every video.
fn page_for(p: &mut Preview, a: &App, mode: &str) -> (String, String, Vec<String>) {
    let mut page = |local: &str| -> String {
        p.pages
            .entry(local.to_string())
            .or_insert_with(|| crate::videoproxy::register_page(&video_source_html(local)))
            .clone()
    };
    if mode == "grid" && a.videos.len() > 1 {
        let tiles: Vec<(String, String)> = a.videos.iter().map(|v| (page(&v.local), v.title.clone())).collect();
        let locals: Vec<String> = a.videos.iter().map(|v| v.local.clone()).collect();
        let url = match &p.grid {
            Some((l, u)) if *l == locals => u.clone(),
            _ => {
                let positions: Vec<f64> = a.videos.iter().map(|v| v.pos).collect();
                let u = crate::videoproxy::register_page(&grid_html(&tiles, &positions));
                p.grid = Some((locals, u.clone()));
                u
            }
        };
        return (url, "g=1".into(), a.videos.iter().map(|v| v.title.clone()).collect());
    }
    let v = &a.videos[a.video_sel.min(a.videos.len() - 1)];
    let at = if v.pos >= 0.0 {
        format!("t={:.1}&r=1", v.pos)
    } else {
        "r=1".into()
    };
    (page(&v.local), at, vec![v.title.clone()])
}

/// Keep the picture in step with the task.
pub fn sync(title: &str, seconds: f64) {
    P.with(|p| {
        let p = p.borrow();
        let Some(v) = &p.view else { return };
        if let Some(i) = p.titles.iter().position(|t| t == title) {
            let js = if p.titles.len() > 1 {
                format!("window.cxSyncTile && cxSyncTile({i},{seconds:.1})")
            } else {
                format!("window.cxSync && cxSync({seconds:.1})")
            };
            v.eval(&js);
        }
    });
}

/// Pause or resume the picture with the run.
pub fn pause(paused: bool) {
    P.with(|p| {
        if let Some(v) = &p.borrow().view {
            v.eval(&format!("window.cxPause && cxPause({paused})"));
        }
    });
}

pub fn shutdown() {
    P.with(|p| {
        let mut p = p.borrow_mut();
        p.poll = None;
        p.view = None;
    });
    view::shutdown();
}

/// Restoring from the taskbar does not go through our code: watch for the minimized state
/// changing (no video decoding while minimized, a fresh view when back).
fn start_poll() {
    P.with(|p| {
        let mut p = p.borrow_mut();
        if p.poll.is_some() {
            return;
        }
        let t = slint::Timer::default();
        t.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(400), || {
            crate::app::with_app(|a| {
                let h = crate::hwnd(a);
                let now = h != 0 && view::iconic(a, h);
                if P.with(|p| p.borrow().iconic) != now {
                    show(a);
                }
            });
        });
        p.poll = Some(t);
    });
}

/// Windows and macOS: a WebView2 child window / a WKWebView inside the main window (wry).
#[cfg(any(windows, target_os = "macos"))]
mod view {
    use super::Bounds;
    use std::cell::RefCell;

    #[cfg(windows)]
    pub const MISSING: &str = "视频预览需要 Microsoft Edge WebView2 运行时，安装后重新打开应用即可";
    #[cfg(target_os = "macos")]
    pub const MISSING: &str = "视频预览打不开，任务不受影响";

    thread_local! {
        static CONTEXT: RefCell<Option<wry::WebContext>> = const { RefCell::new(None) };
    }

    pub struct View(wry::WebView);

    fn rect(b: Bounds) -> wry::Rect {
        wry::Rect {
            position: wry::dpi::LogicalPosition::new(b.x, b.y).into(),
            size: wry::dpi::LogicalSize::new(b.w, b.h).into(),
        }
    }

    pub fn create(hwnd: isize, url: &str, bounds: Bounds) -> Result<View, String> {
        CONTEXT.with(|c| {
            let mut c = c.borrow_mut();
            let ctx = c.get_or_insert_with(|| wry::WebContext::new(Some(crate::app::data_dir().join("webview2"))));
            let parent = Parent(hwnd);
            let builder = wry::WebViewBuilder::new_with_web_context(ctx)
                .with_url(url)
                .with_bounds(rect(bounds))
                .with_focused(false)
                .with_autoplay(true)
                .with_devtools(false)
                .with_background_color((5, 8, 15, 255))
                // only our own proxy pages; nothing opens new windows
                .with_navigation_handler(|u| u.starts_with("http://127.0.0.1:"))
                .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny);
            #[cfg(windows)]
            let builder = {
                use wry::WebViewBuilderExtWindows;
                builder.with_default_context_menus(false).with_browser_accelerator_keys(false)
            };
            builder.build_as_child(&parent).map(View).map_err(|e| e.to_string())
        })
    }

    impl View {
        pub fn load(&self, url: &str) {
            let _ = self.0.load_url(url);
        }
        pub fn place(&self, b: Bounds) {
            let _ = self.0.set_bounds(rect(b));
        }
        pub fn eval(&self, js: &str) {
            let _ = self.0.evaluate_script(js);
        }
    }

    pub fn shutdown() {}

    #[cfg(target_os = "macos")]
    pub fn iconic(a: &crate::app::App, _view: isize) -> bool {
        crate::minimized(a)
    }

    #[cfg(windows)]
    pub fn iconic(_a: &crate::app::App, hwnd: isize) -> bool {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsIconic(hwnd as _) != 0 }
    }

    /// The main window: its HWND, on macOS its NSView.
    struct Parent(isize);

    #[cfg(target_os = "macos")]
    impl wry::raw_window_handle::HasWindowHandle for Parent {
        fn window_handle(&self) -> Result<wry::raw_window_handle::WindowHandle<'_>, wry::raw_window_handle::HandleError> {
            use wry::raw_window_handle::{AppKitWindowHandle, HandleError, RawWindowHandle, WindowHandle};
            let view = std::ptr::NonNull::new(self.0 as *mut std::ffi::c_void).ok_or(HandleError::Unavailable)?;
            // SAFETY: the main window outlives the preview (dropped in shutdown / when hidden)
            Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::AppKit(AppKitWindowHandle::new(view))) })
        }
    }

    #[cfg(windows)]
    impl wry::raw_window_handle::HasWindowHandle for Parent {
        fn window_handle(&self) -> Result<wry::raw_window_handle::WindowHandle<'_>, wry::raw_window_handle::HandleError> {
            use wry::raw_window_handle::{HandleError, RawWindowHandle, Win32WindowHandle, WindowHandle};
            let h = std::num::NonZeroIsize::new(self.0).ok_or(HandleError::Unavailable)?;
            // SAFETY: the main window outlives the preview (dropped in shutdown / when hidden)
            Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(h))) })
        }
    }
}

/// Linux: the web view runs in `lumi-preview` (next to this program), driven by JSON lines on
/// its stdin (`show` / `load` / `bounds` / `eval` / `hide`); it answers `ready`, then `ok` or
/// `error <reason>` to each `show`. Started on the first show and kept; closing its stdin ends it.
#[cfg(target_os = "linux")]
mod view {
    use super::Bounds;
    use serde_json::json;
    use std::cell::RefCell;
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Child, ChildStdin, Command, Stdio};
    use std::sync::mpsc::{channel, Receiver};
    use std::time::Duration;

    pub const MISSING: &str = "视频预览需要 WebKitGTK（libwebkit2gtk-4.1）和 X11 / XWayland，安装后重新打开应用即可";
    pub const HOST_EXE: &str = "lumi-preview";

    struct Host {
        child: Child,
        stdin: ChildStdin,
        replies: Receiver<String>,
    }

    thread_local! {
        static HOST: RefCell<Option<Host>> = const { RefCell::new(None) };
    }

    fn start() -> Result<Host, String> {
        let exe = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join(HOST_EXE)))
            .ok_or("no program folder")?;
        let cache = xxt_core::paths::xdg_home("XDG_CACHE_HOME", ".cache").join("Lumi").join("webkit");
        let mut child = Command::new(&exe)
            .arg(&cache)
            // the window is an X11 window (main.rs prefers XWayland): GTK must be on X11 too
            .env("GDK_BACKEND", "x11")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("{}: {e}", exe.display()))?;
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let out = child.stdout.take().ok_or("no stdout")?;
        let (tx, replies) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let host = Host { child, stdin, replies };
        match host.replies.recv_timeout(Duration::from_secs(10)) {
            Ok(l) if l == "ready" => Ok(host),
            Ok(l) => Err(l),
            // it exited at once: libwebkit2gtk / GTK missing, or no X display
            Err(_) => Err(format!("{HOST_EXE} did not start")),
        }
    }

    fn send(cmd: serde_json::Value) -> bool {
        HOST.with(|h| {
            let mut h = h.borrow_mut();
            let Some(host) = h.as_mut() else { return false };
            let ok = writeln!(host.stdin, "{cmd}").and_then(|_| host.stdin.flush()).is_ok();
            if !ok {
                // it died: start a fresh one on the next show
                stop(h.take());
            }
            ok
        })
    }

    fn stop(host: Option<Host>) {
        if let Some(mut host) = host {
            drop(host.stdin);
            // ends on EOF; never left running
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(2));
                let _ = host.child.kill();
                let _ = host.child.wait();
            });
        }
    }

    fn rect(b: Bounds) -> serde_json::Value {
        json!({"x": b.x, "y": b.y, "w": b.w, "h": b.h})
    }

    pub struct View;

    pub fn create(parent: isize, url: &str, bounds: Bounds) -> Result<View, String> {
        if HOST.with(|h| h.borrow().is_none()) {
            let host = start()?;
            HOST.with(|h| *h.borrow_mut() = Some(host));
        }
        if !send(json!({"op": "show", "parent": parent, "url": url, "bounds": rect(bounds)})) {
            return Err(format!("{HOST_EXE} stopped"));
        }
        let reply = HOST.with(|h| h.borrow().as_ref().map(|host| host.replies.recv_timeout(Duration::from_secs(10))));
        match reply {
            Some(Ok(l)) if l == "ok" => Ok(View),
            Some(Ok(l)) => Err(l),
            _ => {
                stop(HOST.with(|h| h.borrow_mut().take()));
                Err(format!("{HOST_EXE} did not answer"))
            }
        }
    }

    impl View {
        pub fn load(&self, url: &str) {
            send(json!({"op": "load", "url": url}));
        }
        pub fn place(&self, b: Bounds) {
            send(json!({"op": "bounds", "bounds": rect(b)}));
        }
        pub fn eval(&self, js: &str) {
            send(json!({"op": "eval", "js": js}));
        }
    }

    impl Drop for View {
        fn drop(&mut self) {
            send(json!({"op": "hide"}));
        }
    }

    pub fn shutdown() {
        stop(HOST.with(|h| h.borrow_mut().take()));
    }

    pub fn iconic(a: &crate::app::App, _hwnd: isize) -> bool {
        crate::minimized(a)
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}

/// Muted, read-only preview page (controller.video_source_html). It does not give up on an
/// error: retries with growing waits (2, 4, 8, 16, 30 s), reopens at the task's position, reloads
/// after a long stall, and after 3 failures in a row tells the proxy (/f/…) so the app fetches a
/// fresh video address.
pub fn video_source_html(source: &str) -> String {
    let src = esc(source);
    format!(
        r##"<!doctype html><html><head><meta charset="utf-8"><meta name="referrer" content="unsafe-url">
<style>html,body{{width:100%;height:100%;margin:0;background:#05080f;overflow:hidden}}
body{{pointer-events:none;user-select:none}}
video{{position:fixed;inset:0;width:100%;height:100%;object-fit:contain;background:#05080f;pointer-events:none}}
#note{{position:fixed;inset:0;display:none;align-items:center;justify-content:center;color:#8e9bb3;font:14px "Segoe UI","Microsoft YaHei UI",sans-serif}}
</style></head><body><video id="preview" autoplay muted playsinline disablepictureinpicture
disableremoteplayback controlslist="nodownload noplaybackrate nofullscreen">
<source id="src" src="{src}"></video><div id="note"></div><script>
const player=document.getElementById('preview'); player.muted=true;
const source=document.getElementById('src'); const base=source.getAttribute('src');
const note=document.getElementById('note');
const hash=new URLSearchParams(location.hash.slice(1));
const rate=Math.min(4,Math.max(0.5,parseFloat(hash.get('r'))||1));
let wanted=parseFloat(hash.get('t')); let paused=hash.get('p')==='1'; let tries=0; let timer=null; let lastMove=Date.now();
const show=t=>{{note.textContent=t||'';note.style.display=t?'flex':'none';}};
const seekTo=t=>{{if(!(t>=0)||!isFinite(player.duration))return;player.currentTime=Math.min(t,Math.max(0,player.duration-0.5));}};
const play=()=>{{if(!paused)player.play().catch(()=>{{}});}};
player.addEventListener('loadedmetadata',()=>{{player.playbackRate=rate;seekTo(wanted);}});
player.addEventListener('canplay',play); player.addEventListener('loadeddata',play);
player.addEventListener('play',()=>{{if(paused)player.pause();}});
player.addEventListener('playing',()=>{{tries=0;show('');lastMove=Date.now();}});
player.addEventListener('timeupdate',()=>{{lastMove=Date.now();}});
window.cxSync=t=>{{wanted=t;if(player.readyState>=1&&Math.abs(player.currentTime-t)>4)seekTo(t);}};
window.cxPause=p=>{{paused=!!p;if(p)player.pause();else play();}};
function retry(){{
  if(timer)return;
  tries++;
  const wait=Math.min(30,2*Math.pow(2,Math.min(tries-1,4)));
  show(tries>=3?'视频暂时无法加载，正在重试…':'视频加载失败，正在重试…');
  if(tries===3)fetch(base.replace('/v/','/f/')).catch(()=>{{}});
  timer=setTimeout(()=>{{timer=null;source.src=base+'?n='+tries+'-'+Date.now();player.load();}},wait*1000);
}}
player.addEventListener('error',retry,true);
setInterval(()=>{{if(!paused&&!timer&&Date.now()-lastMove>25000&&player.readyState<3)retry();}},5000);
document.addEventListener('contextmenu',e=>e.preventDefault());
document.addEventListener('keydown',e=>{{e.preventDefault();e.stopPropagation();}},true);
</script></body></html>"##
    )
}

/// Grid mode: every video in its own tile, each an iframe of its own page (same origin), with
/// the title under it.
pub fn grid_html(tiles: &[(String, String)], positions: &[f64]) -> String {
    let cols = (tiles.len() as f64).sqrt().ceil().max(1.0) as usize;
    let mut cells = String::new();
    for (i, (url, title)) in tiles.iter().enumerate() {
        let path = url.split_once("/p/").map(|(_, t)| format!("/p/{t}")).unwrap_or_default();
        let pos = positions.get(i).copied().unwrap_or(-1.0);
        let at = if pos >= 0.0 { format!("t={pos:.1}&r=1") } else { "r=1".into() };
        cells.push_str(&format!(
            r#"<div class="tile"><iframe id="f{i}" src="{}#{at}"></iframe><div class="name">{}</div></div>"#,
            esc(&path),
            esc(title)
        ));
    }
    format!(
        r##"<!doctype html><html><head><meta charset="utf-8"><style>
html,body{{width:100%;height:100%;margin:0;background:#05080f;overflow:hidden;user-select:none}}
#g{{position:fixed;inset:0;display:grid;grid-template-columns:repeat({cols},1fr);gap:6px;padding:6px;box-sizing:border-box}}
.tile{{position:relative;display:flex;flex-direction:column;min-height:0;min-width:0}}
iframe{{flex:1;border:0;width:100%;min-height:0;pointer-events:none;border-radius:6px;background:#05080f}}
.name{{color:#d7e0ee;font:12px "Segoe UI","Microsoft YaHei UI",sans-serif;padding:4px 2px 0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}}
</style></head><body><div id="g">{cells}</div><script>
const paused=new URLSearchParams(location.hash.slice(1)).get('p')==='1';
const frames=[...document.querySelectorAll('iframe')];
const call=(f,fn,arg)=>{{try{{const w=f.contentWindow;if(w&&w[fn])w[fn](arg);}}catch(e){{}}}};
if(paused)frames.forEach(f=>f.addEventListener('load',()=>call(f,'cxPause',true)));
window.cxSyncTile=(i,t)=>{{if(frames[i])call(frames[i],'cxSync',t);}};
window.cxPause=p=>frames.forEach(f=>call(f,'cxPause',p));
document.addEventListener('contextmenu',e=>e.preventDefault());
document.addEventListener('keydown',e=>{{e.preventDefault();e.stopPropagation();}},true);
</script></body></html>"##
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_escape_addresses_and_titles() {
        let h = video_source_html("http://127.0.0.1:1/v/a\"b");
        assert!(h.contains("/v/a&quot;b") && !h.contains("a\"b"));
        let g = grid_html(
            &[
                ("http://127.0.0.1:1/p/x".into(), "<b>课</b>".into()),
                ("http://127.0.0.1:1/p/y".into(), "二".into()),
            ],
            &[12.0],
        );
        assert!(g.contains("src=\"/p/x#t=12.0&r=1\"") && g.contains("src=\"/p/y#r=1\""));
        assert!(g.contains("&lt;b&gt;课") && g.contains("repeat(2,1fr)"));
    }
}
