//! The run inside an app's own process (iOS, HarmonyOS), through the C interface and against the
//! mock 超星: it can be stopped at any point, and the next run starts clean. One test: the core's
//! state (data folder, stop, answers) belongs to the process.

#[path = "../../xxt-core/tests/common/mock.rs"]
mod mock;

use lumi_core::{lumi_call, lumi_free, lumi_run, BUSY};
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::Path;
use std::time::{Duration, Instant};

fn call(name: &str, args: &[&str]) -> String {
    let (name, args) = (CString::new(name).unwrap(), CString::new(json!(args).to_string()).unwrap());
    unsafe {
        let p = lumi_call(name.as_ptr(), args.as_ptr());
        let out = CStr::from_ptr(p).to_str().unwrap().to_string();
        lumi_free(p);
        out
    }
}

type Events = Mutex<Vec<Value>>;

extern "C" fn collect(user: *mut c_void, line: *const c_char) {
    // SAFETY: `user` is the Events of start(), alive until lumi_run returned
    let events = unsafe { &*(user as *const Events) };
    let v = serde_json::from_str(unsafe { CStr::from_ptr(line) }.to_str().unwrap()).unwrap();
    events.lock().push(v);
}

struct Run {
    events: &'static Events,
    thread: std::thread::JoinHandle<i32>,
}

fn start(dir: &Path) -> Run {
    let events: &'static Events = Box::leak(Box::new(Mutex::new(Vec::new())));
    let c = |p: std::path::PathBuf| CString::new(p.to_str().unwrap()).unwrap();
    let (config, data, pause) = (c(dir.join("config.ini")), c(dir.join("data")), c(dir.join("pause.flag")));
    let thread = std::thread::spawn(move || unsafe {
        let user = events as *const Events as *mut c_void;
        lumi_run(config.as_ptr(), data.as_ptr(), pause.as_ptr(), collect, user)
    });
    Run { events, thread }
}

impl Run {
    fn wait_for(&self, what: impl Fn(&Value) -> bool) {
        let end = Instant::now() + Duration::from_secs(30);
        while !self.events.lock().iter().any(&what) {
            assert!(Instant::now() < end, "not seen; events: {:#?}", self.events.lock());
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    fn end_within(self, secs: u64) -> (i32, String) {
        let end = Instant::now() + Duration::from_secs(secs);
        while !self.thread.is_finished() {
            assert!(Instant::now() < end, "still running; events: {:#?}", self.events.lock());
            std::thread::sleep(Duration::from_millis(50));
        }
        let code = self.thread.join().unwrap();
        let text = self
            .events
            .lock()
            .iter()
            .filter_map(|e| e["message"].as_str())
            .collect::<Vec<_>>()
            .join("\n");
        (code, text)
    }
}

fn config(dir: &Path, courses: &str) {
    std::fs::write(
        dir.join("config.ini"),
        format!("[common]\nuse_cookies = true\ncourse_list = {courses}\njobs = 1\nauto_homework = false\nwatch_activities = false\ntelemetry = false\nhot_update = false\n"),
    )
    .unwrap();
}

#[test]
fn runs_stop_and_start_again_in_one_process() {
    std::env::set_var("XXTPLUS_TELEMETRY_URL", "off");
    std::env::set_var("XXTPLUS_HOTFIX", "off");
    let (server, port) = mock::start();
    xxt_core::http::test_origin::set(Some(&format!("http://127.0.0.1:{port}")));
    // a long video, so that a run is still in it when it is paused and stopped
    server.set_hook(|_, r| {
        r.path.starts_with("/mooc1.chaoxing.com/ananas/status/").then(|| {
            let v = json!({"status": "success", "dtoken": "dt", "duration": 600, "objectid": "o1", "http": "https://s1.cldisk.com/v.mp4"});
            (200, "application/json", v.to_string())
        })
    });
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::write(dir.join("data/cookies.txt"), "_uid=42;fid=1024;UID=42").unwrap();
    call(
        "setup",
        &[dir.join("data").to_str().unwrap(), &"ab".repeat(32), "", "1.0.0", "Test"],
    );

    // stopped at the course question: ends, and studies nothing
    config(dir, "");
    let run = start(dir);
    run.wait_for(|e| e["type"] == "courselist");
    assert_eq!(call("running", &[]), "1");
    let second = start(dir);
    assert_eq!(second.end_within(5).0, BUSY, "one run at a time");
    call("stop", &[]);
    let (code, log) = run.end_within(10);
    assert_eq!(code, 2, "{log}");
    assert!(server.reports.lock().is_empty(), "nothing was studied: {log}");
    assert_eq!(call("running", &[]), "");

    // paused in a video, then stopped: the pause does not hold it
    config(dir, "100");
    let run = start(dir);
    run.wait_for(|e| e["type"] == "progress");
    call("pause", &["1"]);
    run.wait_for(|e| e["message"].as_str().is_some_and(|m| m.contains("任务已暂停")));
    let view: Value = serde_json::from_str(&call("snapshot", &["", "", ""])).unwrap();
    assert_eq!((&view["running"], &view["paused"]), (&json!(true), &json!(true)));
    assert_eq!(view["progress"][0]["state"], "running", "{view:#}");
    call("stop", &[]);
    let (code, log) = run.end_within(40);
    assert_eq!(code, 2, "{log}");
    assert!(!dir.join("pause.flag").exists());

    // the next run is not stopped, paused or answered by anything left over
    server.set_hook(|_, _| None);
    let (code, log) = start(dir).end_within(60);
    assert_eq!(code, 0, "{log}");
    assert!(log.contains("所有课程学习任务已完成"), "{log}");
    let view: Value = serde_json::from_str(&call("snapshot", &["", "", ""])).unwrap();
    assert_eq!((&view["running"], &view["result"]), (&json!(false), &json!("done")));
}

#[test]
fn bad_input_is_answered_with_nothing() {
    unsafe {
        let p = lumi_call(std::ptr::null(), std::ptr::null());
        assert_eq!(CStr::from_ptr(p).to_bytes(), b"");
        lumi_free(p);
        lumi_free(std::ptr::null_mut());
    }
    assert_eq!(call("no such request", &["x"]), "");
    let schema: Value = serde_json::from_str(&call("settingsSchema", &[])).unwrap();
    assert!(schema["groups"].as_array().is_some_and(|a| !a.is_empty()));
}
