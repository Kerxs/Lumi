//! Task points this program does not complete, reported for manual completion.
//!
//! Two steps so that few reminders become popups: `report` only says "可能需要手动，正在确认"
//! (the event carries `checking`); the scheduler looks again (`scheduler::settle_manual`) and then
//! `dismiss`es or `confirm`s. `urgent` reminders skip the first step.

use crate::decode::Obj;
use crate::event::{self, Event};
use crate::notification::Notifier;
use crate::util::get_str;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

pub const KIND_LABELS: &[(&str, &str)] = &[
    ("document", "文档 / 课件"),
    ("read", "阅读"),
    ("live", "直播"),
    ("questionnaire", "问卷"),
    ("survey", "问卷"),
    ("insertsurvey", "问卷"),
    ("vote", "投票"),
    ("bbs", "讨论"),
    ("insertbbs", "讨论"),
    ("topic", "讨论"),
    ("hyperlink", "链接"),
    ("insertbook", "图书"),
    ("insertimage", "图片"),
    ("work", "作业"),
    ("homework", "作业"),
    ("exam", "考试"),
    ("test", "测验"),
    ("quiz", "测验"),
    ("insertdoc", "文档 / 课件"),
    ("insertpdf", "文档 / 课件"),
    ("insertppt", "文档 / 课件"),
    ("text", "文字内容"),
    ("inserttext", "文字内容"),
    ("richtext", "文字内容"),
    ("link", "链接"),
    ("insertlink", "链接"),
    ("flash", "动画"),
    ("insertflash", "动画"),
    ("audio", "音频"),
    ("insertaudio", "音频"),
    ("signin", "签到"),
    ("sign", "签到"),
    ("evaluation", "评价"),
    ("insertevaluation", "评价"),
    ("workid-closed", "章节检测（已截止或未到作答时间）"),
    ("quiz-open", "随堂练习（正在进行，请尽快完成）"),
    ("captcha", "视频需要验证（请到超星打开播放一下）"),
    ("task-open", "课堂任务（进行中）"),
    ("workid-empty", "章节检测（没有读到题目）"),
    ("workid-error", "章节检测（程序做不了，请手动完成）"),
    ("workid-captcha", "章节检测（要输入验证码，请到超星打开）"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub course: String,
    pub chapter: String,
    pub kind: String,
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct Pending {
    pub item: Item,
    pub course: Obj,
    pub point: Obj,
    pub job: Obj,
}

struct State {
    seen: HashSet<String>,
    /// With the key of their task point.
    items: Vec<(String, Item)>,
    /// Taken back while the windows still show another one with the same name.
    unsaid: Vec<Item>,
    pending: BTreeMap<String, Pending>,
    order: Vec<String>,
    notifier: Option<Notifier>,
}

static STATE: Lazy<Mutex<State>> = Lazy::new(|| {
    Mutex::new(State {
        seen: HashSet::new(),
        items: Vec::new(),
        unsaid: Vec::new(),
        pending: BTreeMap::new(),
        order: Vec::new(),
        notifier: None,
    })
});

pub fn set_notifier(n: Option<Notifier>) {
    STATE.lock().notifier = n;
}

pub fn reset() {
    let mut s = STATE.lock();
    s.seen.clear();
    s.items.clear();
    s.unsaid.clear();
    s.pending.clear();
    s.order.clear();
}

pub fn kind_label(job: &Obj) -> String {
    let fl = get_str(job, "file_label");
    if !fl.is_empty() {
        return fl;
    }
    let mut kind = get_str(job, "card_type");
    if kind.is_empty() {
        kind = get_str(job, "type");
    }
    let kind = kind.to_lowercase();
    if let Some((_, l)) = KIND_LABELS.iter().find(|(k, _)| *k == kind) {
        return l.to_string();
    }
    if let Some((_, l)) = KIND_LABELS.iter().find(|(k, _)| kind.contains(k)) {
        return l.to_string();
    }
    if !kind.is_empty() && kind != "other" {
        format!("其他内容（{kind}）")
    } else {
        "其他内容".into()
    }
}

fn what(i: &Item) -> String {
    if i.name.is_empty() {
        i.kind.clone()
    } else {
        format!("{}「{}」", i.kind, i.name)
    }
}

fn emit(i: &Item, resolved: bool, checking: bool) {
    event::emit(Event::ManualTask {
        course: i.course.clone(),
        chapter: i.chapter.clone(),
        kind: i.kind.clone(),
        name: i.name.clone(),
        resolved,
        checking,
    });
}

fn point_id(point: &Obj) -> String {
    match point.get("id") {
        Some(v) => crate::util::py_str(v),
        None => get_str(point, "title"),
    }
}

pub fn key(course: &Obj, point: &Obj, job: &Obj) -> String {
    let t = job
        .get("type")
        .map(|v| if v.is_null() { "None".to_string() } else { crate::util::py_str(v) })
        .unwrap_or_else(|| "None".into());
    format!(
        "{}/{}/{}/{}",
        get_str(course, "courseId"),
        point_id(point),
        get_str(job, "jobid"),
        t
    )
}

/// One task point that may need the user (once per task point per run).
pub fn report(course: &Obj, point: &Obj, job: &Obj, urgent: bool) {
    let k = key(course, point, job);
    let mut name = get_str(job, "name");
    if name.is_empty() {
        name = get_str(job, "title");
    }
    let item = Item {
        course: get_str(course, "title"),
        chapter: get_str(point, "title"),
        kind: kind_label(job),
        name: name.trim().to_string(),
    };
    {
        let mut s = STATE.lock();
        if !s.seen.insert(k.clone()) {
            return;
        }
        s.order.push(k.clone());
        s.pending.insert(
            k.clone(),
            Pending {
                item: item.clone(),
                course: course.clone(),
                point: point.clone(),
                job: job.clone(),
            },
        );
    }
    if urgent {
        confirm(&k);
        return;
    }
    info!("可能需要手动完成，正在确认：{}（{} / {}）", what(&item), item.course, item.chapter);
    emit(&item, false, true);
}

/// What is being looked at again (for one chapter when `course` and `point` are given), in report order.
pub fn pending(filter: Option<(&Obj, &Obj)>) -> Vec<(String, Pending)> {
    let s = STATE.lock();
    s.order
        .iter()
        .filter_map(|k| s.pending.get(k).map(|p| (k.clone(), p.clone())))
        .filter(|(_, p)| match filter {
            None => true,
            Some((c, pt)) => p.course.get("courseId") == c.get("courseId") && p.point.get("id") == pt.get("id"),
        })
        .collect()
}

/// Still there after looking again: popup / push / summary.
pub fn confirm(k: &str) {
    let (item, notifier) = {
        let mut s = STATE.lock();
        let Some(p) = s.pending.remove(k) else { return };
        s.items.push((k.to_string(), p.item.clone()));
        (p.item, s.notifier.clone())
    };
    let w = what(&item);
    warn!("需要手动完成：{}（{} / {}），程序无法自动完成", w, item.course, item.chapter);
    emit(&item, false, false);
    if let Some(n) = notifier {
        n.send(&format!("chaoxing : 需要手动完成：{}\n{} / {}", w, item.course, item.chapter));
    }
}

pub fn confirm_all() {
    for (k, _) in pending(None) {
        confirm(&k);
    }
}

/// Gone after looking again: no reminder.
pub fn dismiss(k: &str) {
    let item = {
        let mut s = STATE.lock();
        match s.pending.remove(k) {
            Some(p) => p.item,
            None => return,
        }
    };
    info!("确认完毕，不需要手动处理：{}", what(&item));
    emit(&item, true, false);
}

/// The task was done after all: take its reminder back.
pub fn resolve(course: &Obj, name: &str) {
    let title = get_str(course, "title");
    let name = name.trim();
    if name.is_empty() {
        return;
    }
    let gone: Vec<Item> = {
        let mut s = STATE.lock();
        let named = |i: &Item| i.course == title && i.name == name;
        let mut gone: Vec<Item> = s.items.iter().map(|(_, i)| i).filter(|i| named(i)).cloned().collect();
        s.items.retain(|(_, i)| !named(i));
        let keys: Vec<String> = s
            .pending
            .iter()
            .filter(|(_, p)| p.item.course == title && p.item.name == name)
            .map(|(k, _)| k.clone())
            .collect();
        for k in keys {
            if let Some(p) = s.pending.remove(&k) {
                gone.push(p.item);
            }
        }
        gone
    };
    for i in gone {
        info!("已自动完成，不再需要手动处理：{}「{}」", i.kind, i.name);
        emit(&i, true, false);
    }
}

/// This task point was done after all (a chapter test handed in by the catch-up pass, after 超星
/// refused it at first): its own reminder goes, those of the other tests stay. Many tests of a
/// course have the same name and the windows look for course and name only, so they are told when
/// no reminder with this name is left, then once for each.
pub fn resolve_task(course: &Obj, point: &Obj, job: &Obj) {
    let k = key(course, point, job);
    let (gone, said) = {
        let mut s = STATE.lock();
        let at = s.items.iter().position(|(key, _)| *key == k);
        let Some(gone) = at.map(|i| s.items.remove(i).1).or_else(|| s.pending.remove(&k).map(|p| p.item)) else {
            return;
        };
        let named = |i: &Item| i.course == gone.course && i.name == gone.name;
        let shown = s.items.iter().any(|(_, i)| named(i)) || s.pending.values().any(|p| named(&p.item));
        s.unsaid.push(gone.clone());
        let said: Vec<Item> = if shown {
            vec![]
        } else {
            s.unsaid.iter().filter(|i| named(i)).cloned().collect()
        };
        if !shown {
            s.unsaid.retain(|i| !named(i));
        }
        (gone, said)
    };
    info!(
        "已自动完成，不再需要手动处理：{}（{} / {}）",
        what(&gone),
        gone.course,
        gone.chapter
    );
    for i in said {
        emit(&i, true, false);
    }
}

pub fn items() -> Vec<Item> {
    STATE.lock().items.iter().map(|(_, i)| i.clone()).collect()
}

pub fn summary() -> String {
    let found = items();
    if found.is_empty() {
        return String::new();
    }
    let mut kinds: Vec<(String, usize)> = Vec::new();
    for i in &found {
        match kinds.iter_mut().find(|(k, _)| *k == i.kind) {
            Some(slot) => slot.1 += 1,
            None => kinds.push((i.kind.clone(), 1)),
        }
    }
    let detail = kinds.iter().map(|(k, n)| format!("{k} {n} 项")).collect::<Vec<_>>().join("、");
    format!("有 {} 项内容需要手动完成（{}），请到超星完成", found.len(), detail)
}

pub fn obj(v: Value) -> Obj {
    v.as_object().cloned().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    //! Once per task
    //! point, "checking" first, confirm → popup event + push, dismiss / resolve take it back.
    use super::*;
    use crate::event::Event;
    use crate::notification::{Notifier, Provider};
    use crate::testsrv::{lock, Events, Reply, Server};
    use serde_json::json;

    fn manual_events(ev: &Events) -> Vec<(String, bool, bool)> {
        ev.take()
            .into_iter()
            .filter_map(|e| match e {
                Event::ManualTask {
                    name, resolved, checking, ..
                } => Some((name, resolved, checking)),
                _ => None,
            })
            .collect()
    }

    fn course() -> Obj {
        obj(json!({"courseId": "100", "title": "高数"}))
    }
    fn point(id: i64) -> Obj {
        obj(json!({"id": id, "title": format!("1.{id} 章")}))
    }

    #[test]
    fn report_checks_first_once_then_confirm_pushes_and_lists() {
        let _g = lock();
        reset();
        let push = Server::start(|_| Reply::json(&json!({"code": 0})));
        set_notifier(Some(Notifier {
            provider: Provider::ServerChan(format!("{}/send", push.origin)),
        }));
        let ev = Events::install();
        let job = obj(json!({"jobid": "j1", "type": "read", "name": " 阅读材料 "}));
        report(&course(), &point(1), &job, false);
        report(&course(), &point(1), &job, false); // the same task point again: nothing new
        assert_eq!(manual_events(&ev), vec![("阅读材料".to_string(), false, true)]);
        assert!(push.hits().is_empty(), "checking does not push");
        assert!(items().is_empty());
        let waiting = pending(Some((&course(), &point(1))));
        assert_eq!(waiting.len(), 1);
        assert!(pending(Some((&course(), &point(2)))).is_empty());

        confirm(&waiting[0].0);
        assert_eq!(manual_events(&ev), vec![("阅读材料".to_string(), false, false)]);
        let sent = push.hits();
        assert_eq!(sent.len(), 1);
        assert!(
            sent[0].body_text().contains("需要手动完成：阅读「阅读材料」"),
            "{}",
            sent[0].body_text()
        );
        assert_eq!(items()[0].kind, "阅读");
        assert_eq!(summary(), "有 1 项内容需要手动完成（阅读 1 项），请到超星完成");
        // confirmed once: confirming again does nothing
        confirm(&waiting[0].0);
        assert_eq!(items().len(), 1);
        set_notifier(None);
        crate::event::uninstall();
    }

    #[test]
    fn urgent_skips_checking_dismiss_and_resolve_take_back() {
        let _g = lock();
        reset();
        let ev = Events::install();
        report(
            &course(),
            &point(1),
            &obj(json!({"jobid": "a", "type": "work", "name": "随堂练习"})),
            true,
        );
        assert_eq!(manual_events(&ev), vec![("随堂练习".to_string(), false, false)]);
        assert!(pending(None).is_empty());

        report(
            &course(),
            &point(2),
            &obj(json!({"jobid": "b", "type": "bbs", "name": "讨论"})),
            false,
        );
        let k = pending(None)[0].0.clone();
        ev.take();
        dismiss(&k);
        assert_eq!(manual_events(&ev), vec![("讨论".to_string(), true, false)]);
        assert!(items().iter().all(|i| i.name != "讨论"), "dismissed: no reminder");

        // done by the program after all: the confirmed reminder is taken back
        resolve(&course(), " 随堂练习 ");
        assert_eq!(manual_events(&ev), vec![("随堂练习".to_string(), true, false)]);
        assert!(items().is_empty());
        assert_eq!(summary(), "");
        // confirm_all confirms what is still waiting, in report order
        report(&course(), &point(3), &obj(json!({"jobid": "c", "type": "vote"})), false);
        report(&course(), &point(4), &obj(json!({"jobid": "d", "type": "vote"})), false);
        confirm_all();
        assert_eq!(items().len(), 2);
        assert_eq!(summary(), "有 2 项内容需要手动完成（投票 2 项），请到超星完成");
        crate::event::uninstall();
        reset();
    }

    /// A chapter test handed in after all: its own reminder goes, the one of the test with the same
    /// name in another chapter stays, also in the window (which looks for course and name only).
    #[test]
    fn a_task_done_after_all_takes_back_its_own_reminder_only() {
        let _g = lock();
        reset();
        let ev = Events::install();
        let test = |id: &str| obj(json!({"jobid": id, "type": "workid", "name": "章节测验", "card_type": "workid-captcha"}));
        for i in 1..=3 {
            report(&course(), &point(i), &test(&format!("w{i}")), true);
        }
        ev.take();
        let done = |id: &str| obj(json!({"jobid": id, "type": "workid", "name": "章节测验"}));
        resolve_task(&course(), &point(2), &done("w2"));
        let left: Vec<String> = items().into_iter().map(|i| i.chapter).collect();
        assert_eq!(left, ["1.1 章", "1.3 章"]);
        assert!(manual_events(&ev).is_empty(), "the window could take back the wrong one");
        resolve_task(&course(), &point(1), &done("w1"));
        assert!(manual_events(&ev).is_empty());
        resolve_task(&course(), &point(3), &done("w3"));
        assert_eq!(
            manual_events(&ev),
            vec![("章节测验".to_string(), true, false); 3],
            "all three rows go"
        );
        assert_eq!(summary(), "");
        // two tests with one name in one chapter
        for id in ["a", "b"] {
            report(&course(), &point(6), &test(id), true);
        }
        ev.take();
        resolve_task(&course(), &point(6), &done("b"));
        assert_eq!(items().len(), 1, "a is still to be done");
        assert!(manual_events(&ev).is_empty());
        resolve_task(&course(), &point(6), &done("b"));
        assert_eq!(items().len(), 1);
        resolve_task(&course(), &point(6), &done("a"));
        assert_eq!(manual_events(&ev).len(), 2);
        // never reported: nothing happens; still being looked at: gone too
        resolve_task(&course(), &point(4), &done("w4"));
        report(&course(), &point(5), &test("w5"), false);
        ev.take();
        resolve_task(&course(), &point(5), &done("w5"));
        assert_eq!(manual_events(&ev), vec![("章节测验".to_string(), true, false)]);
        assert!(pending(None).is_empty());
        crate::event::uninstall();
        reset();
    }

    #[test]
    fn labels_and_keys() {
        let j = |v: serde_json::Value| obj(v);
        assert_eq!(kind_label(&j(json!({"file_label": "PDF", "type": "document"}))), "PDF");
        assert_eq!(kind_label(&j(json!({"card_type": "insertbbs"}))), "讨论");
        assert_eq!(kind_label(&j(json!({"type": "Live"}))), "直播");
        assert_eq!(kind_label(&j(json!({"type": "zzunknown"}))), "其他内容（zzunknown）");
        assert_eq!(kind_label(&j(json!({"type": "other"}))), "其他内容");
        assert_eq!(kind_label(&j(json!({}))), "其他内容");
        // python's f"{course}/{point}/{jobid}/{type}" with None for a missing type
        assert_eq!(key(&course(), &point(7), &j(json!({"jobid": "x"}))), "100/7/x/None");
        assert_eq!(
            key(
                &course(),
                &obj(json!({"title": "无 id"})),
                &j(json!({"jobid": "x", "type": "read"}))
            ),
            "100/无 id/x/read"
        );
    }
}
