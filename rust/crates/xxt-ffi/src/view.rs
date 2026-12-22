//! What the run panel shows, kept up to date from the run's events; and pausing, which here has
//! two reasons: the user's 暂停, and the system about to suspend the app.
//!
//! The apps read it with [`snapshot`] about once a second while a run is active.

use parking_lot::Mutex;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Instant;

const LOG_LIMIT: usize = 2000;
const WORKS_KEPT: usize = 6;

struct Row {
    name: String,
    percent: u64,
    done: String,
    total: String,
    /// running | done | pending | failed
    state: &'static str,
}

struct Work {
    id: u64,
    title: String,
    phase: String,
    cover_rate: u64,
    questions: Vec<Value>,
}

#[derive(Default)]
struct View {
    running: bool,
    /// The user's 暂停.
    paused: bool,
    /// The system is about to suspend the app, or has done so.
    suspended: bool,
    pause_file: Option<PathBuf>,
    /// "" | done | stopped | error
    result: &'static str,
    active: std::time::Duration,
    since: Option<Instant>,
    course: String,
    chapter: String,
    finished: u64,
    rows: Vec<Row>,
    videos: Vec<(String, Vec<String>)>,
    works: Vec<Work>,
    next_work: u64,
    prompt: String,
    courses: Value,
    manual: Vec<Value>,
    logs: std::collections::VecDeque<Value>,
    /// How many log lines were dropped before the first one in `logs`.
    dropped: u64,
    rev: u64,
    works_rev: u64,
}

static VIEW: Mutex<Option<View>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut View) -> T) -> T {
    f(VIEW.lock().get_or_insert_with(View::default))
}

fn allowed_video(url: &str) -> bool {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"));
    let host = rest.and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or("").to_lowercase();
    let host = host.split(':').next().unwrap_or("");
    !host.contains('@')
        && ["chaoxing.com", "cldisk.com"]
            .iter()
            .any(|d| host == *d || host.strip_suffix(d).is_some_and(|h| h.ends_with('.')))
}

/// "12:34" or "1:02:03" in seconds; -1 when unknown.
fn seconds(clock: &str) -> i64 {
    let parts: Option<Vec<i64>> = clock.split(':').map(|p| p.trim().parse().ok()).collect();
    match parts {
        Some(p) if !p.is_empty() => p.iter().fold(0, |a, v| a * 60 + v),
        _ => -1,
    }
}

impl View {
    fn log(&mut self, level: &str, message: &str, time: &str) {
        self.logs.push_back(json!({"level": level, "message": message, "time": time}));
        while self.logs.len() > LOG_LIMIT {
            self.logs.pop_front();
            self.dropped += 1;
        }
    }

    fn held(&self) -> bool {
        self.paused || self.suspended
    }

    /// The pause file and the clock follow the two reasons.
    fn hold(&mut self) {
        if !self.running {
            return;
        }
        if let Some(p) = &self.pause_file {
            let _ = if self.held() {
                std::fs::write(p, "paused")
            } else {
                std::fs::remove_file(p)
            };
        }
        if self.held() {
            if let Some(t) = self.since.take() {
                self.active += t.elapsed();
            }
        } else if self.since.is_none() {
            self.since = Some(Instant::now());
        }
        self.rev += 1;
    }

    fn end_task(&mut self, name: &str, state: &'static str) {
        match self.rows.iter_mut().find(|r| r.name == name) {
            Some(r) => {
                r.state = state;
                if state == "done" {
                    r.percent = 100;
                }
            }
            None => self.rows.push(Row {
                name: name.into(),
                percent: if state == "done" { 100 } else { 0 },
                done: String::new(),
                total: String::new(),
                state,
            }),
        }
        self.videos.retain(|(t, _)| t != name);
    }

    fn work(&mut self, data: &Value) {
        let s = |k: &str| data[k].as_str().unwrap_or("").to_string();
        let (phase, title) = (s("phase"), s("title"));
        let ended = |p: &str| matches!(p, "submitted" | "saved" | "failed");
        if phase == "submitted" || phase == "saved" {
            self.finished += 1;
        }
        let questions = data["questions"].as_array().cloned();
        // the newest unfinished quiz with this title
        let at = self
            .works
            .iter()
            .rposition(|w| (title.is_empty() || w.title == title) && !ended(&w.phase));
        let at = match (at, &questions) {
            (Some(i), _) => i,
            (None, None) => return,
            (None, Some(_)) => {
                self.next_work += 1;
                self.works.push(Work {
                    id: self.next_work,
                    title: if title.is_empty() { "章节检测".into() } else { title },
                    phase: String::new(),
                    cover_rate: 0,
                    questions: vec![],
                });
                if self.works.len() > WORKS_KEPT {
                    self.works.remove(0);
                }
                self.works.len() - 1
            }
        };
        let w = &mut self.works[at];
        w.phase = phase;
        if let Some(r) = data["cover_rate"].as_f64() {
            w.cover_rate = r.max(0.0) as u64;
        }
        if let Some(q) = questions {
            w.questions = q;
        }
        self.works_rev += 1;
    }

    fn manual_task(&mut self, e: &Value) {
        if e["checking"] == true {
            return; // the task looks again first
        }
        let same = |t: &Value| t["course"] == e["course"] && t["name"] == e["name"];
        if e["resolved"] == true {
            self.manual.retain(|t| !same(t));
        } else {
            let t = json!({"course": e["course"], "chapter": e["chapter"], "kind": e["kind"], "name": e["name"]});
            if !self.manual.contains(&t) {
                self.manual.push(t);
            }
        }
    }

    fn apply(&mut self, e: &Value) {
        let s = |k: &str| e[k].as_str().unwrap_or("").to_string();
        match e["type"].as_str().unwrap_or("") {
            "log" => self.log(&s("level"), &s("message"), &s("time")),
            "activity" => {
                let value = s("value");
                match e["kind"].as_str().unwrap_or("") {
                    "course" => self.course = value,
                    "chapter" => self.chapter = value,
                    "task_started" => {
                        self.rows.retain(|r| r.name != value);
                        self.rows.push(Row {
                            name: value,
                            percent: 0,
                            done: String::new(),
                            total: String::new(),
                            state: "running",
                        });
                    }
                    "task_finished" => {
                        self.finished += 1;
                        self.end_task(&value, "done");
                    }
                    "task_pending" => self.end_task(&value, "pending"),
                    "task_failed" => self.end_task(&value, "failed"),
                    _ => {}
                }
            }
            "progress" => {
                let row = Row {
                    name: s("name"),
                    percent: e["percent"].as_u64().unwrap_or(0).min(100),
                    done: s("done"),
                    total: s("total"),
                    state: "running",
                };
                match self.rows.iter_mut().find(|r| r.name == row.name) {
                    // the bar's last redraw may come after the result line: it changes nothing
                    Some(r) if r.state != "running" => {}
                    Some(r) => *r = row,
                    None => self.rows.push(row),
                }
            }
            "videopreview" => {
                let (title, first) = (s("title"), s("source"));
                let mut sources: Vec<String> = e["sources"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect();
                if sources.is_empty() {
                    sources.push(first);
                }
                sources.retain(|u| allowed_video(u));
                match self.videos.iter().position(|(t, _)| *t == title) {
                    Some(i) if sources.is_empty() => {
                        self.videos.remove(i);
                    }
                    Some(i) => self.videos[i].1 = sources,
                    None if sources.is_empty() => {}
                    None => self.videos.push((title, sources)),
                }
            }
            "workpreview" => self.work(&e["data"]),
            // the course question is answered in the course picker
            "prompt" => self.prompt = s("text"),
            "courselist" => self.courses = e["courses"].clone(),
            "manualtask" => self.manual_task(e),
            _ => {}
        }
        self.rev += 1;
    }

    fn position(&self, title: &str) -> i64 {
        let row = self
            .rows
            .iter()
            .find(|r| r.name == title)
            .or_else(|| self.rows.iter().find(|r| !title.is_empty() && r.name.contains(title)));
        row.map_or(-1, |r| seconds(&r.done))
    }

    fn active_ms(&self) -> u64 {
        (self.active + self.since.map(|t| t.elapsed()).unwrap_or_default()).as_millis() as u64
    }
}

/// A run begins: everything of the last one goes.
pub fn start(pause_file: PathBuf) {
    with(|v| {
        // the counters go on, so that a reader never takes a new run for the state it knows
        let (rev, works_rev, next_work, suspended) = (v.rev + 1, v.works_rev + 1, v.next_work, v.suspended);
        *v = View {
            running: true,
            suspended,
            pause_file: Some(pause_file),
            rev,
            works_rev,
            next_work,
            ..Default::default()
        };
        v.hold();
    });
}

pub fn event(e: &Value) {
    with(|v| v.apply(e));
}

pub fn finish(code: i32) {
    with(|v| {
        v.paused = false;
        if let Some(t) = v.since.take() {
            v.active += t.elapsed();
        }
        if let Some(p) = &v.pause_file {
            let _ = std::fs::remove_file(p);
        }
        v.running = false;
        v.prompt.clear();
        v.courses = Value::Null;
        v.videos.clear();
        let (result, level, text) = match code {
            0 => ("done", "INFO", "运行结束".to_string()),
            2 => ("stopped", "INFO", "已停止".to_string()),
            n => ("error", "ERROR", format!("运行异常结束（代码 {n}）")),
        };
        v.result = result;
        v.log(level, &text, "");
        v.rev += 1;
    });
}

/// The user's 暂停 / 继续.
pub fn pause(on: bool) {
    with(|v| {
        if v.running && v.paused != on {
            v.paused = on;
            v.hold();
        }
    });
}

/// The app goes to the background without the right to run there, or comes back.
pub fn suspend(on: bool) {
    with(|v| {
        if v.suspended != on {
            v.suspended = on;
            v.hold();
        }
    });
}

/// The waiting question was answered.
pub fn answered() {
    with(|v| {
        v.prompt.clear();
        v.courses = Value::Null;
        v.rev += 1;
    });
}

/// A line of the app itself in the run log (the network went away …).
pub fn note(level: &str, message: &str) {
    with(|v| {
        v.log(level, message, "");
        v.rev += 1;
    });
}

pub fn clear_logs() {
    with(|v| {
        v.dropped += v.logs.len() as u64;
        v.logs.clear();
        v.rev += 1;
    });
}

/// The panel as JSON. `rev`, `works_rev`: what the reader has; when it is current only the running
/// time comes back, and the quizzes only when they changed. `log_from`: the first log line wanted.
pub fn snapshot(rev: &str, works_rev: &str, log_from: &str) -> String {
    let n = |s: &str| s.trim().parse::<u64>().ok();
    with(|v| {
        let mut out = json!({"rev": v.rev, "worksRev": v.works_rev, "activeMs": v.active_ms()});
        if n(rev) == Some(v.rev) {
            return out.to_string();
        }
        let next = v.dropped + v.logs.len() as u64;
        // lines from before a new run are not continued
        let from = n(log_from).filter(|f| (v.dropped..=next).contains(f)).unwrap_or(v.dropped);
        let lines: Vec<&Value> = v.logs.iter().skip((from - v.dropped) as usize).collect();
        let more = json!({
            "running": v.running, "paused": v.paused, "suspended": v.suspended, "result": v.result,
            "course": v.course, "chapter": v.chapter, "finished": v.finished,
            "progress": v.rows.iter().map(|r| json!({"name": r.name, "percent": r.percent, "done": r.done,
                "total": r.total, "state": r.state})).collect::<Vec<_>>(),
            "videos": v.videos.iter().map(|(t, s)| json!({"title": t, "sources": s, "position": v.position(t)})).collect::<Vec<_>>(),
            "prompt": v.prompt, "courses": v.courses, "manual": v.manual,
            "logFirst": v.dropped, "logFrom": from, "logNext": next, "logs": lines,
        });
        if let (Some(o), Value::Object(m)) = (out.as_object_mut(), more) {
            o.extend(m);
            if n(works_rev) != Some(v.works_rev) {
                let works: Vec<Value> = v
                    .works
                    .iter()
                    .map(|w| json!({"id": w.id, "title": w.title, "phase": w.phase, "coverRate": w.cover_rate, "questions": w.questions}))
                    .collect();
                o.insert("works".into(), json!(works));
            }
        }
        out.to_string()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(v: &mut View, events: &[Value]) {
        for e in events {
            v.apply(e);
        }
    }

    #[test]
    fn a_task_row_ends_with_its_result() {
        let mut v = View::default();
        feed(
            &mut v,
            &[
                json!({"type": "activity", "kind": "task_started", "value": "a.mp4"}),
                json!({"type": "videopreview", "title": "a.mp4", "source": "", "sources":
                    ["https://s1.cldisk.com/a.mp4", "https://evil.example/a.mp4", "https://cldisk.com.evil.example/a.mp4"]}),
                json!({"type": "progress", "name": "a.mp4", "percent": 50, "done": "01:30", "total": "03:00"}),
            ],
        );
        assert_eq!(v.videos, [("a.mp4".to_string(), vec!["https://s1.cldisk.com/a.mp4".to_string()])]);
        assert_eq!(v.position("a.mp4"), 90);
        feed(
            &mut v,
            &[
                json!({"type": "activity", "kind": "task_finished", "value": "a.mp4"}),
                json!({"type": "progress", "name": "a.mp4", "percent": 99, "done": "02:59", "total": "03:00"}),
            ],
        );
        assert_eq!((v.rows[0].state, v.rows[0].percent, v.finished), ("done", 100, 1));
        assert!(v.videos.is_empty(), "its preview goes too");
    }

    #[test]
    fn quizzes_are_followed_to_their_result() {
        let mut v = View::default();
        let q = json!([{"index": 1, "title": "t"}]);
        for i in 0..8 {
            let title = format!("第 {i} 章");
            feed(
                &mut v,
                &[
                    json!({"type": "workpreview", "data": {"phase": "questions", "title": title, "questions": q}}),
                    json!({"type": "workpreview", "data": {"phase": "submitted", "title": title, "cover_rate": 80}}),
                ],
            );
        }
        assert_eq!((v.works.len(), v.finished), (WORKS_KEPT, 8));
        let last = v.works.last().unwrap();
        assert_eq!(
            (last.phase.as_str(), last.cover_rate, last.questions.len(), last.id),
            ("submitted", 80, 1, 8)
        );
    }

    #[test]
    fn manual_reminders_go_when_done_after_all() {
        let mut v = View::default();
        let t = |more: Value| {
            let mut t = json!({"type": "manualtask", "course": "c", "chapter": "1", "kind": "阅读", "name": "n"});
            t.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            t
        };
        feed(&mut v, &[t(json!({"checking": true}))]);
        assert!(v.manual.is_empty());
        feed(&mut v, &[t(json!({})), t(json!({}))]);
        assert_eq!(v.manual.len(), 1);
        feed(&mut v, &[t(json!({"resolved": true}))]);
        assert!(v.manual.is_empty());
    }

    /// 继续 must not start a run that the system has suspended, nor coming back one the user paused.
    #[test]
    fn both_reasons_to_pause_hold_the_run() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("pause.flag");
        let mut v = View {
            running: true,
            pause_file: Some(file.clone()),
            ..Default::default()
        };
        v.hold();
        assert!(!file.exists() && v.since.is_some());
        v.paused = true;
        v.hold();
        v.suspended = true;
        v.hold();
        assert!(file.exists() && v.since.is_none(), "paused time is not running time");
        v.suspended = false;
        v.hold();
        assert!(file.exists(), "still paused by the user");
        v.paused = false;
        v.hold();
        assert!(!file.exists() && v.since.is_some());
    }

    #[test]
    fn a_reader_gets_only_what_is_new() {
        let read =
            |r: u64, w: u64, l: u64| -> Value { serde_json::from_str(&snapshot(&r.to_string(), &w.to_string(), &l.to_string())).unwrap() };
        start(std::env::temp_dir().join(format!("lumi-view-{}.flag", std::process::id())));
        note("INFO", "one");
        let a = read(0, 0, 0);
        assert_eq!(a["logs"].as_array().unwrap().len(), 1);
        let (rev, works, next) = (
            a["rev"].as_u64().unwrap(),
            a["worksRev"].as_u64().unwrap(),
            a["logNext"].as_u64().unwrap(),
        );
        let same = read(rev, works, next);
        assert!(same.get("logs").is_none() && same["activeMs"].is_u64());
        note("INFO", "two");
        let b = read(rev, works, next);
        assert_eq!(b["logs"][0]["message"], "two");
        assert!(b.get("works").is_none());
        for i in 0..LOG_LIMIT + 5 {
            note("INFO", &i.to_string());
        }
        let c = read(0, works, next);
        assert_eq!(c["logs"].as_array().unwrap().len(), LOG_LIMIT);
        assert_eq!(c["logFrom"], c["logFirst"], "the reader's old lines are gone");
        finish(2);
        let end = read(0, 0, 0);
        assert_eq!((&end["running"], &end["result"]), (&json!(false), &json!("stopped")));
    }
}
