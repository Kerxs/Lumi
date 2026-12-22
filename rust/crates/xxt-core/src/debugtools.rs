//! 调试工具 (debug builds only; a release build never reads the switches and has no fake class).
//!
//! The switches are files in the data folder, so the window, its task processes and the phone's
//! `:worker` process all see them:
//! - `debug-offline.flag` 断网: every request fails as a connection failure and `net::online` says
//!   no, so waiting for the network, retries and their messages can be watched.
//! - `debug-fakeclass.flag` 假上课: the task process starts a made-up 超星 on 127.0.0.1 in itself
//!   and sends every 超星 request there (`http::test_origin`): two courses, chapters with short
//!   videos, one already done, one locked until the first is done. Logging in always works and
//!   nothing is written to cookies.txt, so the real login stays as it was. No video preview (the
//!   made-up videos exist nowhere).

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

pub const OFFLINE: &str = "debug-offline.flag";
pub const FAKE_CLASS: &str = "debug-fakeclass.flag";

/// The debug tools exist (debug builds; not the recordings' `promo` build, whose pictures show
/// what users have).
pub const fn available() -> bool {
    cfg!(debug_assertions) && !cfg!(feature = "promo")
}

pub fn is_on(data_dir: &Path, flag: &str) -> bool {
    available() && data_dir.join(flag).exists()
}

/// Turn a switch on or off (no-op in a release build).
pub fn set(data_dir: &Path, flag: &str, on: bool) {
    if !available() {
        return;
    }
    let path = data_dir.join(flag);
    if on {
        let _ = std::fs::create_dir_all(data_dir);
        let _ = std::fs::write(path, b"1");
    } else {
        let _ = std::fs::remove_file(path);
    }
}

/// 断网 is on for this process's data folder.
pub fn offline() -> bool {
    available() && is_on(&crate::paths::data_dir(), OFFLINE)
}

/// 假练习页: the made-up exam page of the 屏幕读题 tests, served on 127.0.0.1 (one server per
/// process), to try 屏幕读题 by hand. Its address, with `?page=1` for one question per page;
/// None in a release build.
pub fn fake_exam_page(paged: bool) -> Option<String> {
    #[cfg(debug_assertions)]
    {
        static PORT: std::sync::OnceLock<Option<u16>> = std::sync::OnceLock::new();
        let port = (*PORT.get_or_init(exam::start))?;
        Some(format!("http://127.0.0.1:{port}/exam.html{}", if paged { "?page=1" } else { "" }))
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = paged;
        None
    }
}

#[cfg(debug_assertions)]
mod exam {
    use std::io::{Read, Write};

    const PAGE: &str = include_str!("../tests/fixtures/screen/exam.html");

    /// GET: the page; POST (交卷): accepted and forgotten.
    pub fn start() -> Option<u16> {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
        let port = listener.local_addr().ok()?.port();
        std::thread::spawn(move || {
            for mut s in listener.incoming().flatten() {
                let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(5)));
                let mut buf = [0u8; 8192];
                let n = s.read(&mut buf).unwrap_or(0);
                let head = String::from_utf8_lossy(&buf[..n]);
                let (ctype, body) = if head.starts_with("POST") {
                    ("application/json", "{}")
                } else {
                    ("text/html; charset=utf-8", PAGE)
                };
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        Some(port)
    }
}

static FAKE_CLASS_RUNNING: AtomicBool = AtomicBool::new(false);

/// This process talks to the made-up 超星 (cookies are not saved).
pub fn fake_class_running() -> bool {
    FAKE_CLASS_RUNNING.load(Ordering::SeqCst)
}

/// The task process starts the made-up 超星 when 假上课 is on (once per process).
pub fn start_fake_class_if_on(data_dir: &Path) {
    #[cfg(debug_assertions)]
    if is_on(data_dir, FAKE_CLASS) && !FAKE_CLASS_RUNNING.swap(true, Ordering::SeqCst) {
        let port = fake::start();
        crate::http::test_origin::set(Some(&format!("http://127.0.0.1:{port}")));
        crate::warn!("调试：假上课已打开，课程来自本机的模拟超星（127.0.0.1:{port}），不会连接真实服务器");
    }
    #[cfg(not(debug_assertions))]
    let _ = data_dir;
}

#[cfg(debug_assertions)]
#[path = "../tests/common/mock.rs"]
mod mock;

#[cfg(debug_assertions)]
mod fake {
    use super::mock::{self, Mock, Req};
    use serde_json::json;
    use std::collections::BTreeSet;
    use std::sync::Arc;

    /// (course, clazz, name, teacher)
    const COURSES: [(&str, &str, &str, &str); 2] = [
        ("100", "200", "调试课程：大学英语", "王老师"),
        ("101", "201", "调试课程：高等数学", "李老师"),
    ];

    /// (course, knowledge id, title, video seconds; 0 = already done)
    const CHAPTERS: [(&str, &str, &str, i64); 6] = [
        ("100", "11", "1.1 导学", 12),
        ("100", "12", "1.2 Reading", 20),
        ("100", "13", "1.3 已学完", 0),
        ("101", "21", "2.1 函数与极限", 15),
        ("101", "22", "2.2 导数（学完 2.1 才开放）", 10),
        ("101", "23", "2.3 已学完", 0),
    ];

    fn object(knowledge: &str) -> String {
        format!("o{knowledge}")
    }

    fn seconds(object: &str) -> i64 {
        CHAPTERS
            .iter()
            .find(|c| super::fake::object(c.1) == object)
            .map(|c| c.3)
            .unwrap_or(10)
    }

    fn course_list() -> String {
        COURSES
            .iter()
            .map(|(course, clazz, name, teacher)| {
                format!(
                    r#"<div class="course" id="c{course}" info="i" roleid="3">
<input class="clazzId" value="{clazz}"/><input class="courseId" value="{course}"/>
<a href="https://mooc1.chaoxing.com/visit/stucoursemiddle?courseid={course}&clazzid={clazz}&cpi=300&ismooc2=1">x</a>
<span class="course-name" title="{name}">{name}</span><p class="margint10" title="d"></p><p class="color3" title="{teacher}"></p></div>"#
                )
            })
            .collect()
    }

    pub fn start() -> u16 {
        let (m, port) = mock::start();
        let passed: Arc<parking_lot::Mutex<BTreeSet<String>>> = Arc::default();
        m.set_hook(move |_m: &Mock, r: &Req| {
            let p = r.path.as_str();
            let html = mock::HTML;
            match p {
                "/passport2.chaoxing.com/fanyalogin" => Some((200, mock::JSON, json!({"status": true}).to_string())),
                "/mooc2-ans.chaoxing.com/mooc2-ans/visit/courselistdata" => Some((200, html, course_list())),
                "/mooc2-ans.chaoxing.com/mooc2-ans/mycourse/studentcourse" => {
                    let course = r.q("courseid");
                    let course = if course.is_empty() { r.q("courseId") } else { course };
                    let done = passed.lock().clone();
                    let points: Vec<(String, String, &str)> = CHAPTERS
                        .iter()
                        .filter(|c| c.0 == course)
                        .map(|c| {
                            let state = if c.3 == 0 || done.contains(&object(c.1)) {
                                "done"
                            } else if c.1 == "22" && !done.contains(&object("21")) {
                                "locked"
                            } else {
                                "todo"
                            };
                            (c.1.to_string(), c.2.to_string(), state)
                        })
                        .collect();
                    let refs: Vec<(&str, &str, &str)> =
                        points.iter().map(|(a, b, c)| (a.as_str(), b.as_str(), *c)).collect();
                    Some((200, html, mock::chapter_list(&refs)))
                }
                "/mooc1.chaoxing.com/mooc-ans/knowledge/cards" => {
                    let k = r.q("knowledgeid");
                    let Some(c) = CHAPTERS.iter().find(|c| c.1 == k && c.3 > 0) else {
                        return Some((200, html, "<html><body>空</body></html>".into()));
                    };
                    if r.q("num") != "0" {
                        return Some((200, html, "<html><body>空</body></html>".into()));
                    }
                    let o = object(c.1);
                    let done = passed.lock().contains(&o);
                    let card = mock::video_card(&format!("j{k}"), &o, &format!("{}.mp4", c.2), done, 0);
                    Some((200, html, mock::card_page(k, json!([card]))))
                }
                // 作业: one already handed in, so the run's summary has a line for it
                _ if p.ends_with("/visit/stucoursemiddle") => Some((
                    200,
                    html,
                    r#"<input type="hidden" id="workEnc" value="WE"/><input id="cpi" value="300"/>"#.into(),
                )),
                _ if p.ends_with("/mooc2/work/list") => Some((
                    200,
                    html,
                    r#"<ul><li data="https://mooc1.chaoxing.com/mooc-ans/mooc2/work/dowork?courseId=100&workId=1&answerId=1&enc=a"><p class="overHidden2">调试作业</p><p class="status">已完成</p></li></ul>"#.into(),
                )),
                _ if p.starts_with("/mooc1.chaoxing.com/ananas/status/") => {
                    let o = p.rsplit('/').next().unwrap_or("o11");
                    let body = json!({"status": "success", "dtoken": "dt", "duration": seconds(o), "objectid": o,
                        "http": "https://s1.cldisk.com/v.mp4"});
                    Some((200, mock::JSON, body.to_string()))
                }
                _ if p.starts_with("/mooc1.chaoxing.com/mooc-ans/multimedia/log/a/300/dt") => {
                    let o = r.q("objectId").to_string();
                    let playing: i64 = r.q("playingTime").parse().unwrap_or(0);
                    let end = r.q("isdrag") == "4" && playing >= seconds(&o);
                    if end {
                        passed.lock().insert(o);
                    }
                    Some((200, mock::JSON, json!({"isPassed": end}).to_string()))
                }
                _ => None,
            }
        });
        // the mock lives as long as the process
        std::mem::forget(m);
        port
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fake_exam_page_is_served() {
        let Some(url) = fake_exam_page(true) else {
            assert!(!available());
            return;
        };
        assert!(url.ends_with("/exam.html?page=1"));
        let addr = url.trim_start_matches("http://").split('/').next().unwrap().to_string();
        let mut s = std::net::TcpStream::connect(&addr).unwrap();
        use std::io::{Read, Write};
        s.write_all(b"GET /exam.html HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        assert!(out.starts_with("HTTP/1.1 200") && out.contains("交卷"), "{out}");
        assert_eq!(
            fake_exam_page(false).unwrap().replace("?page=1", ""),
            url.replace("?page=1", ""),
            "one server"
        );
    }

    #[test]
    fn switches_are_files_in_the_data_folder() {
        let d = tempfile::tempdir().unwrap();
        assert!(!is_on(d.path(), OFFLINE));
        set(d.path(), OFFLINE, true);
        assert_eq!(is_on(d.path(), OFFLINE), available());
        set(d.path(), OFFLINE, false);
        assert!(!is_on(d.path(), OFFLINE));
    }

    #[test]
    fn the_fake_class_answers_like_chaoxing() {
        let port = fake::start();
        let get = |path: &str| {
            crate::http::Client::plain(None, false)
                .send(crate::http::Request::get(format!("http://127.0.0.1:{port}{path}")))
                .unwrap()
                .text()
        };
        let list = get("/mooc2-ans.chaoxing.com/mooc2-ans/visit/courselistdata");
        assert!(list.contains("调试课程：大学英语") && list.contains("调试课程：高等数学"));
        let chapters = get("/mooc2-ans.chaoxing.com/mooc2-ans/mycourse/studentcourse?courseid=101");
        assert!(chapters.contains("2.1 函数与极限") && chapters.contains("解锁") && !chapters.contains("1.1 导学"));
        assert!(get("/mooc1.chaoxing.com/mooc2/work/list").contains("调试作业"));
        let card = get("/mooc1.chaoxing.com/mooc-ans/knowledge/cards?knowledgeid=21&num=0");
        assert!(card.contains("o21"), "{card}");
        // the video ends: 2.1 done, 2.2 opens
        let end = get("/mooc1.chaoxing.com/mooc-ans/multimedia/log/a/300/dt?objectId=o21&playingTime=15&isdrag=4");
        assert!(end.contains("true"), "{end}");
        let chapters = get("/mooc2-ans.chaoxing.com/mooc2-ans/mycourse/studentcourse?courseid=101");
        assert!(!chapters.contains("解锁"), "{chapters}");
    }
}
