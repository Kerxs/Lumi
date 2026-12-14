//! Scheduler scenarios against the mock: chapter errors, relogin, stop,
//! locked and not-open chapters.

mod common;

use common::mock::{self, HTML};
use common::scene::{self, SERIAL};
use serde_json::json;
use std::sync::atomic::Ordering;

fn fast() -> serde_json::Value {
    json!({"chapter.max_tries": 2, "captcha.cooldown": 0, "video.confirm_checks": [0.0, 0.0, 0.0]})
}

/// Upstream #642: the chosen courses are not in the account (a course name typed instead of the
/// id): the run stops (exit 2) and says so, instead of studying every course.
#[test]
fn chosen_courses_missing_from_the_account_stop_the_run() {
    let _g = SERIAL.lock();
    let (m, out) = scene::run(fast(), "course_list = 高等数学", "", |_, _| None);
    let log = out.log_text();
    assert_eq!(out.code, 2, "{log}");
    assert!(
        out.has("选择的课程（课程 ID：高等数学）都不在当前账号的课程列表里，本次没有开始运行"),
        "{log}"
    );
    assert!(m.to("/mycourse/studentcourse").is_empty(), "no chapter list read: {log}");
    assert!(m.to("/knowledge/cards").is_empty(), "{log}");
}

/// Kerxs/Lumi#1: no course to study (here the only one has ended): the run stops and says why,
/// instead of an empty course picker and a "done" run with nothing done.
#[test]
fn no_open_course_stops_the_run_with_the_reason() {
    let _g = SERIAL.lock();
    let closed = r#"<div class="course" id="c1" info="i" roleid="3"><a class="not-open-tip">已结课</a>
<input class="clazzId" value="200"/><input class="courseId" value="100"/>
<a href="https://mooc1.chaoxing.com/visit/stucoursemiddle?courseid=100&clazzid=200&cpi=300&ismooc2=1">x</a>
<span class="course-name" title="测试课程">测试课程</span></div>"#;
    let (m, out) = scene::run(fast(), "", "", move |_, r| {
        r.path.ends_with("/visit/courselistdata").then(|| (200, HTML, closed.to_string()))
    });
    let log = out.log_text();
    assert_eq!(out.code, 2, "{log}");
    assert!(out.has("课程列表读取完毕：0 门课程（另有 1 门未开放或已结课，不会列出）"), "{log}");
    assert!(out.has("账号里没有可以学习的课程：1 门课程未开放或已结课"), "{log}");
    assert!(!out.has("课程列表过滤完毕"), "no course question: {log}");
    assert!(m.to("/mycourse/studentcourse").is_empty(), "{log}");
}

/// A chapter whose task list keeps failing: max_tries, relogin, max_tries again, then the whole
/// run stops (exit 2) with which chapter and the last error.
#[test]
fn chapter_errors_relogin_then_stop() {
    let _g = SERIAL.lock();
    let (m, out) = scene::run(fast(), "", "", |_, r| {
        (scene::cards_of(r).map(|(k, _)| k) == Some("11")).then(|| (500, HTML, "err".into()))
    });
    let log = out.log_text();
    assert_eq!(out.code, 2, "{log}");
    assert!(out.has("重试任务 测试课程 - 1.1 视频 (1/2 次尝试)"), "{log}");
    assert!(out.has("多次重试失败，正在重新登录超星"), "{log}");
    assert!(out.has("重新登录后再试 2 次: 测试课程 - 1.1 视频"), "{log}");
    assert_eq!(out.count("(1/2 次尝试)"), 2, "{log}");
    assert_eq!(out.count("(2/2 次尝试)"), 2, "{log}");
    assert!(
        out.has("章节“测试课程 - 1.1 视频”重试 2 次失败，重新登录后又重试 2 次仍然失败，已停止运行。最后一次错误："),
        "{log}"
    );
    assert!(out.has("读取章节任务点失败（HTTP 500）"), "{log}");
    let tries = m.to("/knowledge/cards").iter().filter(|r| r.q("knowledgeid") == "11").count();
    assert_eq!(tries, 4, "2 tries, relogin, 2 tries");
    assert!(!out.has("所有课程学习任务已完成"));
}

/// The chapter list cannot be read again after relogin either: the run still stops, and a
/// working chapter of the same course is not held up by it.
#[test]
fn other_chapter_still_done_before_the_stop() {
    let _g = SERIAL.lock();
    let (_m, out) = scene::run(fast(), "jobs = 2", "", |_, r| {
        if r.path.ends_with("/studentcourse") {
            return Some((
                200,
                HTML,
                mock::chapter_list(&[("11", "1.1 视频", "todo"), ("13", "1.3 坏", "todo")]),
            ));
        }
        (scene::cards_of(r).map(|(k, _)| k) == Some("13")).then(|| (500, HTML, "err".into()))
    });
    let log = out.log_text();
    assert_eq!(out.code, 2, "{log}");
    assert!(out.has("任务完成: 第一课.mp4"), "{log}");
    assert!(out.has("章节“测试课程 - 1.3 坏”重试 2 次失败"), "{log}");
}

/// A chapter that is not open: `continue` skips it at once, `retry` gives up after max_tries
/// with the explanation; neither stops the run.
#[test]
fn not_open_chapter_continue_and_retry() {
    let _g = SERIAL.lock();
    let not_open = |_: &mock::Mock, r: &mock::Req| {
        (scene::cards_of(r).map(|(k, _)| k) == Some("11")).then(|| (200, HTML, "<div>章节未开放</div>".to_string()))
    };
    let (m, out) = scene::run(fast(), "notopen_action = continue", "", not_open);
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("章节未开启: 测试课程 - 1.1 视频, 正在跳过"), "{log}");
    assert!(!out.has("重试任务"), "{log}");
    // 1.2 of the same course is still queued: 1.1 waits for it (not counted), is read again, skipped;
    // the catch-up pass skips it once more
    assert!(out.has("章节未开启，等前面的章节完成后再试: 测试课程 - 1.1 视频"), "{log}");
    let reads = m.to("/knowledge/cards").iter().filter(|r| r.q("knowledgeid") == "11").count();
    assert_eq!(reads, 3, "{log}");

    let (m, out) = scene::run(fast(), "notopen_action = retry", "", not_open);
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("章节未开启: 测试课程 - 1.1 视频 可能由于上一章节的章节检测未完成"), "{log}");
    let reads = m.to("/knowledge/cards").iter().filter(|r| r.q("knowledgeid") == "11").count();
    assert_eq!(reads, 1 + 2 + 1, "held once, max_tries, skipped once in the catch-up pass: {log}");
    assert!(!out.has("多次重试失败"), "not-open never logs in again");
}

/// Locked chapters wait for the open one; when 超星 opens the next after it, it is done in the
/// same run. A locked chapter that never opens drops the ones after it in one go.
#[test]
fn locked_chapters_wait_and_open_in_order() {
    let _g = SERIAL.lock();
    let (_m, out) = scene::run(fast(), "jobs = 2", "", |m, r| {
        if r.path.ends_with("/studentcourse") {
            let second = if m.video_passed.load(Ordering::SeqCst) { "todo" } else { "locked" };
            return Some((
                200,
                HTML,
                mock::chapter_list(&[("11", "1.1 视频", "todo"), ("12", "1.2 下一节", second)]),
            ));
        }
        None
    });
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("1 个章节等前面的完成后才开放"), "{log}");
    assert!(
        out.at("任务完成: 第一课.mp4") < out.at("章节没有需要完成的任务点（只有文字等内容）: 1.2 下一节"),
        "{log}"
    );

    let (_m, out) = scene::run(fast(), "jobs = 2\nnotopen_action = retry", "", |_, r| {
        if r.path.ends_with("/studentcourse") {
            return Some((
                200,
                HTML,
                mock::chapter_list(&[("21", "2.1 锁", "locked"), ("22", "2.2 锁", "locked"), ("23", "2.3 锁", "locked")]),
            ));
        }
        scene::cards_of(r).map(|_| (200, HTML, "<div>章节未开放</div>".to_string()))
    });
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(
        out.has("测试课程：「2.1 锁」未开放，后面还有 2 个章节要等它完成后才开放，本次不再逐个尝试"),
        "{log}"
    );
    assert!(!out.has("2.2 锁 可能由于"), "the later ones are not tried one by one: {log}");
}
