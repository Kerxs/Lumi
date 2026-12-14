//! `run()` sends the run's events to the app as JSON, the
//! course question is answered through `answer()`, and the exit code comes back. Here the run is
//! a real one against the local mock of 超星 (`http::test_origin`, debug builds only).

#[path = "../../xxt-core/tests/common/mock.rs"]
mod mock;

use parking_lot::Mutex;
use serde_json::Value;
use std::sync::Arc;
use xxtplus::bridge;

struct Collect(Mutex<Vec<Value>>);

impl bridge::JsonSink for Collect {
    fn emit(&self, json: &str) {
        let v: Value = serde_json::from_str(json).unwrap();
        if v["type"] == "courselist" {
            // the app shows the list; the user picks the course a moment later
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(50));
                bridge::answer("100");
            });
        }
        self.0.lock().push(v);
    }
}

#[test]
fn a_phone_run_events_course_choice_and_exit_code() {
    std::env::set_var("XXTPLUS_TELEMETRY_URL", "off");
    std::env::set_var("XXTPLUS_HOTFIX", "off");
    let (_mock, port) = mock::start();
    xxt_core::http::test_origin::set(Some(&format!("http://127.0.0.1:{port}")));
    let d = tempfile::tempdir().unwrap();
    let data = d.path().join("data");
    bridge::setup(&data.display().to_string(), &"cd".repeat(32), "", "1.0.0", "Android 15");
    std::fs::write(data.join("cookies.txt"), "_uid=42;fid=1024;UID=42").unwrap();
    let config = data.join("config.ini");
    std::fs::write(
        &config,
        "[common]\nuse_cookies = true\ncourse_list =\njobs = 2\nauto_homework = false\nwatch_activities = false\ntelemetry = false\n",
    )
    .unwrap();
    let sink = Arc::new(Collect(Mutex::new(Vec::new())));
    let code = bridge::run(
        &config.display().to_string(),
        &data.display().to_string(),
        &d.path().join("pause.flag").display().to_string(),
        sink.clone(),
    );
    let events = sink.0.lock();
    let logs: Vec<String> = events
        .iter()
        .filter(|e| e["type"] == "log")
        .map(|e| e["message"].as_str().unwrap_or("").to_string())
        .collect();
    assert_eq!(code, 0, "{}", logs.join("\n"));
    let list = events.iter().find(|e| e["type"] == "courselist").expect("course list event");
    assert_eq!(list["courses"][0]["courseId"], "100");
    // the course picker answers the course question: no Y/n prompt on top of it (Kerxs/Lumi#1)
    assert!(!events.iter().any(|e| e["type"] == "prompt"), "{events:?}");
    assert!(
        events.iter().any(|e| e["type"] == "activity" && e["kind"] == "course"),
        "activity events"
    );
    // the mock's video is already watched to the end: 超星 confirms it without a progress bar
    let video = events.iter().find(|e| e["type"] == "videopreview").expect("video preview event");
    assert!(
        video["source"].as_str().unwrap_or("").contains("cldisk.com") || !video["title"].as_str().unwrap_or("").is_empty(),
        "{video}"
    );
    assert!(logs.iter().any(|l| l.contains("任务完成: 第一课.mp4")), "{logs:?}");
    // stored encrypted with the phone's data key; the log names the run without the account
    assert!(std::fs::read_to_string(data.join("cookies.txt")).unwrap().starts_with("enc:v1:"));
}
