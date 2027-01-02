//! liblumi_core: the C interface of the task core for the iOS (Swift) and HarmonyOS (N-API) apps;
//! declared in `include/lumi_core.h`. The work is done by `xxtplus::bridge`, the same code the
//! Android app calls through JNI: here strings are only converted.
//!
//! These apps have no separate task process, so a run ends by asking it to (`stop`), and only one
//! run is active at a time.

use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use xxtplus::bridge;

mod form;
mod view;

pub type EventFn = extern "C" fn(*mut c_void, *const c_char);

/// lumi_run's answer when another run has not ended yet.
pub const BUSY: i32 = 3;
const RUN_STACK: usize = 8 << 20;
static RUNNING: AtomicBool = AtomicBool::new(false);

/// A panic must never cross into Swift or C++.
fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(fallback)
}

/// # Safety
/// `p` is null or a NUL-terminated string that lives during the call.
unsafe fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    CStr::from_ptr(p).to_string_lossy().into_owned()
}

fn c_text(s: String) -> CString {
    // JSON escapes NUL; plain answers never hold one
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// One request by name. Unknown names and missing arguments answer "" (an app and its core are
/// built together).
pub fn call(name: &str, args: &[String]) -> String {
    let a = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let error = |r: Result<(), String>| r.err().unwrap_or_default();
    match name {
        "setup" => {
            bridge::setup(a(0), a(1), a(2), a(3), a(4));
            String::new()
        }
        "settingsSchema" => bridge::settings_schema(),
        "form" => form::form(a(0)),
        "disclaimer" => form::DISCLAIMER.into(),
        "palette" => xxt_core::palette::theme(a(0)).to_string(),
        "greeting" => xxt_core::greeting::on(a(0)).into(),
        "disclaimerTyped" => form::disclaimer_typed(a(0)),
        "answerMode" => xxt_core::schema::apply_answer_mode(a(0), a(1)),
        "toggleProvider" => form::toggle_provider(a(0), a(1)),
        "saveBackup" => form::save_backup(a(0), a(1), a(2), a(3), a(4)),
        "removeBackup" => form::remove_backup(a(0), a(1)),
        "moveBackup" => form::move_backup(a(0), a(1), a(2)),
        "promoteBackup" => form::promote_backup(a(0), a(1), a(2), a(3), a(4)),
        "hotfix" => hotfix(a(0)),
        "checkUpdate" => check_update(a(0), a(1)),
        "loadSettings" => bridge::load_settings(a(0), a(1)),
        "saveSettings" => error(bridge::save_settings(a(0), a(1), a(2))),
        "setupProblem" => bridge::setup_problem(a(0)),
        "guideProblem" => bridge::guide_problem(a(0)),
        "sectionAlerts" => bridge::section_alerts(a(0)),
        "resetConfig" => error(bridge::reset_config(a(0), a(1))),
        "feedback" => bridge::feedback(a(0), a(1), a(2)),
        "clearStats" => {
            bridge::clear_stats();
            String::new()
        }
        "addCustomProvider" => bridge::add_custom_provider(a(0), a(1), a(2)),
        "removeCustomProvider" => bridge::remove_custom_provider(a(0), a(1)),
        "modelList" => bridge::model_list(a(0), a(1), a(2)),
        "listModels" => bridge::list_models(a(0), a(1), a(2)),
        "testAi" => bridge::test_ai(a(0), a(1), a(2), a(3)),
        "detectLanModels" => bridge::detect_lan_models(a(0)),
        "listCourses" => bridge::list_courses(a(0)),
        "dataStats" => bridge::data_stats(),
        "clearLogs" => bridge::clear_logs().to_string(),
        "exportLogs" => bridge::export_logs(a(0)),
        "clearAccountData" => {
            bridge::clear_account_data(a(0));
            String::new()
        }
        "snapshot" => view::snapshot(a(0), a(1), a(2)),
        "pause" => {
            view::pause(a(0) == "1");
            String::new()
        }
        "suspend" => {
            view::suspend(a(0) == "1");
            String::new()
        }
        "note" => {
            view::note(a(0), a(1));
            String::new()
        }
        "clearRunLog" => {
            view::clear_logs();
            String::new()
        }
        "answer" => {
            view::answered();
            bridge::answer(a(0));
            String::new()
        }
        "networkChanged" => {
            bridge::network_changed();
            String::new()
        }
        "stop" => {
            bridge::stop();
            String::new()
        }
        "running" => (if RUNNING.load(Ordering::SeqCst) { "1" } else { "" }).into(),
        "selftest" => selftest(),
        // debug builds only: the mock 超星 of the tests (http::test_origin accepts loopback only)
        #[cfg(debug_assertions)]
        "testOrigin" => {
            xxt_core::http::test_origin::set(Some(a(0)).filter(|s| !s.is_empty()));
            String::new()
        }
        _ => String::new(),
    }
}

/// Read the hot fix channel (network) and use the newest fix for this version from now on. These
/// apps take the values of a fix only; one with a program is not for them (`hotpatch::platform`).
/// `{"label", "notes"}`; the notes only the first time a fix is ready.
fn hotfix(config: &str) -> String {
    use xxt_core::{hotpatch, rules, telemetry};
    let dir = bridge::data_dir();
    // a run keeps the values it started with
    if !RUNNING.load(Ordering::SeqCst) {
        let ini = xxt_core::run::load_config(std::path::Path::new(config));
        rules::activate(&dir, Some(&ini), rules::should_fetch(), false);
        let active = hotpatch::resolve(&dir, Some(&ini), rules::should_fetch());
        hotpatch::enter(&dir, active.as_ref().map_or(0, |a| a.hotfix.n));
        if let Some((label, text)) = active.and_then(|a| hotpatch::take_notice(&dir, &a)) {
            let notes = text.split_once('\n').map_or("", |(_, n)| n);
            return serde_json::json!({"label": label, "notes": notes}).to_string();
        }
    }
    let label = hotpatch::label(&telemetry::app_version(), hotpatch::running().max(0));
    serde_json::json!({"label": label, "notes": ""}).to_string()
}

/// The latest release, when it is newer than `version` and has a file whose name starts with
/// `prefix`: `{"error", "version", "notes", "url"}`, all empty when this one is the latest. These
/// systems do not let an app replace itself: `url` is the page to open.
fn check_update(version: &str, prefix: &str) -> String {
    use xxt_core::{http, release};
    let answer = |error: &str, version: &str, notes: &str| {
        let url = if version.is_empty() {
            String::new()
        } else {
            format!("https://github.com/{}/releases/latest", release::REPO)
        };
        serde_json::json!({"error": error, "version": version, "notes": notes, "url": url}).to_string()
    };
    let req = http::Request::get(format!("https://api.github.com/repos/{}/releases/latest", release::REPO))
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "Lumi-Updater")
        .timeout_all(15.0);
    match http::Client::plain(None, true).send(req) {
        Err(_) => answer("无法连接到 GitHub，请检查网络后重试", "", ""),
        Ok(r) if r.status == 404 => answer("还没有发布任何版本", "", ""),
        Ok(r) if r.status != 200 => answer(&format!("GitHub 返回 HTTP {}", r.status), "", ""),
        Ok(r) => match newer_release(&serde_json::from_slice(&r.body).unwrap_or_default(), version, prefix) {
            Some((v, notes)) => answer("", &v, &notes),
            None => answer("", "", ""),
        },
    }
}

fn newer_release(r: &serde_json::Value, version: &str, prefix: &str) -> Option<(String, String)> {
    let tag = r["tag_name"].as_str()?.trim_start_matches(['v', 'V']);
    let file = |a: &serde_json::Value| a["name"].as_str().is_some_and(|n| n.starts_with(prefix));
    let ours = r["assets"].as_array()?.iter().any(file);
    (ours && xxt_core::release::is_newer(tag, version))
        .then(|| (tag.to_string(), xxt_core::release::news(r["body"].as_str().unwrap_or(""))))
}

/// "" when the captcha model loads and the settings form is readable.
fn selftest() -> String {
    if !bridge::settings_schema().starts_with('{') {
        return "settings schema".into();
    }
    // a white picture: nothing to read in it, but the model has to load and run
    const PNG: &[u8] = include_bytes!("white.png");
    xxt_core::ocr::classify(PNG).err().map(|e| e.to_string()).unwrap_or_default()
}

/// # Safety
/// Both arguments are null or NUL-terminated strings that live during the call.
#[no_mangle]
pub unsafe extern "C" fn lumi_call(name: *const c_char, args: *const c_char) -> *mut c_char {
    let (name, args) = (text(name), text(args));
    let answer = guard(String::new(), || {
        let args: Vec<String> = serde_json::from_str(&args).unwrap_or_default();
        call(&name, &args)
    });
    c_text(answer).into_raw()
}

struct Callback {
    f: EventFn,
    user: *mut c_void,
}

// SAFETY: the header asks for a callback that may be called from any thread.
unsafe impl Send for Callback {}
unsafe impl Sync for Callback {}

impl bridge::JsonSink for Callback {
    fn emit(&self, json: &str) {
        let line = c_text(json.to_string());
        (self.f)(self.user, line.as_ptr());
    }
}

/// # Safety
/// The strings are null or NUL-terminated; `on_event` may be called from any thread with `user`
/// until this returns.
#[no_mangle]
pub unsafe extern "C" fn lumi_run(
    config: *const c_char,
    data_dir: *const c_char,
    pause_file: *const c_char,
    on_event: EventFn,
    user: *mut c_void,
) -> i32 {
    let (config, data_dir, pause_file) = (text(config), text(data_dir), text(pause_file));
    let sink = Arc::new(Callback { f: on_event, user });
    // a thread the app makes may have 512 KB of stack (iOS), much less than on the other systems
    let work = move || run(&config, &data_dir, &pause_file, sink);
    match std::thread::Builder::new()
        .name("lumi-run".into())
        .stack_size(RUN_STACK)
        .spawn(work)
    {
        Ok(t) => t.join().unwrap_or(1),
        Err(_) => 1,
    }
}

/// Every event goes into the run panel first, then to the app.
struct Watched(Arc<dyn bridge::JsonSink>);

impl bridge::JsonSink for Watched {
    fn emit(&self, json: &str) {
        if let Ok(e) = serde_json::from_str(json) {
            view::event(&e);
        }
        self.0.emit(json);
    }
}

/// [`lumi_run`] for Rust callers.
pub fn run(config: &str, data_dir: &str, pause_file: &str, sink: Arc<dyn bridge::JsonSink>) -> i32 {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return BUSY;
    }
    view::start(pause_file.into());
    let code = guard(1, || bridge::run(config, data_dir, pause_file, Arc::new(Watched(sink))));
    view::finish(code);
    RUNNING.store(false, Ordering::SeqCst);
    code
}

/// # Safety
/// `text` is null or came from [`lumi_call`] and was not freed yet.
#[no_mangle]
pub unsafe extern "C" fn lumi_free(text: *mut c_char) {
    if !text.is_null() {
        drop(CString::from_raw(text));
    }
}

/// A pane of glass (`xxt_core::glasspane`; `pane` is its request as JSON) over a picture of what is under
/// it: `size` bytes of RGBA, `across` pixels a row. The answer is RGBA, premultiplied; its size goes to
/// `width` and `height`. Null when the request makes no sense.
///
/// # Safety
/// `under` points to `size` bytes; `pane` is null or a NUL-terminated string; `width` and `height` can be
/// written to.
#[no_mangle]
pub unsafe extern "C" fn lumi_glass(
    under: *const u8,
    size: usize,
    across: i32,
    pane: *const c_char,
    width: *mut i32,
    height: *mut i32,
) -> *mut u8 {
    if under.is_null() || width.is_null() || height.is_null() {
        return std::ptr::null_mut();
    }
    let pane = text(pane);
    let under = std::slice::from_raw_parts(under, size);
    let draw = || xxt_core::glasspane::draw(under, usize::try_from(across).ok()?, &xxt_core::glasspane::parse(&pane)?);
    let Some((w, h, pixels)) = guard(None, draw) else {
        return std::ptr::null_mut();
    };
    (*width, *height) = (w as i32, h as i32);
    Box::into_raw(pixels.into_boxed_slice()).cast()
}

/// # Safety
/// `pixels` is null or came from [`lumi_glass`] with this size and was not freed yet.
#[no_mangle]
pub unsafe extern "C" fn lumi_free_glass(pixels: *mut u8, width: i32, height: i32) {
    if !pixels.is_null() {
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            pixels,
            width as usize * height as usize * 4,
        )));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_pane_of_glass_goes_out_and_back() {
        let pane =
            json!({"x": 0, "y": 0, "width": 60, "height": 40, "radius": 18, "unit": 1, "level": 2, "kind": "bar", "tint": "#1C1C1C"});
        let under = vec![200u8; 60 * 40 * 4];
        let draw = |pane: String, across: i32| unsafe {
            let (mut w, mut h) = (0, 0);
            let p = lumi_glass(under.as_ptr(), under.len(), across, c_text(pane).as_ptr(), &mut w, &mut h);
            let seen = (!p.is_null()).then(|| std::slice::from_raw_parts(p, (w * h * 4) as usize).to_vec());
            lumi_free_glass(p, w, h);
            (w, h, seen)
        };
        let (w, h, pixels) = draw(pane.to_string(), 60);
        let pixels = pixels.unwrap();
        assert_eq!((w, h, pixels[3], pixels[(20 * 60 + 30) * 4 + 3]), (60, 40, 0, 255));
        assert_eq!(draw("{}".into(), 60), (0, 0, None));
        assert_eq!(draw(pane.to_string(), 59), (0, 0, None), "not that wide");
        assert_eq!(draw(pane.to_string(), -1), (0, 0, None));
    }

    #[test]
    fn an_update_needs_a_file_for_this_system() {
        let r = json!({"tag_name": "v1.4.0", "body": "- x\n\n### 按系统下载\n| a |", "assets": [{"name": "Lumi-iOS-1.4.0-unsigned.ipa"}]});
        assert_eq!(newer_release(&r, "1.3.0-Beta1", "Lumi-iOS-"), Some(("1.4.0".into(), "• x".into())));
        assert_eq!(newer_release(&r, "1.3.0", "Lumi-HarmonyOS-"), None);
        assert_eq!(newer_release(&r, "1.4.0", "Lumi-iOS-"), None);
        assert_eq!(newer_release(&json!({}), "1.4.0", "Lumi-iOS-"), None);
    }
}
