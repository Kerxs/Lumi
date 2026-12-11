//! One whole run against the mock with a scenario's hook and shortened rules (debug builds).
#![allow(dead_code)]

use super::mock::{self, Mock};
use parking_lot::Mutex;
use std::sync::Arc;
use xxt_core::event::{self, Event, Sink};

struct Collect(Mutex<Vec<Event>>);

impl Sink for Collect {
    fn emit(&self, e: &Event) {
        self.0.lock().push(e.clone());
    }
}

pub struct Outcome {
    pub code: i32,
    pub events: Vec<Event>,
    pub dir: tempfile::TempDir,
}

impl Outcome {
    pub fn logs(&self) -> Vec<String> {
        self.events
            .iter()
            .filter_map(|e| match e {
                Event::Log { message, .. } => Some(message.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn log_text(&self) -> String {
        self.logs().join("\n")
    }

    pub fn has(&self, part: &str) -> bool {
        self.logs().iter().any(|l| l.contains(part))
    }

    pub fn count(&self, part: &str) -> usize {
        self.logs().iter().filter(|l| l.contains(part)).count()
    }

    /// Log lines in order: index of the first containing `part`.
    pub fn at(&self, part: &str) -> usize {
        self.logs()
            .iter()
            .position(|l| l.contains(part))
            .unwrap_or_else(|| panic!("no log line with {part:?}:\n{}", self.log_text()))
    }

    pub fn manual(&self) -> Vec<(String, bool, bool)> {
        self.events
            .iter()
            .filter_map(|e| match e {
                Event::ManualTask {
                    name, resolved, checking, ..
                } => Some((name.clone(), *resolved, *checking)),
                _ => None,
            })
            .collect()
    }
}

/// Scenarios in one test file share the process-wide state (test origin, rules, data folder).
pub static SERIAL: Mutex<()> = Mutex::new(());

/// The running scenario's events, for hooks that must wait until the task did something (a fixed
/// wall-clock wait is not enough on a loaded machine).
static LIVE: Mutex<Option<Arc<Collect>>> = Mutex::new(None);

/// While a scenario runs: has a log line containing `part` been written yet?
pub fn live_has(part: &str) -> bool {
    let sink = LIVE.lock().clone();
    sink.is_some_and(|s| {
        s.0.lock()
            .iter()
            .any(|e| matches!(e, Event::Log { message, .. } if message.contains(part)))
    })
}

/// Waits (up to `secs`) until the running scenario has logged a line containing `part`.
pub fn wait_for_log(part: &str, secs: u64) -> bool {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
    while std::time::Instant::now() < end {
        if live_has(part) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    false
}

/// `common` lines go into [common] (after the defaults, so they win); `rest` is more sections.
/// `{origin}` in either is replaced with the mock's address.
pub fn run(
    rules: serde_json::Value,
    common: &str,
    rest: &str,
    hook: impl Fn(&Mock, &mock::Req) -> Option<(u16, &'static str, String)> + Send + Sync + 'static,
) -> (Arc<Mock>, Outcome) {
    std::env::set_var("XXTPLUS_TELEMETRY_URL", "off");
    std::env::set_var("XXTPLUS_HOTFIX", "off");
    xxt_core::stop::reset();
    let (mock, port) = mock::start();
    mock.set_hook(hook);
    let origin = format!("http://127.0.0.1:{port}");
    xxt_core::http::test_origin::set(Some(&origin));
    let (common, rest) = (common.replace("{origin}", &origin), rest.replace("{origin}", &origin));
    xxt_core::rules::override_for_tests(rules);
    let dir = tempfile::tempdir().unwrap();
    xxt_core::paths::set_data_dir(dir.path());
    std::fs::write(dir.path().join("cookies.txt"), "_uid=42;fid=1024;UID=42").unwrap();
    let config = dir.path().join("config.ini");
    std::fs::write(
        &config,
        format!(
            "[common]\nuse_cookies = true\ncourse_list = 100\njobs = 1\nauto_homework = false\nwatch_activities = false\ntelemetry = false\nretry_interval = 0\nhot_update = false\n{common}\n{rest}\n"
        ),
    )
    .unwrap();
    let sink = Arc::new(Collect(Mutex::new(Vec::new())));
    event::install(sink.clone(), None, true);
    *LIVE.lock() = Some(sink.clone());
    let code = xxt_core::run::run(&config);
    *LIVE.lock() = None;
    event::uninstall();
    let events = sink.0.lock().clone();
    (mock, Outcome { code, events, dir })
}

pub fn cards_of(r: &mock::Req) -> Option<(&str, &str)> {
    r.path.ends_with("/knowledge/cards").then(|| (r.q("knowledgeid"), r.q("num")))
}

/// Video status with this duration (the mock's 3 s video counts as "already at the end": less
/// than 5 s left).
pub fn video_status(r: &mock::Req, duration: i64) -> Option<(u16, &'static str, String)> {
    r.path.contains("/ananas/status/").then(|| {
        let object = r.path.rsplit('/').next().unwrap_or("o1");
        (
            200,
            mock::JSON,
            serde_json::json!({"status": "success", "dtoken": "dt", "duration": duration, "objectid": object,
                               "http": "https://s1.cldisk.com/v.mp4"})
            .to_string(),
        )
    })
}
