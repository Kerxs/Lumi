//! Homework and live scenarios against the mock: the homework list, answer and
//! submit / save, a failed homework goes to the user; a live stream watched minute by minute and
//! confirmed on its card; refused reports go to the user.

mod common;

use common::mock::{self, Mock, Req, HTML, JSON};
use common::scene::{self, SERIAL};
use serde_json::json;

const TIKU: &str = "[tiku]\nprovider = TikuAdapter\nurl = {origin}/adapter\nsubmit = true\ncover_rate = 0.75\ndelay = 0\n";
const HW_ON: &str = "auto_homework = true\nhomework_submit = true";

const LIST: &str = r#"<ul>
<li data="https://mooc1.chaoxing.com/mooc-ans/mooc2/work/dowork?courseId=100&workId=71&answerId=1&enc=a"><p class="overHidden2">第一次作业</p><p class="status">未交</p></li>
<li data="https://mooc1.chaoxing.com/mooc-ans/mooc2/work/dowork?courseId=100&workId=72&answerId=2&enc=b"><p class="overHidden2">第二次作业</p><p class="status">已完成</p></li>
<li data="https://mooc1.chaoxing.com/mooc-ans/mooc2/work/dowork?courseId=100&workId=73&answerId=3&enc=c"><p class="overHidden2">第三次作业</p><p class="status">已截止</p></li>
<li data="https://mooc1.chaoxing.com/mooc-ans/mooc2/work/dowork?courseId=100&workId=74&answerId=4&enc=d"><p class="overHidden2">第四次作业</p><p class="status">未交</p></li>
</ul>"#;

const HW_PAGE: &str = r#"<form id="submitForm"><input type="hidden" name="workId" value="71"/><input type="hidden" name="courseId" value="100"/>
<div class="questionLi" data="9"><h3 class="mark_name">1. 一加一等于几（单选题）</h3>
<div class="answerBg"><span class="num_option" data="A">A</span><div class="answer_p">2</div></div>
<div class="answerBg"><span class="num_option" data="B">B</span><div class="answer_p">3</div></div>
<input type="hidden" name="answertype9" value="0"/></div></form>"#;

fn adapter(r: &Req) -> Option<(u16, &'static str, String)> {
    (r.path == "/adapter").then(|| (200, JSON, json!({"answer": {"bestAnswer": ["2"]}}).to_string()))
}

fn homework(m: &Mock, r: &Req) -> Option<(u16, &'static str, String)> {
    if r.path.ends_with("/visit/stucoursemiddle") {
        return Some((
            200,
            HTML,
            r#"<input type="hidden" id="workEnc" value="WE"/><input id="cpi" value="300"/>"#.into(),
        ));
    }
    if r.path.ends_with("/mooc2/work/list") {
        assert_eq!(r.q("enc"), "WE");
        return Some((200, HTML, LIST.into()));
    }
    if r.path.ends_with("/mooc2/work/dowork") {
        return Some(match r.q("workId") {
            "71" => (200, HTML, HW_PAGE.into()),
            _ => (200, HTML, "<div>页面上什么也没有</div>".into()),
        });
    }
    if r.path.ends_with("/work/addStudentWorkNew") {
        let _ = m;
        return Some((200, JSON, json!({"status": true, "msg": "ok"}).to_string()));
    }
    adapter(r)
}

/// Only the unfinished, open ones are done: #1 answered and submitted, #4 has no questions and
/// goes to the user at once (urgent), done / closed ones are left alone; the run still succeeds.
#[test]
fn homework_list_answer_submit_and_failures() {
    let _g = SERIAL.lock();
    let (m, out) = scene::run(json!({}), HW_ON, TIKU, homework);
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("「测试课程」共 4 份作业，未完成 2 份"), "{log}");
    assert!(out.has("作业「第一次作业」：1 题，查到答案 1 题（100%）"), "{log}");
    assert!(out.has("已提交作业「第一次作业」"), "{log}");
    assert!(out.has("作业「第四次作业」未能自动完成：页面上没有读到题目"), "{log}");
    assert!(out.has("作业：提交 1 份，只保存 0 份，已交过 0 份，未能完成 1 份"), "{log}");
    let sub = m.to("/work/addStudentWorkNew");
    assert_eq!(sub.len(), 1);
    assert_eq!(sub[0].form("answer9"), "A");
    assert_eq!(sub[0].form("answertype9"), "0");
    assert_eq!(sub[0].form("pyFlag"), "");
    assert_eq!(sub[0].form("answerwqbid"), "9,");
    let opened: Vec<String> = m.to("/mooc2/work/dowork").iter().map(|r| r.q("workId").to_string()).collect();
    assert_eq!(opened, ["71", "74"]);
    let manual = out.manual();
    assert!(manual.iter().any(|(n, r, c)| n == "第四次作业" && !r && !c), "{manual:?}");
}

/// homework_submit off: saved (pyFlag 1), counted as saved.
#[test]
fn homework_only_saved_when_submit_is_off() {
    let _g = SERIAL.lock();
    let (m, out) = scene::run(json!({}), "auto_homework = true\nhomework_submit = false", TIKU, homework);
    let log = out.log_text();
    assert!(out.has("已保存（未提交）作业「第一次作业」"), "{log}");
    assert!(out.has("作业：提交 0 份，只保存 1 份"), "{log}");
    assert_eq!(m.to("/work/addStudentWorkNew")[0].form("pyFlag"), "1");
}

/// Four questions, only the first found (a 判断题 answered "也许" is not found either): below
/// cover_rate nothing random goes in. Only the found answer is saved (pyFlag 1), the others are
/// left empty, and the 作业 goes to the user. Before: all four filled (three at random) and submitted.
const HW_FOUR: &str = r#"<form id="submitForm"><input type="hidden" name="workId" value="71"/><input type="hidden" name="courseId" value="100"/>
<div class="questionLi" data="9"><h3 class="mark_name">1. 一加一等于几（单选题）</h3>
<div class="answerBg"><span class="num_option" data="A">A</span><div class="answer_p">2</div></div>
<div class="answerBg"><span class="num_option" data="B">B</span><div class="answer_p">3</div></div>
<input type="hidden" name="answertype9" value="0"/></div>
<div class="questionLi" data="10"><h3 class="mark_name">2. 二加二等于几（单选题）</h3>
<div class="answerBg"><span class="num_option" data="A">A</span><div class="answer_p">4</div></div>
<div class="answerBg"><span class="num_option" data="B">B</span><div class="answer_p">5</div></div>
<input type="hidden" name="answertype10" value="0"/></div>
<div class="questionLi" data="11"><h3 class="mark_name">3. 三加三等于几（单选题）</h3>
<div class="answerBg"><span class="num_option" data="A">A</span><div class="answer_p">6</div></div>
<div class="answerBg"><span class="num_option" data="B">B</span><div class="answer_p">7</div></div>
<input type="hidden" name="answertype11" value="0"/></div>
<div class="questionLi" data="12"><h3 class="mark_name">4. 地球是圆的（判断题）</h3>
<div class="answerBg"><span class="num_option" data="true">A</span><div class="answer_p">对</div></div>
<div class="answerBg"><span class="num_option" data="false">B</span><div class="answer_p">错</div></div>
<input type="hidden" name="answertype12" value="3"/></div></form>"#;

fn homework_four(m: &Mock, r: &Req) -> Option<(u16, &'static str, String)> {
    if r.path.ends_with("/mooc2/work/dowork") && r.q("workId") == "71" {
        return Some((200, HTML, HW_FOUR.into()));
    }
    if r.path == "/adapter" {
        let q = serde_json::from_str::<serde_json::Value>(&r.body).unwrap_or_default()["question"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let best: Vec<&str> = if q.contains("一加一") {
            vec!["2"]
        } else if q.contains("地球") {
            vec!["也许"]
        } else {
            vec![]
        };
        return Some((200, JSON, json!({"answer": {"bestAnswer": best}}).to_string()));
    }
    homework(m, r)
}

#[test]
fn homework_below_cover_rate_saves_only_found_answers() {
    let _g = SERIAL.lock();
    let (m, out) = scene::run(json!({}), HW_ON, TIKU, homework_four);
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("作业「第一次作业」：4 题，查到答案 1 题（25%）"), "{log}");
    assert!(out.has("只保存了查到的答案、没有提交"), "{log}");
    let sub = m.to("/work/addStudentWorkNew");
    assert_eq!(sub.len(), 1);
    assert_eq!(sub[0].form("pyFlag"), "1", "not submitted");
    assert_eq!(sub[0].form("answer9"), "A");
    for id in ["10", "11", "12"] {
        assert_eq!(sub[0].form(&format!("answer{id}")), "", "question {id}: nothing random");
    }
    let manual = out.manual();
    assert!(manual.iter().any(|(n, r, c)| n == "第一次作业" && !r && !c), "{manual:?}");
}

/// Nothing found at all: the 作业 is not touched (a draft of the user's is kept) and goes to the user.
#[test]
fn homework_with_no_answer_found_is_left_alone() {
    let _g = SERIAL.lock();
    let none = |m: &Mock, r: &Req| {
        if r.path == "/adapter" {
            return Some((200, JSON, json!({"answer": {"bestAnswer": []}}).to_string()));
        }
        homework(m, r)
    };
    let (m, out) = scene::run(json!({}), HW_ON, TIKU, none);
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("作业「第一次作业」没有查到任何答案，未作答"), "{log}");
    assert!(m.to("/work/addStudentWorkNew").is_empty(), "{log}");
    assert!(out.manual().iter().any(|(n, _, _)| n == "第一次作业"));
}

/// An open in-class quiz is announced at once; a finished one or another kind is not.
#[test]
fn open_class_activities_are_announced() {
    let _g = SERIAL.lock();
    let (_m, out) = scene::run(json!({}), "watch_activities = true", "", |_, r| {
        r.path.ends_with("/active/student/activelist").then(|| {
            let list = json!([
                {"id": 1, "activeType": 42, "status": 1, "nameOne": "随堂小测", "nameFour": "剩 5 分钟"},
                {"id": 2, "activeType": 42, "status": 2, "nameOne": "已结束的"},
                {"id": 3, "activeType": 2, "status": 1, "nameOne": "签到"}
            ]);
            (200, JSON, json!({"result": 1, "data": {"activeList": list}}).to_string())
        })
    });
    let manual = out.manual();
    let names: Vec<&str> = manual.iter().map(|(n, ..)| n.as_str()).collect();
    assert_eq!(names, ["随堂小测（剩 5 分钟）"], "{}", out.log_text());
    assert!(!manual[0].2, "urgent: not checking");
}

fn live_card(passed: bool) -> serde_json::Value {
    json!({"type": "live", "jobid": "live-1", "isPassed": passed, "job": true,
           "property": {"title": "第一场直播", "_jobid": "j9", "liveId": "L1", "streamName": "s1", "vdoid": "v1"}})
}

fn live_chapter(save: &'static str, minutes: i64) -> impl Fn(&Mock, &Req) -> Option<(u16, &'static str, String)> + Send + Sync + 'static {
    move |m, r| {
        if scene::cards_of(r) == Some(("11", "0")) {
            // shown passed once every minute was reported
            let passed = m.to("/saveTimePc").len() as i64 >= minutes && save == "@success";
            return Some((200, HTML, mock::card_page("11", json!([live_card(passed)]))));
        }
        if r.path.ends_with("/ananas/live/liveinfo") {
            assert_eq!(r.q("liveid"), "L1");
            assert_eq!(r.q("jobid"), "j9");
            return Some((200, JSON, json!({"temp": {"data": {"duration": minutes * 60 - 30}}}).to_string()));
        }
        if r.path.ends_with("/saveTimePc") {
            return Some((200, HTML, save.to_string()));
        }
        None
    }
}

/// Watched minute by minute (one report per minute), then 超星 shows the card passed.
#[test]
fn live_watched_and_confirmed_on_its_card() {
    let _g = SERIAL.lock();
    let (m, out) = scene::run(json!({"live.report_every": 0}), "", "", live_chapter("@success", 2));
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("任务完成: 第一场直播"), "{log}");
    let saves = m.to("/saveTimePc");
    assert_eq!(saves.len(), 2, "{log}");
    assert_eq!(saves[0].q("streamName"), "s1");
    assert_eq!(saves[0].q("vdoid"), "v1");
    assert_eq!(saves[0].q("userId"), "42");
    assert!(out.manual().is_empty(), "{:?}", out.manual());
}

/// Every report refused: stops after three, and the live stream goes to the user (after the
/// confirmation pass finds it still there); the run is not stopped.
#[test]
fn refused_live_reports_go_to_the_user() {
    let _g = SERIAL.lock();
    let (m, out) = scene::run(
        json!({"live.report_every": 0, "manual.relogin_every": 0}),
        "",
        "",
        live_chapter("error", 5),
    );
    let log = out.log_text();
    assert_eq!(out.code, 0, "{log}");
    assert!(out.has("直播「第一场直播」的观看时长连续 3 次没有提交成功，停止观看"), "{log}");
    assert!(out.has("任务未完成: 第一场直播"), "{log}");
    assert!(m.to("/saveTimePc").len() >= 3);
    let manual = out.manual();
    assert!(manual.iter().any(|(n, r, c)| n == "第一场直播" && !r && !c), "{manual:?}");
}

/// auto_live off: never watched, straight to the reminders.
#[test]
fn live_not_watched_when_auto_live_is_off() {
    let _g = SERIAL.lock();
    let (m, out) = scene::run(json!({}), "auto_live = false", "", live_chapter("@success", 2));
    assert_eq!(out.code, 0);
    assert!(m.to("/saveTimePc").is_empty());
    assert!(m.to("/ananas/live/liveinfo").is_empty());
    assert!(out.manual().iter().any(|(n, ..)| n == "第一场直播"), "{}", out.log_text());
}
