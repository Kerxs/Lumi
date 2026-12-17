//! Chapter test scenarios against the mock:
//! answer from a question bank and submit, already graded, not created, closed (to the user after
//! confirming), the same failure every time (to the user, the run goes on), low coverage (saved).

mod common;

use common::mock::{self, Mock, Req, HTML, JSON};
use common::scene::{self, Outcome, SERIAL};
use serde_json::json;
use std::sync::Arc;
use xxt_core::event::Event;

const TIKU: &str = "[tiku]\nprovider = TikuAdapter\nurl = {origin}/adapter\nsubmit = true\ncover_rate = 0.75\ndelay = 0\n";

const PAGE: &str = r#"<html><body><form id="form1">
<input type="hidden" name="workId" value="555"/><input type="hidden" name="pyFlag" value=""/>
<input type="hidden" name="courseId" value="100"/><input type="hidden" name="answerwqbid" value="1,2,"/>
<div class="singleQuesId" data="1"><div class="TiMu" data="0"><div class="Zy_TItle">一加一等于几</div>
<ul><li aria-label="A 2">A 2</li><li aria-label="B 3">B 3</li></ul></div></div>
<div class="singleQuesId" data="2"><div class="TiMu" data="3"><div class="Zy_TItle">地球是圆的</div>
<ul><li aria-label="对">对</li><li aria-label="错">错</li></ul></div></div>
</form></body></html>"#;

fn graded(id: &str) -> String {
    format!(
        r#"<div class="TiMu newTiMu singleQuesId" data="{id}"><div class="Zy_TItle"><span class="newZy_TItle">【单选题】</span>题</div><div class="newAnswerBx"><div class="myAnswerBx"><span class="answerFont">我的答案：</span><div class="fl answerCon">A</div><div class="CorrectOrNot"><span class="marking_dui"></span></div></div></div></div>"#
    )
}

fn fast() -> serde_json::Value {
    json!({"chapter.max_tries": 2, "manual.relogin_every": 0})
}

/// Chapter 11 holds one chapter test; `page` answers the work page, `submit` the submission.
fn work_chapter(
    page: impl Fn(&Mock) -> (u16, String) + Send + Sync + 'static,
    submit: impl Fn() -> String + Send + Sync + 'static,
) -> impl Fn(&Mock, &Req) -> Option<(u16, &'static str, String)> + Send + Sync + 'static {
    move |m, r| {
        if let Some((k, num)) = scene::cards_of(r) {
            if k == "11" && num == "0" {
                let card = json!({"type": "workid", "jobid": "work-555", "enc": "e", "job": true,
                                  "property": {"title": "第一章检测", "workid": "555"}});
                return Some((200, HTML, mock::card_page("11", json!([card]))));
            }
            return None;
        }
        if r.path.ends_with("/mooc-ans/api/work") {
            let (status, body) = page(m);
            return Some((status, HTML, body));
        }
        if r.path.ends_with("/work/addStudentWorkNew") {
            return Some((200, JSON, submit()));
        }
        // after a submission: the first attempt scored 100, both answers marked right
        let submitted = !m.to("/work/addStudentWorkNew").is_empty();
        if submitted && r.path.ends_with("/work/record-list") {
            return Some((
                200,
                HTML,
                r#"<span class="viewNum">第1次</span><span class="viewScore">100分</span>"#.into(),
            ));
        }
        if submitted && r.path.ends_with("/work/record-detail") {
            return Some((200, HTML, format!("{}{}", graded("1"), graded("2"))));
        }
        if r.path == "/adapter" {
            let q: serde_json::Value = serde_json::from_str(&r.body).unwrap_or_default();
            let title = q["question"].as_str().unwrap_or("");
            let best = if title.contains("一加一") {
                json!(["2"])
            } else if title.contains("地球") {
                json!(["对"])
            } else {
                json!([])
            };
            return Some((200, JSON, json!({"answer": {"bestAnswer": best}}).to_string()));
        }
        None
    }
}

fn phases(out: &Outcome) -> Vec<String> {
    out.events
        .iter()
        .filter_map(|e| match e {
            Event::WorkPreview { phase, .. } => Some(phase.clone()),
            _ => None,
        })
        .collect()
}

fn ok_submit() -> String {
    json!({"status": true, "msg": "提交成功"}).to_string()
}

/// Every question found in the bank: filled in, submitted with pyFlag empty; the quiz panel sees
/// questions → filled → submitted.
#[test]
fn answers_from_the_bank_are_submitted() {
    let _g = SERIAL.lock();
    // once submitted the page is graded: the catch-up pass does not submit again
    let page = |m: &Mock| {
        let done = !m.to("/work/addStudentWorkNew").is_empty();
        (200, if done { graded("1") } else { PAGE.to_string() })
    };
    let (m, out) = scene::run(fast(), "", TIKU, work_chapter(page, ok_submit));
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("章节检测题库覆盖率： 100%"), "{log}");
    assert!(out.has("章节检测已提交并批阅，不再重复提交"), "{log}");
    assert!(out.has("提交答题成功 -> 提交成功"), "{log}");
    assert!(out.has("章节检测全部正确（成绩 100 分），通过！"), "{log}");
    let sub = m.to("/work/addStudentWorkNew");
    assert_eq!(sub.len(), 1, "{log}");
    assert_eq!(sub[0].form("pyFlag"), "");
    assert_eq!(sub[0].form("answer1"), "A");
    assert_eq!(sub[0].form("answer2"), "true");
    assert_eq!(sub[0].form("answertype1"), "0");
    assert_eq!(sub[0].form("answerwqbid"), "1,2,");
    assert_eq!(sub[0].form("workId"), "555");
    let p = phases(&out);
    for want in ["questions", "filled", "submitted"] {
        assert!(p.contains(&want.to_string()), "{p:?}");
    }
    assert_eq!(m.to("/adapter").len(), 2, "one query per question");
}

/// Upstream #657: chapter 1.2 shows finished in the chapter list, but its homework (a task point,
/// not passed yet) was never handed in. It is done now; the video left in
/// that finished chapter is optional and is not watched.
#[test]
fn homework_left_in_a_finished_chapter_is_done() {
    let _g = SERIAL.lock();
    let page = |m: &Mock| {
        let done = !m.to("/work/addStudentWorkNew").is_empty();
        (200, if done { graded("1") } else { PAGE.to_string() })
    };
    let work = work_chapter(page, ok_submit);
    let hook = move |m: &Mock, r: &Req| {
        if let Some((k, num)) = scene::cards_of(r) {
            return match (k, num) {
                ("11", "0") => Some((200, HTML, mock::card_page("11", json!([])))),
                ("12", "0") => {
                    let homework = json!({"type": "workid", "job": true, "jobid": "work-555", "enc": "e", "otherInfo": "nodeId_12-cpi_300&x=1",
                                          "property": {"title": "第一章作业", "_jobid": "work-555", "workid": "555"}});
                    let video = mock::video_card("j9", "o9", "选看视频.mp4", false, 0);
                    Some((200, HTML, mock::card_page("12", json!([homework, video]))))
                }
                _ => None,
            };
        }
        work(m, r)
    };
    let (m, out) = scene::run(fast(), "", TIKU, hook);
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("章节：1.2 已学完 显示已完成，但还有 1 个作业没有提交"), "{log}");
    assert!(out.has("提交答题成功 -> 提交成功"), "{log}");
    let sub = m.to("/work/addStudentWorkNew");
    assert_eq!(sub.len(), 1, "{log}");
    assert_eq!(sub[0].form("workId"), "555");
    assert!(m.to("/ananas/status/o9").is_empty(), "the optional video is not watched: {log}");
    assert!(!out.has("选看视频"), "{log}");
}

/// Kerxs/Lumi#1 (log): a homework card without `job` in a finished chapter is not opened. Such
/// cards say nothing about being handed in, most were long graded, and opening one per finished
/// chapter drew 403s and reminders about work already done. (In an unfinished chapter it is still
/// done: `homework_cards_without_job_are_kept`.)
#[test]
fn homework_without_job_in_a_finished_chapter_is_left_alone() {
    let _g = SERIAL.lock();
    let work = work_chapter(|_| (200, PAGE.to_string()), ok_submit);
    let hook = move |m: &Mock, r: &Req| {
        if let Some((k, num)) = scene::cards_of(r) {
            return match (k, num) {
                ("11", "0") => Some((200, HTML, mock::card_page("11", json!([])))),
                ("12", "0") => {
                    let homework = json!({"type": "workid", "enc": "e", "otherInfo": "nodeId_12-cpi_300&x=1",
                                          "property": {"title": "第一章作业", "_jobid": "work-555", "workid": "555"}});
                    Some((200, HTML, mock::card_page("12", json!([homework]))))
                }
                _ => None,
            };
        }
        work(m, r)
    };
    let (m, out) = scene::run(fast(), "", TIKU, hook);
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("章节：1.2 已学完 已完成所有任务点"), "{log}");
    assert!(!out.has("没有提交"), "{log}");
    assert!(m.to("/work/addStudentWorkNew").is_empty(), "{log}");
    assert!(m.to("/mooc-ans/api/work").is_empty(), "the page is not opened: {log}");
    assert!(out.manual().is_empty(), "{log}");
}

/// Half found (below cover_rate): saved, not submitted; unfound answers left empty.
#[test]
fn low_coverage_is_only_saved() {
    let _g = SERIAL.lock();
    let page = PAGE.replace("地球是圆的", "完全查不到的题");
    let (m, out) = scene::run(fast(), "", TIKU, work_chapter(move |_| (200, page.clone()), ok_submit));
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("章节检测题库覆盖率低于75%，不予提交"), "{log}");
    assert!(out.has("保存答题成功"), "{log}");
    let sub = m.to("/work/addStudentWorkNew");
    assert_eq!(sub[0].form("pyFlag"), "1");
    assert_eq!(sub[0].form("answer1"), "A");
    assert_eq!(sub[0].form("answer2"), "", "a random answer is not saved");
}

/// Already submitted and graded, or not created by the teacher: success with nothing sent.
#[test]
fn graded_and_not_created_are_skipped() {
    let _g = SERIAL.lock();
    let (m, out) = scene::run(fast(), "", TIKU, work_chapter(|_| (200, graded("1")), ok_submit));
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("章节检测已提交并批阅，不再重复提交: 第一章检测"), "{log}");
    assert!(m.to("/work/addStudentWorkNew").is_empty());
    assert!(m.to("/adapter").is_empty());

    let (m, out) = scene::run(fast(), "", TIKU, work_chapter(|_| (200, "教师未创建完成该测验".into()), ok_submit));
    assert_eq!(out.code, 0);
    assert!(out.has("跳过章节检测: 教师未创建完成该测验"), "{}", out.log_text());
    assert!(m.to("/work/addStudentWorkNew").is_empty());
}

/// Closed: not a failure (no retry); "checking" first, then the chapter is read again, logged in
/// again, tried again — still there, so it becomes a real reminder.
#[test]
fn closed_test_is_confirmed_then_left_to_the_user() {
    let _g = SERIAL.lock();
    let (m, out) = scene::run(
        fast(),
        "",
        TIKU,
        work_chapter(|_| (200, "<div>该测验已截止</div>".into()), ok_submit),
    );
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(
        out.has("章节检测无法自动作答（已截止或未到作答时间），请到超星确认: 第一章检测"),
        "{log}"
    );
    assert!(!out.has("重试任务"), "{log}");
    assert!(out.has("仍有 1 项内容没有完成，重新登录后再确认一次"), "{log}");
    let manual = out.manual();
    let mine: Vec<_> = manual.iter().filter(|(n, ..)| n.contains("第一章检测")).collect();
    assert!(mine.first().is_some_and(|(_, _, checking)| *checking), "{manual:?}");
    assert!(mine.iter().any(|(_, resolved, checking)| !resolved && !checking), "{manual:?}");
    assert!(out.has("自动任务已处理完；"), "{log}");
    assert!(m.to("/work/addStudentWorkNew").is_empty());
}

/// Closed at first, gone from the chapter when it is read again (the user did it): dismissed,
/// never a reminder.
#[test]
fn reminder_taken_back_when_the_chapter_no_longer_lists_it() {
    let _g = SERIAL.lock();
    let reads = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let r2 = reads.clone();
    let inner = work_chapter(|_| (200, "<div>该测验已截止</div>".into()), ok_submit);
    let (_m, out) = scene::run(fast(), "", TIKU, move |m, r| {
        if scene::cards_of(r) == Some(("11", "0")) && r2.fetch_add(1, std::sync::atomic::Ordering::SeqCst) >= 1 {
            return Some((200, HTML, mock::card_page("11", json!([]))));
        }
        inner(m, r)
    });
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    let manual = out.manual();
    assert!(
        manual.iter().all(|(_, resolved, checking)| *checking || *resolved),
        "only the checking note, never a reminder: {manual:?}"
    );
    assert!(out.has("所有课程学习任务已完成"), "{log}");
}

/// The submission is refused the same way every time: after max_tries the test goes to the user
/// (urgent) and the run goes on — no relogin, exit 0.
#[test]
fn same_failure_every_time_goes_to_the_user() {
    let _g = SERIAL.lock();
    let (m, out) = scene::run(
        fast(),
        "",
        TIKU,
        work_chapter(|_| (200, PAGE.into()), || json!({"status": false, "msg": "无效的参数"}).to_string()),
    );
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("提交答题失败 -> 无效的参数"), "{log}");
    assert!(
        out.has("章节检测「第一章检测」连续 2 次因同样原因失败（无效的参数），程序做不了，请到超星手动完成；其他章节继续"),
        "{log}"
    );
    assert!(!out.has("多次重试失败"), "{log}");
    let manual = out.manual();
    assert!(manual.iter().any(|(n, r, c)| n.contains("第一章检测") && !r && !c), "{manual:?}");
    assert!(m.to("/work/addStudentWorkNew").len() >= 2);
}

/// Kerxs/Lumi#8: a 403 work page was parsed like a question page, so every retry also logged
/// "no font file, the questions may be unencrypted", which looked like a broken font decoder.
/// Now the page is not parsed; the line says the status and the page title.
#[test]
fn forbidden_work_page_is_not_parsed_for_questions() {
    let _g = SERIAL.lock();
    let (_m, out) = scene::run(
        fast(),
        "",
        TIKU,
        work_chapter(
            |_| (403, "<html><head><title>无权限访问</title></head><body>403</body></html>".into()),
            ok_submit,
        ),
    );
    let log = out.log_text();
    assert!(out.has("无效响应 (Code: 403, 页面「无权限访问」), 重试中..."), "{log}");
    assert!(!out.has("字体"), "{log}");
    assert!(out.has("获取章节检测题目失败"), "{log}");
}
