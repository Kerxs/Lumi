use serde_json::Value;
use std::cell::RefCell;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;
use wry::raw_window_handle as rwh;

fn say(line: &str) {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}");
    let _ = out.flush();
}

/// The window's X11 window, as wry wants a parent.
struct Parent(u64);

impl rwh::HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<rwh::WindowHandle<'_>, rwh::HandleError> {
        if self.0 == 0 {
            return Err(rwh::HandleError::Unavailable);
        }
        let raw = rwh::RawWindowHandle::Xlib(rwh::XlibWindowHandle::new(self.0 as _));
        // SAFETY: an X11 window id; X keeps it valid or reports errors, it is never dereferenced here
        Ok(unsafe { rwh::WindowHandle::borrow_raw(raw) })
    }
}

fn rect(v: &Value) -> wry::Rect {
    let f = |k: &str| v[k].as_f64().unwrap_or(0.0);
    wry::Rect {
        position: wry::dpi::LogicalPosition::new(f("x"), f("y")).into(),
        size: wry::dpi::LogicalSize::new(f("w").max(1.0), f("h").max(1.0)).into(),
    }
}

struct State {
    context: wry::WebContext,
    view: Option<wry::WebView>,
}

fn handle(state: &mut State, cmd: &Value) {
    let s = |k: &str| cmd[k].as_str().unwrap_or("");
    match s("op") {
        "show" => {
            if let Some(v) = &state.view {
                let _ = v.load_url(s("url"));
                let _ = v.set_bounds(rect(&cmd["bounds"]));
                say("ok");
                return;
            }
            let parent = Parent(cmd["parent"].as_u64().unwrap_or(0));
            let built = wry::WebViewBuilder::new_with_web_context(&mut state.context)
                .with_url(s("url"))
                .with_bounds(rect(&cmd["bounds"]))
                .with_focused(false)
                .with_autoplay(true)
                .with_devtools(false)
                .with_background_color((5, 8, 15, 255))
                .with_navigation_handler(|u| u.starts_with("http://127.0.0.1:"))
                .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
                .build_as_child(&parent);
            match built {
                Ok(v) => {
                    state.view = Some(v);
                    say("ok");
                }
                Err(e) => say(&format!("error {e}")),
            }
        }
        "load" => {
            if let Some(v) = &state.view {
                let _ = v.load_url(s("url"));
            }
        }
        "bounds" => {
            if let Some(v) = &state.view {
                let _ = v.set_bounds(rect(&cmd["bounds"]));
            }
        }
        "eval" => {
            if let Some(v) = &state.view {
                let _ = v.evaluate_script(s("js"));
            }
        }
        "hide" => state.view = None,
        _ => {}
    }
}

pub fn run() -> i32 {
    if let Err(e) = gtk::init() {
        say(&format!("error {e}"));
        return 1;
    }
    let cache = std::env::args_os().nth(1).map(PathBuf::from);
    let state = Rc::new(RefCell::new(State {
        context: wry::WebContext::new(cache),
        view: None,
    }));
    let (tx, rx) = mpsc::channel::<Option<Value>>();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                if tx.send(Some(v)).is_err() {
                    return;
                }
            }
        }
        let _ = tx.send(None);
    });
    say("ready");
    gtk::glib::timeout_add_local(Duration::from_millis(15), move || {
        while let Ok(msg) = rx.try_recv() {
            match msg {
                Some(cmd) => handle(&mut state.borrow_mut(), &cmd),
                None => {
                    state.borrow_mut().view = None;
                    gtk::main_quit();
                    return gtk::glib::ControlFlow::Break;
                }
            }
        }
        gtk::glib::ControlFlow::Continue
    });
    gtk::main();
    0
}
