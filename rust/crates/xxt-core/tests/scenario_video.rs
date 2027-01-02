//! Video scenarios against the mock: end confirmation from the task card, "待确认", captcha restarts.

mod common;

use common::mock::{HTML, JSON};
use common::scene::{self, SERIAL};
use serde_json::json;
use std::sync::atomic::Ordering;

fn fast() -> serde_json::Value {
    json!({"chapter.max_tries": 2, "captcha.cooldown": 0, "captcha.max_restarts": 1, "video.confirm_checks": [0.0, 0.0]})
}

/// The end report is not confirmed in its answer, but the task card shows it passed: done after
/// the first look, with no second end report.
#[test]
fn end_confirmed_by_the_task_card() {
    let _g = SERIAL.lock();
    let (m, out) = scene::run(fast(), "", "", |m, r| {
        if r.path.contains("/multimedia/log/") {
            if r.q("isdrag") == "4" {
                m.video_passed.store(true, Ordering::SeqCst);
            }
            return Some((200, JSON, json!({"isPassed": false}).to_string()));
        }
        scene::video_status(r, 7)
    });
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("平台已确认完成（任务点显示完成"), "{log}");
    assert!(out.has("任务完成: 第一课.mp4"), "{log}");
    assert!(!out.has("从头重新观看"), "{log}");
    let ends = m.to("/multimedia/log/").iter().filter(|r| r.q("isdrag") == "4").count();
    assert_eq!(ends, 1, "one end report only: {log}");
}

/// Never confirmed: the card is looked at (confirm_checks), one more end report, one more look,
/// then "待确认" — not a failure, no retry; the catch-up pass tries the chapter once more.
#[test]
fn never_confirmed_is_pending_not_failed() {
    let _g = SERIAL.lock();
    let (m, out) = scene::run(fast(), "", "", |_, r| {
        if r.path.contains("/multimedia/log/") {
            return Some((200, JSON, json!({"isPassed": false}).to_string()));
        }
        scene::video_status(r, 7)
    });
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("已到结尾，等待平台确认（第 2 次查看任务点）"), "{log}");
    assert!(out.has("视频已看到结尾，平台暂未确认完成，补漏时再确认: 第一课.mp4"), "{log}");
    assert!(!out.has("重试任务"), "pending is not a failure: {log}");
    assert!(out.has("补漏：还有 1 个章节没有显示完成，再处理一遍"), "{log}");
    // per pass: the end report and exactly one more
    let ends = m.to("/multimedia/log/").iter().filter(|r| r.q("isdrag") == "4").count();
    assert_eq!(ends, 2 * 2, "{log}");
}

/// Every report is blocked by a captcha that cannot be passed (the picture does not load): three
/// tries, cool down, log in again, start the chapter over; after max_restarts the video goes to
/// the user at once (urgent, not "checking"), and the run still finishes.
#[test]
fn captcha_restarts_then_left_to_the_user() {
    let _g = SERIAL.lock();
    let (m, out) = scene::run(fast(), "", "", |_, r| {
        if r.path.contains("/multimedia/log/") {
            return Some((403, HTML, "验证码".into()));
        }
        r.path.contains("processVerifyPng").then(|| (404, HTML, String::new()))
    });
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(
        out.has("遇到验证码且无法通过，0 秒后重新登录并重新开始本章: 测试课程 - 1.1 视频（第 1/1 次）"),
        "{log}"
    );
    assert!(out.at("遇到验证码且无法通过") < out.at("已重新登录"), "{log}");
    assert!(out.has("本次运行已因验证码重新开始 1 次，跳过「第一课.mp4」"), "{log}");
    // three tries at first, three after starting over; then no video is played any more, not even
    // by the catch-up pass
    assert_eq!(m.to("processVerifyPng").len(), 6, "{log}");
    assert_eq!(m.to("/multimedia/log/").len(), 2, "{log}");
    assert!(out.has("本次运行不再播放视频，请到超星打开播放一下: 第一课.mp4"), "{log}");
    let manual = out.manual();
    assert!(
        manual
            .iter()
            .any(|(n, resolved, checking)| n.contains("第一课.mp4") && !resolved && !checking),
        "urgent manual item: {manual:?}"
    );
    assert!(out.has("自动任务已处理完；"), "{log}");
    assert!(!out.has("重试任务"), "a captcha restart is not a retry: {log}");
}
