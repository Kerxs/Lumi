//! 屏幕读题 (1.2.0): read the questions on the page the user has open (an ongoing 随堂练习, a
//! 课堂活动, an exam), answer them with the configured answer sources (`answer::Tiku`, so the
//! 题库 / AI / 答题模式 / 多 AI 审题 settings all apply), fill them in, and submit.
//!
//! The platforms only provide a [`Screen`]: the page as an accessibility snapshot (Windows UI
//! Automation, Linux AT-SPI, Android AccessibilityService) and a way to act on its elements.
//! Everything else is here so the three behave the same.
//!
//! Limits (CLAUDE.md, 屏幕读题):
//! - Reads once when the user asks (hotkey, tray, floating button); never watches in the background.
//! - Nothing here works around proctoring or anti-cheating measures: a page that refuses to be read
//!   (`Snapshot::secure`, FLAG_SECURE, a lockdown browser) is reported as such and left alone.
//! - Submits only when every filled answer was read back as filled, nothing failed, and enough
//!   questions have an answer (`Tiku::cover_rate`, the same gate as chapter tests); otherwise it
//!   fills what it has and asks the user to finish and submit.

use crate::answer::Tiku;
use crate::decode::Question;
use crate::matching;
use crate::telemetry;
use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;

/// One element of the page, in reading order. `rect` is x, y, width, height in screen pixels.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Node {
    pub id: String,
    /// radio, checkbox, edit, button, text, image, link or other.
    pub role: String,
    pub text: String,
    pub rect: [f64; 4],
    pub checked: Option<bool>,
    pub value: Option<String>,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub nodes: Vec<Node>,
    /// The area the snapshot covers (x, y, width, height), for the screenshot fallback.
    pub area: [f64; 4],
    /// The page does not allow reading (FLAG_SECURE, a lockdown browser, …).
    pub secure: bool,
}

impl Snapshot {
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("页面内容读不懂：{e}"))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Action {
    Click {
        node: String,
    },
    SetText {
        node: String,
        text: String,
    },
    /// Screenshot fallback: a point on the screen.
    ClickAt {
        x: f64,
        y: f64,
    },
}

/// What the platform gives the reader.
pub trait Screen {
    fn snapshot(&mut self) -> Result<Snapshot, String>;
    fn act(&mut self, action: &Action) -> Result<(), String>;
    /// The same area as a picture (`data:image/png;base64,…`), when the platform can take one.
    fn screenshot(&mut self) -> Option<String> {
        None
    }
    fn pause(&mut self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

#[derive(Debug, Clone)]
pub struct Opt {
    pub letter: char,
    pub text: String,
    /// The element to click; empty with a screen point instead (screenshot fallback).
    pub node: String,
    pub at: Option<(f64, f64)>,
    pub checked: Option<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct Item {
    pub q: Question,
    pub opts: Vec<Opt>,
    /// Text inputs, in order (填空 blanks, or the one 简答 box).
    pub blanks: Vec<(String, Option<String>)>,
    pub answer: Option<String>,
    pub source: String,
    pub state: State,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Read,
    /// No answer, or no confident one: left for the user.
    Unsure,
    Filled,
    /// Clicked on a screen point; could not be read back.
    Unconfirmed,
    Failed,
}

#[derive(Debug, Default)]
pub struct Page {
    pub items: Vec<Item>,
    pub submit: Option<String>,
    pub next: Option<String>,
    pub done: bool,
}

static HEADER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^(?:(\d{1,3})\s*[\.、．]\s*)?(?:[\(（【\[]\s*(单选题|多选题|判断题|填空题|简答题|名词解释|论述题|计算题|问答题)[^\)）】\]]*[\)）】\]]\s*)?(.*)$").unwrap()
});
static SECTION: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[一二三四五六七八九十]+\s*[\.、．]\s*(单选题|多选题|判断题|填空题|简答题)").unwrap());
static OPTION: Lazy<Regex> = Lazy::new(|| Regex::new(r"^([A-H])(?:\s*[\.、．:：]\s*|\s+)(.+)$").unwrap());
static LETTER_ONLY: Lazy<Regex> = Lazy::new(|| Regex::new(r"^([A-H])\s*[\.、．:：]?$").unwrap());
static BLANKS_SPLIT: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s*(?:#|\n|；|;|\|)\s*").unwrap());

const TRUE_WORDS: &[&str] = &["对", "正确", "√", "✓", "✔", "是", "T", "true", "True", "TRUE"];
const FALSE_WORDS: &[&str] = &["错", "错误", "×", "✗", "✘", "否", "F", "false", "False", "FALSE"];
const SUBMIT_WORDS: &[&str] = &["交卷", "提交", "提交作业", "提交答案", "提交试卷", "我要交卷"];
const NEXT_WORDS: &[&str] = &["下一题", "下一页"];
const CONFIRM_WORDS: &[&str] = &["确认提交", "确认交卷", "确定提交", "确定", "确认"];
const DONE_WORDS: &[&str] = &["提交成功", "交卷成功", "已提交", "已交卷", "作答完成"];

fn qtype(tag: &str) -> &'static str {
    match tag {
        "单选题" => "single",
        "多选题" => "multiple",
        "判断题" => "judgement",
        "填空题" => "completion",
        _ => "shortanswer",
    }
}

fn type_code(t: &str) -> &'static str {
    match t {
        "single" => "0",
        "multiple" => "1",
        "completion" => "2",
        "judgement" => "3",
        _ => "4",
    }
}

fn clean(text: &str) -> String {
    let t = matching::normalize_chars(text);
    let t: String = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = t.trim();
    // 超星's option elements are labelled "A xxx选择".
    t.strip_suffix("选择").map(str::trim_end).unwrap_or(t).to_string()
}

fn is_word(t: &str, words: &[&str]) -> bool {
    words.contains(&t)
}

fn truthy(text: &str) -> Option<bool> {
    let t = OPTION.captures(text).map(|c| c[2].to_string()).unwrap_or_else(|| text.to_string());
    let t = t.trim();
    if TRUE_WORDS.contains(&t) {
        Some(true)
    } else if FALSE_WORDS.contains(&t) {
        Some(false)
    } else {
        None
    }
}

/// Split a snapshot into questions, and find the submit / next buttons.
pub fn parse(s: &Snapshot) -> Page {
    let mut page = Page::default();
    let mut section = "";
    let mut pending_no: Option<String> = None;
    let mut pending_letter: Option<(char, String)> = None;
    let mut cur: Option<Item> = None;
    let finish = |cur: &mut Option<Item>, page: &mut Page| {
        if let Some(mut it) = cur.take() {
            let qt = if !it.q.qtype.is_empty() {
                it.q.qtype.clone()
            } else if it.opts.len() == 2 && it.opts.iter().all(|o| truthy(&o.text).is_some()) {
                "judgement".into()
            } else if !it.opts.is_empty() {
                "single".into()
            } else if it.blanks.len() > 1 {
                "completion".into()
            } else {
                "shortanswer".into()
            };
            if qt == "single" && it.opts.len() == 2 && it.opts.iter().all(|o| truthy(&o.text).is_some()) {
                it.q.qtype = "judgement".into();
            } else {
                it.q.qtype = qt;
            }
            it.q.type_code = type_code(&it.q.qtype).into();
            it.q.options = it
                .opts
                .iter()
                .map(|o| format!("{}. {}", o.letter, o.text))
                .collect::<Vec<_>>()
                .join("\n");
            it.q.id = (page.items.len() + 1).to_string();
            if !it.q.title.is_empty() && (!it.opts.is_empty() || !it.blanks.is_empty()) {
                page.items.push(it);
            }
        }
    };
    for n in &s.nodes {
        let t = clean(&n.text);
        let enabled = n.enabled != Some(false);
        match n.role.as_str() {
            "radio" | "checkbox" => {
                let Some(it) = cur.as_mut() else { continue };
                if n.role == "checkbox" && it.q.qtype.is_empty() {
                    it.q.qtype = "multiple".into();
                }
                let next = (b'A' + it.opts.len() as u8) as char;
                let (letter, text) = match OPTION.captures(&t) {
                    Some(c) => (c[1].chars().next().unwrap_or(next), c[2].trim().to_string()),
                    None => match pending_letter.take() {
                        Some((l, _)) if t.is_empty() => (l, String::new()),
                        _ => (next, t.clone()),
                    },
                };
                it.opts.push(Opt {
                    letter,
                    text,
                    node: n.id.clone(),
                    at: None,
                    checked: n.checked,
                });
            }
            "edit" => {
                if let Some(it) = cur.as_mut() {
                    it.blanks.push((n.id.clone(), n.value.clone()));
                }
            }
            "button" | "link" if is_word(&t, SUBMIT_WORDS) => {
                if enabled {
                    page.submit = Some(n.id.clone());
                }
            }
            "button" | "link" if is_word(&t, NEXT_WORDS) => {
                if enabled {
                    page.next = Some(n.id.clone());
                }
            }
            _ => {
                if t.is_empty() {
                    continue;
                }
                if DONE_WORDS.iter().any(|w| t.contains(w)) && t.chars().count() <= 20 {
                    page.done = true;
                }
                if let Some(c) = SECTION.captures(&t) {
                    finish(&mut cur, &mut page);
                    section = qtype(&c[1]);
                    continue;
                }
                if t.chars().all(|c| c.is_ascii_digit()) && t.len() <= 3 {
                    pending_no = Some(t);
                    continue;
                }
                if let Some(c) = HEADER.captures(&t) {
                    let numbered = c.get(1).is_some() || pending_no.is_some();
                    let tag = c.get(2).map(|m| m.as_str());
                    let rest = c[3].trim().to_string();
                    let starts = (numbered && (tag.is_some() || !rest.is_empty()) && c.get(1).is_some())
                        || tag.is_some()
                        || (pending_no.is_some()
                            && !rest.is_empty()
                            && cur.as_ref().is_none_or(|i| !i.opts.is_empty() || !i.blanks.is_empty()));
                    if starts {
                        finish(&mut cur, &mut page);
                        pending_no = None;
                        let qt = tag.map(qtype).unwrap_or(section);
                        cur = Some(Item {
                            q: Question {
                                title: rest,
                                qtype: qt.to_string(),
                                ..Default::default()
                            },
                            ..Default::default()
                        });
                        continue;
                    }
                }
                let Some(it) = cur.as_mut() else { continue };
                // A text option ("A. xxx", or "A" then "xxx") that is itself the click target.
                let expected = (b'A' + it.opts.len() as u8) as char;
                if let Some(c) = LETTER_ONLY.captures(&t) {
                    if c[1].starts_with(expected) {
                        pending_letter = Some((expected, n.id.clone()));
                        continue;
                    }
                }
                if let Some((l, id)) = pending_letter.take() {
                    it.opts.push(Opt {
                        letter: l,
                        text: t,
                        node: id,
                        at: None,
                        checked: n.checked,
                    });
                    continue;
                }
                if let Some(c) = OPTION.captures(&t) {
                    if c[1].starts_with(expected) && !it.q.title.is_empty() {
                        it.opts.push(Opt {
                            letter: expected,
                            text: c[2].trim().to_string(),
                            node: n.id.clone(),
                            at: None,
                            checked: n.checked,
                        });
                        continue;
                    }
                }
                // Text repeated inside a control (the radio's own label) is not new content.
                if it
                    .opts
                    .iter()
                    .any(|o| o.text.contains(&t) || t.contains(&o.text) && !o.text.is_empty())
                {
                    continue;
                }
                if it.opts.is_empty() && it.blanks.is_empty() && !it.q.title.contains(&t) {
                    if !it.q.title.is_empty() {
                        it.q.title.push(' ');
                    }
                    it.q.title.push_str(&t);
                }
            }
        }
    }
    finish(&mut cur, &mut page);
    page
}

/// Ask the answer sources. No random answers: an item without one is left for the user.
pub fn answer(tiku: &Tiku, items: &mut [Item], delay: f64) -> usize {
    let mut qs: Vec<Question> = items.iter().map(|i| i.q.clone()).collect();
    let mut answers = tiku.query_all(&mut qs, delay, &[]);
    answers.resize(items.len(), (None, None));
    let mut found = 0;
    for (it, (res, origin)) in items.iter_mut().zip(answers) {
        it.source = origin.unwrap_or_default();
        let Some(res) = res.filter(|r| !r.trim().is_empty()) else {
            it.state = State::Unsure;
            continue;
        };
        let a = match it.q.qtype.as_str() {
            "single" | "multiple" => matching::choice_letters(
                &it.q.options,
                &res,
                it.q.qtype == "multiple",
                crate::rules::f64_or("match.similarity", 0.8),
            ),
            "judgement" => match tiku.judgement_select(&res) {
                Some(true) => "true".into(),
                Some(false) => "false".into(),
                None => String::new(),
            },
            _ => res.trim().to_string(),
        };
        if a.is_empty() {
            it.state = State::Unsure;
        } else {
            it.answer = Some(a);
            found += 1;
        }
    }
    found
}

fn click(o: &Opt) -> Action {
    match o.at {
        Some((x, y)) if o.node.is_empty() => Action::ClickAt { x, y },
        _ => Action::Click { node: o.node.clone() },
    }
}

/// The steps that put an item's answer on the page. Multiple choice only changes what differs.
pub fn fill_actions(it: &Item) -> Vec<Action> {
    let Some(a) = it.answer.as_deref() else { return vec![] };
    match it.q.qtype.as_str() {
        "judgement" => {
            let want = a == "true";
            let pick = it.opts.iter().find(|o| truthy(&o.text) == Some(want)).or_else(|| {
                // Unlabelled 对 / 错: the first is 对.
                it.opts.get(if want { 0 } else { 1 })
            });
            match pick {
                Some(o) if o.checked != Some(true) => vec![click(o)],
                _ => vec![],
            }
        }
        "single" | "multiple" => {
            let want: HashSet<char> = a.chars().collect();
            let mut acts = Vec::new();
            for o in &it.opts {
                let on = want.contains(&o.letter);
                let now = o.checked.unwrap_or(false);
                if on != now && (on || it.q.qtype == "multiple") {
                    acts.push(click(o));
                }
            }
            acts
        }
        _ => {
            let parts = crate::matching::split_blanks(a, it.blanks.len());
            it.blanks
                .iter()
                .zip(parts)
                .filter(|((_, now), want)| !want.is_empty() && now.as_deref() != Some(want.as_str()))
                .map(|((node, _), text)| Action::SetText { node: node.clone(), text })
                .collect()
        }
    }
}

/// How many times the page is read for the answers just filled, 400 ms apart, before one counts as not filled.
const FILLED_READS: usize = 12;

/// After filling: does the page now show the answer? (Unknown states count as filled.)
fn filled(it: &Item, again: &Page) -> bool {
    let Some(now) = again.items.iter().find(|i| i.q.title == it.q.title) else {
        return false;
    };
    let mut probe = it.clone();
    probe.opts = now.opts.clone();
    probe.blanks = now.blanks.clone();
    let left = fill_actions(&probe);
    // Text boxes that do not report their value cannot be checked.
    left.iter().all(|a| match a {
        Action::SetText { node, .. } => now.blanks.iter().any(|(n, v)| n == node && v.is_none()),
        _ => false,
    })
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub auto_fill: bool,
    pub auto_submit: bool,
    pub delay: f64,
}

fn on(ini: &crate::config::Ini, key: &str, default: &str) -> bool {
    ini.get_or("screen", key, default).trim().eq_ignore_ascii_case("true")
}

/// `[screen] enabled`: the hotkey / floating button only exist when it is on.
pub fn enabled(ini: &crate::config::Ini) -> bool {
    on(ini, "enabled", "false")
}

/// `[screen] hotkey` (desktop).
pub fn hotkey(ini: &crate::config::Ini) -> String {
    ini.get_or("screen", "hotkey", "Ctrl+Alt+Q").trim().to_string()
}

impl Options {
    pub fn from_ini(ini: &crate::config::Ini) -> Self {
        let auto_fill = on(ini, "auto_fill", "true");
        Options {
            auto_fill,
            auto_submit: auto_fill && on(ini, "auto_submit", "true"),
            delay: ini.get_f64("tiku", "delay", 0.0),
        }
    }
}

#[derive(Debug, Default, Serialize)]
pub struct Summary {
    pub total: usize,
    pub found: usize,
    pub filled: usize,
    pub failed: usize,
    pub submitted: bool,
    pub message: String,
}

/// Shown before 屏幕读题 is turned on (desktop dialog, phone dialog).
pub const ENABLE_WARNING: &str = "屏幕读题会读取你当前打开的题目页面，交给你设置的题库或 AI 作答，并按设置自动填写、自动交卷。只在你按快捷键或点读题按钮时读取一次，不会在后台读取。\n\n在考试中使用可能违反学校的考试纪律或学术诚信规定，可能导致成绩作废或受到处分，后果由你自行承担。设置了防截屏或在考试专用环境里的页面不会读取。";

pub const VISION_PROMPT: &str = "这是一张网页截图，上面有题目。请找出所有题目，只输出 JSON 数组，不要任何说明：\n\
[{\"type\":\"single|multiple|judgement|completion|shortanswer\",\"title\":\"题干\",\"options\":[{\"letter\":\"A\",\"text\":\"选项文字\",\"box\":[x0,y0,x1,y1]}],\"blanks\":[[x0,y0,x1,y1]]}]\n\
box 是该选项可点击位置在图中的坐标，按 0 到 1000 的比例（左上角 0,0，右下角 1000,1000）。没有题目时输出 []。";

/// Screenshot fallback: the AI reads the picture; clicks go to screen points.
pub fn parse_vision(reply: &str, area: [f64; 4]) -> Vec<Item> {
    let body = reply
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();
    let start = body.find('[').unwrap_or(0);
    let end = body.rfind(']').map(|e| e + 1).unwrap_or(body.len());
    let Ok(Value::Array(qs)) = serde_json::from_str::<Value>(body.get(start..end).unwrap_or("")) else {
        return vec![];
    };
    let point = |b: &Value| -> Option<(f64, f64)> {
        let v: Vec<f64> = b.as_array()?.iter().filter_map(Value::as_f64).collect();
        (v.len() == 4).then(|| {
            (
                area[0] + (v[0] + v[2]) / 2000.0 * area[2],
                area[1] + (v[1] + v[3]) / 2000.0 * area[3],
            )
        })
    };
    let mut items = Vec::new();
    for q in qs {
        let title = clean(q["title"].as_str().unwrap_or(""));
        let qt = match q["type"].as_str().unwrap_or("") {
            t @ ("single" | "multiple" | "judgement" | "completion") => t,
            _ => "shortanswer",
        };
        let mut it = Item {
            q: Question {
                title,
                qtype: qt.into(),
                ..Default::default()
            },
            ..Default::default()
        };
        for (i, o) in q["options"].as_array().into_iter().flatten().enumerate() {
            let letter = o["letter"]
                .as_str()
                .and_then(|s| s.chars().next())
                .unwrap_or((b'A' + i as u8) as char);
            it.opts.push(Opt {
                letter,
                text: clean(o["text"].as_str().unwrap_or("")),
                node: String::new(),
                at: point(&o["box"]),
                checked: None,
            });
        }
        if it.q.title.is_empty() || (it.opts.is_empty() && qt != "completion" && qt != "shortanswer") {
            continue;
        }
        it.q.type_code = type_code(qt).into();
        it.q.options = it
            .opts
            .iter()
            .map(|o| format!("{}. {}", o.letter, o.text))
            .collect::<Vec<_>>()
            .join("\n");
        it.q.id = (items.len() + 1).to_string();
        items.push(it);
    }
    items
}

fn view(items: &[Item]) -> Value {
    json!(items
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let answer = match (it.q.qtype.as_str(), it.answer.as_deref()) {
                ("judgement", Some("true")) => "对".to_string(),
                ("judgement", Some("false")) => "错".to_string(),
                ("single" | "multiple", Some(a)) => it
                    .opts
                    .iter()
                    .filter(|o| a.contains(o.letter))
                    .map(|o| format!("{} {}", o.letter, o.text))
                    .collect::<Vec<_>>()
                    .join("；"),
                (_, Some(a)) => BLANKS_SPLIT.split(a.trim()).collect::<Vec<_>>().join("；"),
                _ => String::new(),
            };
            json!({"no": i + 1, "title": it.q.title.chars().take(80).collect::<String>(), "type": it.q.qtype,
                   "answer": answer, "source": it.source, "state": it.state})
        })
        .collect::<Vec<_>>())
}

/// Read, answer, fill and (when allowed) submit what is on the screen. `report` gets
/// `{"phase", "message", "items", "found", "total"}` at every step, for the panel.
pub fn run(screen: &mut dyn Screen, tiku: &Tiku, opts: Options, report: &mut dyn FnMut(Value)) -> Result<Summary, String> {
    telemetry::count("task.screen.read");
    let mut all: Vec<Item> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut last = Page::default();
    let mut by_points = false;
    for _page in 0..200 {
        report(json!({"phase": "reading", "message": "正在读取页面…", "items": view(&all)}));
        let snap = screen.snapshot()?;
        if snap.secure {
            return Err("这个页面不允许读取（页面设置了防截屏或在考试专用环境里）".into());
        }
        let mut page = parse(&snap);
        // A browser builds the page's accessibility tree only after the first reader asks, and
        // fills it in over a second or two: look again before falling back to a screenshot.
        if page.items.is_empty() && all.is_empty() {
            for _ in 0..4 {
                screen.pause(700);
                let again = screen.snapshot()?;
                if again.secure {
                    return Err("这个页面不允许读取（页面设置了防截屏或在考试专用环境里）".into());
                }
                page = parse(&again);
                if !page.items.is_empty() {
                    break;
                }
            }
        }
        if page.items.is_empty() && all.is_empty() {
            if let Some(img) = screen.screenshot() {
                report(json!({"phase": "reading", "message": "页面里读不到题目文字，正在让 AI 看截图…", "items": []}));
                match tiku.look(VISION_PROMPT, &img) {
                    None => return Err("页面里读不到题目文字。要让 AI 看截图识题，请在 设置 → 答题来源 里使用 AI".into()),
                    Some(Err(e)) => return Err(format!("AI 看截图失败：{e}")),
                    Some(Ok(reply)) => {
                        page.items = parse_vision(&reply, snap.area);
                        by_points = true;
                    }
                }
            }
        }
        let fresh: Vec<Item> = page.items.iter().filter(|i| !seen.contains(&i.q.title)).cloned().collect();
        if fresh.is_empty() {
            if all.is_empty() {
                return Err("没有在页面上找到题目。请先打开题目页面，再读题".into());
            }
            last = page;
            break;
        }
        let mut fresh = fresh;
        report(json!({"phase": "answering", "message": format!("找到 {} 道题，正在查答案…", fresh.len()), "items": view(&fresh)}));
        answer(tiku, &mut fresh, opts.delay);
        if opts.auto_fill {
            for it in fresh.iter_mut().filter(|i| i.answer.is_some()) {
                let acts = fill_actions(it);
                let mut ok = true;
                for a in &acts {
                    if let Err(e) = screen.act(a) {
                        warn!("屏幕读题：第 {} 题填写失败：{}", it.q.id, e);
                        ok = false;
                        break;
                    }
                    screen.pause(150);
                }
                it.state = if !ok {
                    State::Failed
                } else if by_points {
                    State::Unconfirmed
                } else {
                    State::Read
                };
            }
            if !by_points {
                // The page's accessibility tree catches up a moment after a click, on a slow computer
                // some seconds: look again before calling an answer not filled. It is not filled a
                // second time: a click that shows late would be undone.
                let mut again = Page::default();
                for _ in 0..FILLED_READS {
                    screen.pause(400);
                    again = parse(&screen.snapshot()?);
                    let all_in = fresh
                        .iter()
                        .filter(|i| i.answer.is_some() && i.state == State::Read)
                        .all(|i| filled(i, &again));
                    if all_in {
                        break;
                    }
                }
                for it in fresh.iter_mut().filter(|i| i.answer.is_some() && i.state == State::Read) {
                    it.state = if filled(it, &again) { State::Filled } else { State::Failed };
                    if it.state == State::Failed {
                        warn!("屏幕读题：第 {} 题填写后页面上没有显示出来", it.q.id);
                    }
                }
                last = again;
            } else {
                last = page;
            }
        } else {
            last = page;
        }
        for it in &fresh {
            seen.insert(it.q.title.clone());
        }
        all.extend(fresh);
        report(json!({"phase": "filled", "message": "", "items": view(&all)}));
        match last.next.clone() {
            Some(next) if opts.auto_fill && !by_points => {
                let before: Vec<String> = last.items.iter().map(|i| i.q.title.clone()).collect();
                screen.act(&Action::Click { node: next })?;
                // wait for the next question to be on the page
                for _ in 0..10 {
                    screen.pause(500);
                    let now = parse(&screen.snapshot()?);
                    if now.items.iter().map(|i| &i.q.title).ne(before.iter()) {
                        break;
                    }
                }
            }
            _ => break,
        }
    }
    let total = all.len();
    let found = all.iter().filter(|i| i.answer.is_some()).count();
    let filled_n = all.iter().filter(|i| i.state == State::Filled).count();
    let failed = all.iter().filter(|i| i.state == State::Failed).count();
    let unconfirmed = all.iter().filter(|i| i.state == State::Unconfirmed).count();
    telemetry::count_n("task.screen.filled", filled_n as i64);
    telemetry::count_n("task.screen.failed", failed as i64);
    let mut sum = Summary {
        total,
        found,
        filled: filled_n,
        failed,
        ..Default::default()
    };
    let enough = total > 0 && found as f64 >= tiku.cover_rate * total as f64 - 1e-9;
    let why_not = if !opts.auto_fill {
        Some("已显示答案（没有打开自动填写）".to_string())
    } else if !opts.auto_submit {
        Some(format!("已填写 {filled_n} 题，请检查后自己交卷"))
    } else if failed > 0 {
        Some(format!("有 {failed} 题没填上，请补完后自己交卷"))
    } else if unconfirmed > 0 {
        Some("答案是按截图位置点的，没法确认都点对了，请检查后自己交卷".to_string())
    } else if !enough {
        Some(format!(
            "只有 {found}/{total} 题查到答案，低于 {:.0}%，没有交卷。请补完后自己交卷",
            tiku.cover_rate * 100.0
        ))
    } else if last.submit.is_none() {
        Some("已填写完，没找到交卷按钮，请自己交卷".to_string())
    } else {
        None
    };
    if let Some(msg) = why_not {
        sum.message = msg;
        report(json!({"phase": "not_submitted", "message": sum.message, "items": view(&all), "found": found, "total": total}));
        return Ok(sum);
    }
    let submit = last.submit.clone().unwrap_or_default();
    screen.act(&Action::Click { node: submit.clone() })?;
    // The page (and its accessibility tree) takes a moment: keep looking for the confirm
    // dialog or the 交卷成功 text instead of reading once after a fixed wait.
    let confirm_in = |s: &Snapshot| {
        CONFIRM_WORDS.iter().find_map(|w| {
            s.nodes
                .iter()
                .find(|n| {
                    matches!(n.role.as_str(), "button" | "link") && n.id != submit && clean(&n.text) == *w && n.enabled != Some(false)
                })
                .map(|n| n.id.clone())
        })
    };
    let mut after = Snapshot::default();
    let mut confirm = None;
    for _ in 0..12 {
        screen.pause(500);
        after = screen.snapshot()?;
        confirm = confirm_in(&after);
        if parse(&after).done || confirm.is_some() {
            break;
        }
    }
    if let (false, Some(c)) = (parse(&after).done, confirm) {
        screen.act(&Action::Click { node: c })?;
        for _ in 0..16 {
            screen.pause(500);
            after = screen.snapshot()?;
            if parse(&after).done {
                break;
            }
        }
    }
    sum.submitted = parse(&after).done;
    sum.message = if sum.submitted {
        telemetry::count("task.screen.submitted");
        format!("已交卷：{total} 题，查到答案 {found} 题")
    } else {
        "已点交卷，但没看到交卷成功的提示，请看一下页面".into()
    };
    report(
        json!({"phase": if sum.submitted { "submitted" } else { "not_submitted" }, "message": sum.message,
                  "items": view(&all), "found": found, "total": total}),
    );
    Ok(sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(id: &str, role: &str, text: &str) -> Node {
        Node {
            id: id.into(),
            role: role.into(),
            text: text.into(),
            ..Default::default()
        }
    }
    fn radio(id: &str, text: &str, checked: bool) -> Node {
        Node {
            checked: Some(checked),
            ..n(id, "radio", text)
        }
    }
    fn check(id: &str, text: &str, checked: bool) -> Node {
        Node {
            checked: Some(checked),
            ..n(id, "checkbox", text)
        }
    }
    fn edit(id: &str) -> Node {
        Node {
            value: Some(String::new()),
            ..n(id, "edit", "")
        }
    }

    /// An exam page as Edge's UI Automation reads it (fictional questions).
    fn exam() -> Snapshot {
        Snapshot {
            nodes: vec![
                n("h", "text", "一. 单选题（共2题，20分）"),
                n("t1", "text", "1. (单选题, 10分) 水的化学式是"),
                radio("o1a", "A H2O选择", false),
                n("o1a_t", "text", "H2O"),
                radio("o1b", "B CO2选择", false),
                n("t2", "text", "2. (单选题, 10分)"),
                n("t2b", "text", "地球绕太阳一周约需"),
                radio("o2a", "A 一天", false),
                radio("o2b", "B 一年", false),
                n("h2", "text", "二. 多选题（共1题）"),
                n("t3", "text", "3. (多选题) 下列属于哺乳动物的是"),
                check("o3a", "A 鲸", false),
                check("o3b", "B 鲨鱼", true),
                check("o3c", "C 蝙蝠", false),
                n("t4", "text", "4. (判断题) 月球是恒星。"),
                radio("o4a", "对", false),
                radio("o4b", "错", false),
                n("t5", "text", "5. (填空题) 中国的首都是____，最大的城市是____。"),
                edit("e5a"),
                edit("e5b"),
                n("sub", "button", "交卷"),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn an_exam_page_splits_into_questions() {
        let p = parse(&exam());
        let t: Vec<(&str, &str)> = p.items.iter().map(|i| (i.q.qtype.as_str(), i.q.title.as_str())).collect();
        assert_eq!(
            t,
            vec![
                ("single", "水的化学式是"),
                ("single", "地球绕太阳一周约需"),
                ("multiple", "下列属于哺乳动物的是"),
                ("judgement", "月球是恒星。"),
                ("completion", "中国的首都是____,最大的城市是____。"),
            ]
        );
        assert_eq!(p.items[0].q.options, "A. H2O\nB. CO2");
        assert_eq!(p.items[2].opts[1].checked, Some(true));
        assert_eq!(p.items[4].blanks.len(), 2);
        assert_eq!(p.submit.as_deref(), Some("sub"));
        assert!(p.next.is_none() && !p.done);
    }

    #[test]
    fn text_options_and_unnumbered_class_exercises() {
        // 随堂练习 in the app: a 【单选题】 tag, options as plain text lines that are clicked.
        let s = Snapshot {
            nodes: vec![
                n("x", "text", "【单选题】光在真空中的速度约为"),
                n("a", "text", "A"),
                n("at", "text", "3×10^8 m/s"),
                n("b", "text", "B. 340 m/s"),
                n("go", "button", "提交"),
            ],
            ..Default::default()
        };
        let p = parse(&s);
        assert_eq!(p.items.len(), 1);
        let it = &p.items[0];
        assert_eq!(it.q.options, "A. 3×10^8 m/s\nB. 340 m/s");
        assert_eq!(it.opts[0].node, "a");
        assert_eq!(it.opts[1].node, "b");
    }

    fn with_answers(p: &mut Page, answers: &[Option<&str>]) {
        for (it, a) in p.items.iter_mut().zip(answers) {
            it.answer = a.map(String::from);
        }
    }

    #[test]
    fn filling_only_changes_what_differs() {
        let mut p = parse(&exam());
        with_answers(&mut p, &[Some("A"), Some("B"), Some("AC"), Some("false"), Some("北京#上海")]);
        let acts: Vec<Vec<Action>> = p.items.iter().map(fill_actions).collect();
        let c = |id: &str| Action::Click { node: id.into() };
        assert_eq!(acts[0], vec![c("o1a")]);
        assert_eq!(acts[1], vec![c("o2b")]);
        // B was ticked by the user and is wrong: untick it.
        assert_eq!(acts[2], vec![c("o3a"), c("o3b"), c("o3c")]);
        assert_eq!(acts[3], vec![c("o4b")]);
        assert_eq!(
            acts[4],
            vec![
                Action::SetText {
                    node: "e5a".into(),
                    text: "北京".into()
                },
                Action::SetText {
                    node: "e5b".into(),
                    text: "上海".into()
                }
            ]
        );
        p.items[0].answer = None;
        assert!(fill_actions(&p.items[0]).is_empty(), "no answer, nothing clicked");
    }

    #[test]
    fn the_screenshot_reply_becomes_screen_points() {
        let reply = "```json\n[{\"type\":\"single\",\"title\":\"1+1=\",\"options\":[{\"letter\":\"A\",\"text\":\"2\",\"box\":[100,200,300,240]},{\"letter\":\"B\",\"text\":\"3\",\"box\":[100,260,300,300]}]}]\n```";
        let items = parse_vision(reply, [10.0, 20.0, 1000.0, 500.0]);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].opts[0].at, Some((10.0 + 200.0, 20.0 + 110.0)));
        let mut it = items[0].clone();
        it.answer = Some("A".into());
        assert_eq!(fill_actions(&it), vec![Action::ClickAt { x: 210.0, y: 130.0 }]);
        assert!(parse_vision("没有题目", [0.0; 4]).is_empty());
    }

    /// A fake exam page: clicks and typing change it, 交卷 opens a confirm dialog, 确定 submits.
    struct Fake {
        snap: Snapshot,
        submitted: usize,
        dialog: bool,
        pages: Vec<Snapshot>,
        page: usize,
        log: Vec<Action>,
        /// reads that still see an empty page (the browser building its tree)
        empty_reads: usize,
        /// reads after 交卷 before the confirm dialog is in the tree
        dialog_late: usize,
        /// reads after filling that still show the page as it was (a slow computer)
        shown_late: usize,
    }
    impl Fake {
        fn new(pages: Vec<Snapshot>) -> Self {
            Fake {
                snap: pages[0].clone(),
                submitted: 0,
                dialog: false,
                pages,
                page: 0,
                log: vec![],
                empty_reads: 0,
                dialog_late: 0,
                shown_late: 0,
            }
        }
    }
    impl Screen for Fake {
        fn snapshot(&mut self) -> Result<Snapshot, String> {
            if self.empty_reads > 0 {
                self.empty_reads -= 1;
                return Ok(Snapshot::default());
            }
            if self.shown_late > 0 && !self.log.is_empty() {
                self.shown_late -= 1;
                return Ok(self.pages[self.page].clone());
            }
            let mut s = self.snap.clone();
            if self.dialog {
                if self.dialog_late > 0 {
                    self.dialog_late -= 1;
                } else {
                    s.nodes.push(n("ok", "button", "确定"));
                }
            }
            if self.submitted > 0 {
                s.nodes = vec![n("done", "text", "交卷成功")];
            }
            Ok(s)
        }
        fn act(&mut self, a: &Action) -> Result<(), String> {
            self.log.push(a.clone());
            match a {
                Action::Click { node } if node == "sub" => self.dialog = true,
                Action::Click { node } if node == "ok" => self.submitted += 1,
                Action::Click { node } if node == "nx" => {
                    self.page += 1;
                    self.snap = self.pages[self.page].clone();
                }
                Action::Click { node } => {
                    let multi = self.snap.nodes.iter().any(|x| x.id == *node && x.role == "checkbox");
                    let group = node.chars().take(2).collect::<String>();
                    for x in &mut self.snap.nodes {
                        if x.id == *node {
                            x.checked = Some(!(multi && x.checked == Some(true)));
                        } else if !multi && x.role == "radio" && x.id.starts_with(&group) {
                            x.checked = Some(false);
                        }
                    }
                }
                Action::SetText { node, text } => {
                    for x in &mut self.snap.nodes {
                        if x.id == *node {
                            x.value = Some(text.clone());
                        }
                    }
                }
                Action::ClickAt { .. } => {}
            }
            Ok(())
        }
        fn pause(&mut self, _ms: u64) {}
    }

    /// cache.json is in the data directory: a fresh one per test, under the global test lock.
    struct DataDir {
        _g: parking_lot::MutexGuard<'static, ()>,
        _dir: tempfile::TempDir,
    }

    fn data_dir() -> DataDir {
        let g = crate::testsrv::lock();
        let dir = tempfile::tempdir().unwrap();
        crate::paths::set_data_dir(dir.path());
        DataDir { _g: g, _dir: dir }
    }

    /// Answers by title, like a 题库 would.
    fn tiku(srv: &crate::testsrv::Server) -> Tiku {
        let ini = crate::config::Ini::parse(&format!(
            "[tiku]\nprovider = TikuAdapter\nurl = {}/adapter-service/search\ncover_rate = 0.8\nsubmit = true\n",
            srv.origin
        ));
        Tiku::from_config(&ini)
    }

    fn adapter(known: &'static [(&'static str, &'static str)]) -> crate::testsrv::Server {
        crate::testsrv::Server::start(move |req| {
            let body: Value = serde_json::from_slice(&req.body).unwrap_or_default();
            let q = body["question"].as_str().unwrap_or("").to_string();
            let best: Vec<&str> = match known.iter().find(|(t, _)| q.contains(t)) {
                Some((_, a)) => a.split('#').collect(),
                None => vec![],
            };
            crate::testsrv::Reply::json(&json!({"answer": {"bestAnswer": best}}))
        })
    }

    const ALL: &[(&str, &str)] = &[
        ("水的化学式", "H2O"),
        ("地球绕太阳", "一年"),
        ("哺乳动物", "鲸#蝙蝠"),
        ("月球是恒星", "错"),
        ("中国的首都", "北京#上海"),
    ];

    #[test]
    fn fills_everything_and_submits_once() {
        let _d = data_dir();
        let srv = adapter(ALL);
        let t = tiku(&srv);
        let mut fake = Fake::new(vec![exam()]);
        let mut phases = vec![];
        let sum = run(
            &mut fake,
            &t,
            Options {
                auto_fill: true,
                auto_submit: true,
                delay: 0.0,
            },
            &mut |v| phases.push(v["phase"].as_str().unwrap_or("").to_string()),
        )
        .unwrap();
        assert_eq!((sum.total, sum.found, sum.filled, sum.failed), (5, 5, 5, 0), "{sum:?}");
        assert!(sum.submitted, "{sum:?}");
        assert_eq!(fake.submitted, 1);
        assert_eq!(phases.last().map(String::as_str), Some("submitted"));
    }

    #[test]
    fn a_page_still_building_its_tree_is_read_again() {
        // the page right after the hotkey, and the confirm dialog after 交卷
        let _d = data_dir();
        let srv = adapter(ALL);
        let t = tiku(&srv);
        let mut fake = Fake::new(vec![exam()]);
        fake.empty_reads = 2;
        fake.dialog_late = 3;
        let sum = run(
            &mut fake,
            &t,
            Options {
                auto_fill: true,
                auto_submit: true,
                delay: 0.0,
            },
            &mut |_| {},
        )
        .unwrap();
        assert_eq!((sum.total, sum.filled), (5, 5), "{sum:?}");
        assert!(sum.submitted, "{sum:?}");
        assert_eq!(fake.submitted, 1);
    }

    #[test]
    fn answers_that_show_late_are_waited_for_and_not_filled_twice() {
        let _d = data_dir();
        let srv = adapter(ALL);
        let t = tiku(&srv);
        let opts = Options {
            auto_fill: true,
            auto_submit: true,
            delay: 0.0,
        };
        let mut fake = Fake::new(vec![exam()]);
        fake.shown_late = 8;
        let sum = run(&mut fake, &t, opts, &mut |_| {}).unwrap();
        assert_eq!((sum.filled, sum.failed), (5, 0), "{sum:?}");
        assert!(sum.submitted, "{sum:?}");
        let once = fake.log.len();

        // never shown: said so, and not submitted
        let mut fake = Fake::new(vec![exam()]);
        fake.shown_late = usize::MAX;
        let sum = run(&mut fake, &t, opts, &mut |_| {}).unwrap();
        assert!(sum.failed > 0 && !sum.submitted, "{sum:?}");
        assert_eq!(fake.submitted, 0);
        assert!(fake.log.len() < once, "filled a second time: {:?}", fake.log);
    }

    #[test]
    fn not_enough_answers_fills_but_does_not_submit() {
        let _d = data_dir();
        let srv = adapter(&[("水的化学式", "H2O"), ("地球绕太阳", "一年")]);
        let t = tiku(&srv);
        let mut fake = Fake::new(vec![exam()]);
        let sum = run(
            &mut fake,
            &t,
            Options {
                auto_fill: true,
                auto_submit: true,
                delay: 0.0,
            },
            &mut |_| {},
        )
        .unwrap();
        assert_eq!((sum.found, sum.filled), (2, 2));
        assert!(!sum.submitted);
        assert!(!fake.log.contains(&Action::Click { node: "sub".into() }), "never touched 交卷");
        assert!(sum.message.contains("2/5"), "{}", sum.message);
    }

    #[test]
    fn submit_off_or_fill_off_never_submits() {
        let _d = data_dir();
        let srv = adapter(ALL);
        let t = tiku(&srv);
        for (fill, submit) in [(true, false), (false, true)] {
            let mut fake = Fake::new(vec![exam()]);
            let sum = run(
                &mut fake,
                &t,
                Options {
                    auto_fill: fill,
                    auto_submit: submit,
                    delay: 0.0,
                },
                &mut |_| {},
            )
            .unwrap();
            assert!(!sum.submitted && fake.submitted == 0);
            if !fill {
                assert!(fake.log.is_empty(), "showing answers only touches nothing");
            }
        }
    }

    #[test]
    fn one_question_per_page_goes_to_the_last_page_then_submits() {
        let _d = data_dir();
        let srv = adapter(ALL);
        let t = tiku(&srv);
        let p1 = Snapshot {
            nodes: vec![
                n("t1", "text", "1. (单选题) 水的化学式是"),
                radio("p1a", "A H2O", false),
                radio("p1b", "B CO2", false),
                n("nx", "button", "下一题"),
                n("sub", "button", "交卷"),
            ],
            ..Default::default()
        };
        let p2 = Snapshot {
            nodes: vec![
                n("t2", "text", "2. (判断题) 月球是恒星。"),
                radio("p2a", "对", false),
                radio("p2b", "错", false),
                n("sub", "button", "交卷"),
            ],
            ..Default::default()
        };
        let mut fake = Fake::new(vec![p1, p2]);
        let sum = run(
            &mut fake,
            &t,
            Options {
                auto_fill: true,
                auto_submit: true,
                delay: 0.0,
            },
            &mut |_| {},
        )
        .unwrap();
        assert_eq!((sum.total, sum.filled), (2, 2), "{sum:?}");
        assert!(sum.submitted);
        let sub_at = fake.log.iter().position(|a| *a == Action::Click { node: "sub".into() }).unwrap();
        let next_at = fake.log.iter().position(|a| *a == Action::Click { node: "nx".into() }).unwrap();
        assert!(next_at < sub_at && fake.log.contains(&Action::Click { node: "p2b".into() }));
    }

    #[test]
    fn a_page_that_refuses_reading_is_left_alone() {
        let _d = data_dir();
        let srv = adapter(ALL);
        let t = tiku(&srv);
        let mut fake = Fake::new(vec![Snapshot {
            secure: true,
            ..Default::default()
        }]);
        let e = run(
            &mut fake,
            &t,
            Options {
                auto_fill: true,
                auto_submit: true,
                delay: 0.0,
            },
            &mut |_| {},
        )
        .unwrap_err();
        assert!(e.contains("不允许读取"));
        assert!(fake.log.is_empty());
    }
}
