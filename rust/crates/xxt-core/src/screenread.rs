//! 屏幕读题 (1.2.0): read the questions on the page the user has open (an ongoing 随堂练习, a
//! 课堂活动, an exam), answer them with the configured answer sources (`answer::Tiku`, so the
//! 题库 / AI / 答题模式 / 多 AI 审题 settings all apply), fill them in, turn to the next page, and submit.
//!
//! The platforms only provide a [`Screen`]: the page as an accessibility snapshot (Windows UI
//! Automation, Linux AT-SPI, Android AccessibilityService), its words from a picture where the
//! system can recognise text, and a way to act on both. Everything else is here so all behave the same.
//!
//! How a page is read ([`look`]), the fast and sure ways first:
//! 1. the elements of the page, split by [`parse`]: tens of milliseconds, and what was filled can be
//!    read back;
//! 2. elements that [`parse`] cannot split: the AI only says which one is what ([`SORT_PROMPT`]);
//! 3. no elements: the words of a picture of the window, clicked at their place;
//! 4. nothing legible: the AI looks at the picture (many seconds).
//!
//! Limits (CLAUDE.md, 屏幕读题):
//! - Reads once when the user asks (hotkey, tray, floating button); never watches in the background.
//! - Nothing here works around proctoring or anti-cheating measures: a page that refuses to be read
//!   (`Snapshot::secure`, FLAG_SECURE, a lockdown browser) is reported as such and left alone.
//! - Submits only when every filled answer was read back as filled, nothing failed, and enough
//!   questions have an answer (`Tiku::cover_rate`, the same gate as chapter tests); otherwise it
//!   fills what it has and asks the user to finish and submit.

use crate::answer::{Answer, Tiku};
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
    /// Empty for words read from a picture: they are clicked at their place.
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
    /// The program is still putting its page together for the reader (a browser does so only when
    /// first asked): worth waiting for.
    pub building: bool,
}

impl Snapshot {
    /// How much is on the page, to notice that it changed.
    pub fn outline_size(&self) -> usize {
        self.nodes.iter().map(|n| n.text.len() + 1).sum()
    }
    pub fn from_json(text: &str) -> Result<Self, String> {
        serde_json::from_str(text).map_err(|e| format!("页面内容读不懂：{e}"))
    }

    /// What it holds, without a word of the page (gui.log).
    pub fn outline(&self) -> String {
        let count = |r: &str| self.nodes.iter().filter(|n| n.role == r).count();
        format!(
            "{} 个元素（文字 {}，单选 {}，多选 {}，输入框 {}，按钮 {}，链接 {}）",
            self.nodes.len(),
            count("text"),
            count("radio"),
            count("checkbox"),
            count("edit"),
            count("button"),
            count("link")
        )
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
    /// Words of a picture: a point on the screen.
    ClickAt {
        x: f64,
        y: f64,
    },
    /// A field seen in a picture: put the cursor there and replace what it holds.
    TypeAt {
        x: f64,
        y: f64,
        text: String,
    },
}

/// What the platform gives the reader.
pub trait Screen {
    fn snapshot(&mut self) -> Result<Snapshot, String>;
    fn act(&mut self, action: &Action) -> Result<(), String>;
    /// How long a page that is still being put together is waited for, in ms.
    fn patience(&self) -> u64 {
        1500
    }
    /// The words of a picture of the same window, recognised on this device, and the empty fields
    /// seen in it (nodes without an id). None: the platform cannot.
    fn words(&mut self) -> Option<Snapshot> {
        None
    }
    /// The same area as a picture (`data:image/png;base64,…`), when the platform can take one.
    fn screenshot(&mut self) -> Option<String> {
        None
    }
    /// Where an element is now, scrolled into view when it was outside. None: not known.
    fn place(&mut self, _node: &str) -> Option<[f64; 4]> {
        None
    }
    /// The colours of these areas now, a small grid of RGB cells for each: whether a click changed
    /// something, where the page does not say what is ticked. None: the platform cannot.
    fn tint(&mut self, _areas: &[[f64; 4]]) -> Option<Vec<Vec<u8>>> {
        None
    }
    fn pause(&mut self, ms: u64) {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}

/// What is clicked or written into: an element, or a point for the words of a picture.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spot {
    pub node: String,
    pub at: Option<(f64, f64)>,
}

impl Spot {
    fn of(n: &Node) -> Self {
        let [x, y, w, h] = n.rect;
        Spot {
            node: n.id.clone(),
            at: (w > 0.0 && h > 0.0).then_some((x + w / 2.0, y + h / 2.0)),
        }
    }
    fn click(&self) -> Action {
        match self.at {
            Some((x, y)) if self.node.is_empty() => Action::ClickAt { x, y },
            _ => Action::Click { node: self.node.clone() },
        }
    }
    fn write(&self, text: String) -> Action {
        match self.at {
            Some((x, y)) if self.node.is_empty() => Action::TypeAt { x, y, text },
            _ => Action::SetText {
                node: self.node.clone(),
                text,
            },
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Opt {
    pub letter: char,
    pub text: String,
    pub spot: Spot,
    /// None: the page does not say.
    pub checked: Option<bool>,
    /// Around its letter and words.
    pub rect: [f64; 4],
}

#[derive(Debug, Clone, Default)]
pub struct Blank {
    pub spot: Spot,
    pub value: Option<String>,
    pub rect: [f64; 4],
}

impl Blank {
    fn of(n: &Node) -> Self {
        Blank {
            spot: Spot::of(n),
            value: n.value.clone(),
            rect: n.rect,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Item {
    pub q: Question,
    pub opts: Vec<Opt>,
    /// Text inputs, in order (填空 blanks, or the one 简答 box).
    pub blanks: Vec<Blank>,
    /// Where its words are.
    pub rect: [f64; 4],
    pub answer: Option<String>,
    pub source: String,
    pub state: State,
}

impl Item {
    /// Tells it from the others: many questions share their words (“下列说法正确的是”).
    fn key(&self) -> String {
        format!("{}\n{}", self.q.title, self.q.options)
    }
    /// There are more blanks than answers for them.
    fn partial(&self) -> bool {
        let answer = self.answer.as_deref().filter(|_| self.opts.is_empty() && self.blanks.len() > 1);
        answer.is_some_and(|a| matching::split_blanks(a, self.blanks.len()).iter().any(|p| p.trim().is_empty()))
    }
    /// A choice whose ticks the page does not report.
    fn silent(&self) -> bool {
        !self.opts.is_empty() && self.opts.iter().all(|o| o.checked.is_none())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    #[default]
    Read,
    /// No answer, or no confident one: left for the user.
    Unsure,
    Filled,
    /// Clicked or typed, but it could not be read back.
    Unconfirmed,
    Failed,
}

#[derive(Debug, Clone, Default)]
pub struct Page {
    pub items: Vec<Item>,
    pub submit: Option<Spot>,
    pub next: Option<Spot>,
    pub done: bool,
    /// The number of its first question.
    pub first: Option<u32>,
    /// “8/8”: it says itself that it is the last page.
    pub at_end: bool,
}

impl Page {
    fn keys(&self) -> Vec<String> {
        self.items.iter().map(Item::key).collect()
    }
    /// The same questions with as many options and blanks: the page has stopped growing.
    fn shape(&self) -> Vec<(String, usize, usize)> {
        self.items.iter().map(|i| (i.key(), i.opts.len(), i.blanks.len())).collect()
    }
}

// ------------------------------------------------------------------ splitting a page into questions

const TYPES: &str = "单选题|多选题|判断题|填空题|简答题|名词解释|论述题|计算题|问答题|单项选择题|多项选择题|不定项选择题|选择题";

static HEADER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"^(?:(?:第\s*)?(\d{{1,3}})\s*(?:题\s*[\.、．:：]?|[\.、．])\s*)?(?:[\(（【\[]\s*({TYPES})[^\)）】\]]*[\)）】\]]\s*)?(.*)$"
    ))
    .unwrap()
});
static SECTION: Lazy<Regex> = Lazy::new(|| Regex::new(&format!(r"^[一二三四五六七八九十]+\s*[\.、．]\s*({TYPES})")).unwrap());
/// A type on its own line: “单选题”, “多选题（2分）”, “单选题 1/10”.
static TYPE_ALONE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"^[\(（【\[]?\s*({TYPES})\s*[\)）】\]]?\s*(?:[\(（【\[][^\)）】\]]*[\)）】\]]|\d+\s*/\s*\d+)?$"
    ))
    .unwrap()
});
/// A question's number on its own: “1.”, “1、”, “第1题”, “1”.
static NUMBER_ALONE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^(?:第\s*\d{1,3}\s*题|\d{1,3}\s*[\.、．]?)$").unwrap());
/// “3/20”, on its own or behind the type.
static PROGRESS: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?:^|题\s*|第\s*)[\(]?(\d{1,3})\s*/\s*(\d{1,3})\s*题?[\)]?$").unwrap());
static SCORE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[\(（【\[]\s*(?:本题)?\s*\d+(?:\.\d+)?\s*分\s*[\)）】\]]\s*").unwrap());
static BLANK_LABEL: Lazy<Regex> = Lazy::new(|| Regex::new(r"^第\s*[一二三四五六七八九十\d]+\s*空\s*[:：]?$").unwrap());
static OPTION: Lazy<Regex> = Lazy::new(|| Regex::new(r"^([A-H])(?:\s*[\.、．:：]\s*|\s+)(.+)$").unwrap());
/// “A徽班进京”: only an option when the next letters follow the same way.
static OPTION_GLUED: Lazy<Regex> = Lazy::new(|| Regex::new(r"^([A-H])([^\sA-Za-z\.、．:：].*)$").unwrap());
static LETTER_ONLY: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[\(（]?([A-H])\s*[\.、．:：\)）]?$").unwrap());
static BLANKS_SPLIT: Lazy<Regex> = Lazy::new(|| Regex::new(r"\s*(?:#|\n|；|;|\|)\s*").unwrap());

const TRUE_WORDS: &[&str] = &["对", "正确", "√", "✓", "✔", "是", "T", "true", "True", "TRUE"];
const FALSE_WORDS: &[&str] = &["错", "错误", "×", "✗", "✘", "否", "F", "false", "False", "FALSE"];
const SUBMIT_WORDS: &[&str] = &["交卷", "提交", "提交作业", "提交答案", "提交试卷", "我要交卷"];
const NEXT_WORDS: &[&str] = &["下一题", "下一页", "下一道", "下一道题", "保存并下一题", "提交并下一题"];
const CONFIRM_WORDS: &[&str] = &["确认提交", "确认交卷", "确定提交", "确定", "确认"];
const DONE_WORDS: &[&str] = &["提交成功", "交卷成功", "已提交", "已交卷", "作答完成"];

fn qtype(tag: &str) -> &'static str {
    match tag {
        "单选题" | "单项选择题" | "选择题" => "single",
        "多选题" | "多项选择题" | "不定项选择题" => "multiple",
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
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A control's label. 超星's option elements are labelled "A xxx选择".
fn label(text: &str) -> String {
    let t = clean(text);
    match t.strip_suffix("选择").map(str::trim_end) {
        Some(short) if LETTER_ONLY.is_match(short) || OPTION.is_match(short) || OPTION_GLUED.is_match(short) || truthy(short).is_some() => {
            short.to_string()
        }
        _ => t,
    }
}

/// “12. 下列…”: a question's number with its words (“1.5 倍” is not).
fn numbered(t: &str) -> bool {
    HEADER
        .captures(t)
        .is_some_and(|c| c.get(1).is_some() && c[3].chars().next().is_some_and(|x| !x.is_ascii_digit()))
}

/// Words that begin something else than the option or stem before them.
fn begins(t: &str) -> bool {
    numbered(t)
        || SECTION.is_match(t)
        || TYPE_ALONE.is_match(t)
        || HEADER.captures(t).is_some_and(|c| c.get(2).is_some())
        || is_word(t, NEXT_WORDS)
        || is_word(t, SUBMIT_WORDS)
}

/// A button's words without spaces and arrows: “下一题 >”.
fn is_word(t: &str, words: &[&str]) -> bool {
    let t: String = t.chars().filter(|c| c.is_alphanumeric()).collect();
    words.contains(&t.as_str())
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

fn around(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    if a[2] <= 0.0 || a[3] <= 0.0 {
        return b;
    }
    if b[2] <= 0.0 || b[3] <= 0.0 {
        return a;
    }
    let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
    [x, y, (a[0] + a[2]).max(b[0] + b[2]) - x, (a[1] + a[3]).max(b[1] + b[3]) - y]
}

/// `b` goes on where `a` stopped: to its right on the same line, or the next line of the same column.
fn goes_on(a: [f64; 4], b: [f64; 4]) -> bool {
    if a[2] <= 0.0 || b[2] <= 0.0 {
        return false;
    }
    let line = b[3].min(40.0);
    let bottom = a[1] + a[3];
    let same_line = b[1] < bottom - line * 0.5 && b[1] + b[3] > a[1] + line * 0.5 && b[0] >= a[0];
    let next_line = b[1] >= bottom - line * 0.5 && b[1] - bottom < line * 0.7 && (b[0] - a[0]).abs() < line;
    same_line || next_line
}

/// Is there an option with this letter further down, before the next numbered question?
fn letter_ahead(nodes: &[Node], from: usize, letter: char) -> bool {
    for n in nodes.iter().skip(from).take(40) {
        let t = label(&n.text);
        if lettered(&t, letter) {
            return true;
        }
        if begins(&t) {
            return false;
        }
    }
    false
}

/// “A”, “A. …” or “A…”, with this letter.
fn lettered(t: &str, letter: char) -> bool {
    [&*LETTER_ONLY, &*OPTION, &*OPTION_GLUED]
        .iter()
        .any(|re| re.captures(t).is_some_and(|c| c[1].starts_with(letter)))
}

/// Settle an item's type and number and keep it when it is a question that can be answered.
fn finish(it: Option<Item>, items: &mut Vec<Item>) {
    let Some(mut it) = it else { return };
    let two_words = it.opts.len() == 2 && it.opts.iter().all(|o| truthy(&o.text).is_some());
    match it.q.qtype.as_str() {
        "" | "single" if two_words => it.q.qtype = "judgement".into(),
        "" if !it.opts.is_empty() => it.q.qtype = "single".into(),
        "" if it.blanks.len() > 1 => it.q.qtype = "completion".into(),
        "" => it.q.qtype = "shortanswer".into(),
        _ => {}
    }
    it.q.type_code = type_code(&it.q.qtype).into();
    it.q.title = SCORE.replace(&it.q.title, "").trim().to_string();
    it.q.options = it
        .opts
        .iter()
        .map(|o| format!("{}. {}", o.letter, o.text))
        .collect::<Vec<_>>()
        .join("\n");
    it.q.id = (items.len() + 1).to_string();
    if !it.q.title.is_empty() && (!it.opts.is_empty() || !it.blanks.is_empty()) {
        items.push(it);
    }
}

/// Split a snapshot into questions, and find the submit / next buttons.
pub fn parse(s: &Snapshot) -> Page {
    let mut page = split(s);
    if page.items.is_empty() {
        page.items = by_options(&s.nodes);
    }
    page
}

/// [`parse`] by the numbers and types that begin the questions.
fn split(s: &Snapshot) -> Page {
    let mut page = Page::default();
    let mut section = "";
    let mut pending_no = false;
    // a letter whose words come next, with its element
    let mut pending: Option<Opt> = None;
    let mut cur: Option<Item> = None;
    // the same words without a button around them: only when there is no button
    let (mut submit_text, mut next_text) = (None, None);
    for (i, n) in s.nodes.iter().enumerate() {
        let control = matches!(n.role.as_str(), "radio" | "checkbox");
        let t = if control { label(&n.text) } else { clean(&n.text) };
        let enabled = n.enabled != Some(false);
        let pressable = matches!(n.role.as_str(), "button" | "link");
        if control {
            let Some(it) = cur.as_mut() else { continue };
            if n.role == "checkbox" && it.q.qtype.is_empty() {
                it.q.qtype = "multiple".into();
            }
            let next = (b'A' + it.opts.len() as u8) as char;
            let before = pending.take();
            let (letter, text) = match OPTION.captures(&t).or_else(|| OPTION_GLUED.captures(&t)) {
                Some(c) => (c[1].chars().next().unwrap_or(next), c[2].trim().to_string()),
                None => match LETTER_ONLY.captures(&t) {
                    Some(c) => (c[1].chars().next().unwrap_or(next), String::new()),
                    None => (before.as_ref().filter(|_| t.is_empty()).map_or(next, |o| o.letter), t.clone()),
                },
            };
            it.opts.push(Opt {
                letter,
                text,
                spot: Spot::of(n),
                checked: n.checked,
                rect: before.map_or(n.rect, |o| around(o.rect, n.rect)),
            });
            continue;
        }
        if n.role == "edit" {
            if let Some(it) = cur.as_mut() {
                it.blanks.push(Blank::of(n));
            }
            continue;
        }
        if t.is_empty() {
            continue;
        }
        // the words of the option before: a letter on its own, or a control without a label
        if let Some(mut o) = pending.take() {
            if let Some(it) = cur.as_mut() {
                // no words after a letter: the options are pictures
                let next = (o.letter as u8 + 1) as char;
                // the row's letter and then the letter itself: its words are still to come (unless the letter is
                // what the option says)
                let again = LETTER_ONLY.captures(&t).is_some_and(|c| c[1].starts_with(o.letter));
                if again
                    && s.nodes
                        .get(i + 1)
                        .is_some_and(|m| !lettered(&label(&m.text), next) && !begins(&clean(&m.text)))
                {
                    pending = Some(o);
                    continue;
                }
                if !begins(&t) && LETTER_ONLY.captures(&t).is_none_or(|c| !c[1].starts_with(next)) {
                    o.text = t;
                    o.rect = around(o.rect, n.rect);
                    it.opts.push(o);
                    continue;
                }
                it.opts.push(o);
            }
        } else if let Some(o) = cur
            .as_mut()
            .and_then(|it| it.opts.last_mut())
            .filter(|o| o.text.is_empty() && o.checked.is_some() && !begins(&t))
        {
            let mine = OPTION
                .captures(&t)
                .filter(|c| c[1].starts_with(o.letter))
                .map(|c| c[2].trim().to_string());
            if LETTER_ONLY.captures(&t).is_some_and(|c| c[1].starts_with(o.letter)) {
                continue;
            }
            o.text = mine.unwrap_or(t);
            o.rect = around(o.rect, n.rect);
            continue;
        }
        if is_word(&t, SUBMIT_WORDS) || is_word(&t, NEXT_WORDS) {
            let (sure, maybe) = match is_word(&t, NEXT_WORDS) {
                true => (&mut page.next, &mut next_text),
                false => (&mut page.submit, &mut submit_text),
            };
            if enabled {
                *(if pressable { sure } else { maybe }) = Some(Spot::of(n));
            }
            continue;
        }
        if DONE_WORDS.iter().any(|w| t.contains(w)) && t.chars().count() <= 20 {
            page.done = true;
        }
        if let Some(c) = PROGRESS.captures(&t).filter(|_| t.chars().count() <= 12) {
            page.at_end = c[1] == c[2];
            if page.items.is_empty() && cur.is_none() {
                page.first = c[1].parse().ok();
            }
        }
        if let Some(c) = SECTION.captures(&t) {
            finish(cur.take(), &mut page.items);
            section = qtype(&c[1]);
            continue;
        }
        let open = cur.as_ref().is_some_and(|it| it.opts.is_empty() && it.blanks.is_empty());
        if let Some(c) = TYPE_ALONE.captures(&t) {
            // under its stem it only names the type
            if let Some(it) = cur.as_mut().filter(|it| open && !it.q.title.is_empty()) {
                it.q.qtype = qtype(&c[1]).into();
                continue;
            }
            finish(cur.take(), &mut page.items);
            section = qtype(&c[1]);
            cur = Some(Item::default());
            if let Some(it) = cur.as_mut() {
                it.q.qtype = section.into();
            }
            continue;
        }
        if BLANK_LABEL.is_match(&t) || SCORE.replace(&t, "").is_empty() {
            continue;
        }
        if t.starts_with(|c: char| c.is_ascii_digit() || c == '第') && PROGRESS.is_match(&t) {
            continue;
        }
        // a number in the middle of a stem (“小于”, “10”, “的质数”) is part of it
        let in_stem = open && cur.as_ref().is_some_and(|it| !it.q.title.is_empty());
        let first = |page: &mut Page, no: &str| {
            if page.items.is_empty() {
                page.first = no.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok();
            }
        };
        if NUMBER_ALONE.is_match(&t) && !(in_stem && t.chars().all(|c| c.is_ascii_digit())) {
            pending_no = true;
            first(&mut page, &t);
            continue;
        }
        if let Some(c) = HEADER.captures(&t) {
            let tag = c.get(2).map(|m| m.as_str());
            let rest = c[3].trim().to_string();
            let number = if in_stem {
                numbered(&t)
            } else {
                c.get(1).is_some() && !rest.is_empty()
            };
            let starts = tag.is_some() || number || (pending_no && !rest.is_empty() && !open);
            if starts {
                finish(cur.take(), &mut page.items);
                pending_no = false;
                if let Some(no) = c.get(1) {
                    first(&mut page, no.as_str());
                }
                let mut it = Item::default();
                it.q.title = rest;
                it.rect = n.rect;
                it.q.qtype = tag.map(qtype).unwrap_or(section).to_string();
                cur = Some(it);
                continue;
            }
        }
        pending_no = false;
        let Some(it) = cur.as_mut() else { continue };
        // A text option ("A. xxx", or "A" then "xxx") that is itself what is clicked.
        let expected = (b'A' + it.opts.len() as u8) as char;
        let follows = || expected != 'A' || letter_ahead(&s.nodes, i + 1, 'B');
        let opt = |text: &str| Opt {
            letter: expected,
            text: text.trim().to_string(),
            spot: Spot::of(n),
            checked: n.checked,
            rect: n.rect,
        };
        if !it.q.title.is_empty() && expected <= 'H' && it.blanks.is_empty() {
            if LETTER_ONLY.captures(&t).is_some_and(|c| c[1].starts_with(expected)) && follows() {
                pending = Some(opt(""));
                continue;
            }
            let lettered = OPTION.captures(&t).or_else(|| OPTION_GLUED.captures(&t));
            if let Some(c) = lettered.filter(|c| c[1].starts_with(expected) && follows()) {
                it.opts.push(opt(&c[2]));
                continue;
            }
            // 对 / 错 without letters
            let judging = matches!(it.q.qtype.as_str(), "" | "judgement");
            let pair = |a: bool| s.nodes.iter().skip(i + 1).take(4).any(|m| truthy(&clean(&m.text)) == Some(!a));
            if judging
                && truthy(&t).is_some_and(|a| match it.opts.as_slice() {
                    [] => pair(a),
                    // not the word of the first one once more
                    [one] => truthy(&one.text) != Some(a),
                    _ => false,
                })
            {
                it.opts.push(opt(&t));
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
        if let Some(o) = it.opts.last_mut() {
            // the rest of an option that is in several pieces, or over several lines
            if o.checked.is_none() && !pressable && goes_on(o.rect, n.rect) {
                o.text.push_str(&t);
                o.rect = around(o.rect, n.rect);
            }
            continue;
        }
        if it.blanks.is_empty() && !pressable && !it.q.title.contains(&t) {
            if !it.q.title.is_empty() {
                it.q.title.push(' ');
            }
            it.q.title.push_str(&t);
            it.rect = around(it.rect, n.rect);
        }
    }
    if let (Some(it), Some(o)) = (cur.as_mut(), pending) {
        it.opts.push(o);
    }
    finish(cur, &mut page.items);
    page.submit = page.submit.or(submit_text);
    page.next = page.next.or(next_text);
    page
}

/// A page without question numbers or types: what stands right above a group of options is the stem.
fn by_options(nodes: &[Node]) -> Vec<Item> {
    let mut items = Vec::new();
    let mut from = 0;
    while from < nodes.len() {
        let first = (from..nodes.len()).find(|&i| {
            let n = &nodes[i];
            matches!(n.role.as_str(), "radio" | "checkbox") || (lettered(&label(&n.text), 'A') && letter_ahead(nodes, i + 1, 'B'))
        });
        let Some(first) = first else { break };
        // up from the options: the piece above them, and the pieces that lead to it
        let mut stem: Vec<&Node> = Vec::new();
        for n in nodes[from..first].iter().rev() {
            let t = clean(&n.text);
            if t.is_empty() || matches!(n.role.as_str(), "button" | "link" | "edit") {
                continue;
            }
            if stem.last().is_some_and(|below| !goes_on(n.rect, below.rect)) {
                break;
            }
            stem.push(n);
        }
        let title = stem.iter().rev().map(|n| clean(&n.text)).collect::<Vec<_>>().join(" ");
        // the next group starts with its own A, or with words that are no option's
        let (mut rect, mut said) = (nodes[first].rect, label(&nodes[first].text));
        let end = (first + 1..nodes.len())
            .find(|&i| {
                let (n, t) = (&nodes[i], label(&nodes[i].text));
                let control = matches!(n.role.as_str(), "radio" | "checkbox");
                if lettered(&t, 'A') && !control && letter_ahead(nodes, i + 1, 'B') {
                    return true;
                }
                if control || ('B'..='H').any(|l| lettered(&t, l)) {
                    (rect, said) = (n.rect, t);
                    return false;
                }
                if t.is_empty() || said.contains(&t) || n.rect[2] <= 0.0 {
                    return false;
                }
                let mine = goes_on(rect, n.rect);
                rect = around(rect, n.rect);
                !mine
            })
            .unwrap_or(nodes.len());
        if title.chars().filter(|c| c.is_alphanumeric()).count() >= 4 {
            let mut one = vec![Node {
                role: "text".into(),
                text: format!("1. {title}"),
                rect: stem.iter().fold([0.0; 4], |r, n| around(r, n.rect)),
                ..Default::default()
            }];
            one.extend(nodes[first..end].iter().cloned());
            let page = split(&Snapshot {
                nodes: one,
                ..Default::default()
            });
            if let Some(mut it) = page.items.into_iter().next() {
                it.q.id = (items.len() + 1).to_string();
                items.push(it);
            }
        }
        from = end;
    }
    items
}

// ------------------------------------------------------------------ answers

/// Put what a source answered into the form the page needs. No random answers: an item without one
/// is left for the user.
fn settle(tiku: &Tiku, it: &mut Item, (res, origin): Answer) {
    it.source = origin.unwrap_or_default();
    let res = res.unwrap_or_default();
    let a = match it.q.qtype.as_str() {
        _ if res.trim().is_empty() => String::new(),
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
    }
}

/// The steps that put an item's answer on the page. Multiple choice only changes what differs.
pub fn fill_actions(it: &Item) -> Vec<Action> {
    let Some(a) = it.answer.as_deref() else { return vec![] };
    if !it.opts.is_empty() {
        return to_click(it).into_iter().map(|i| it.opts[i].spot.click()).collect();
    }
    let parts = matching::split_blanks(a, it.blanks.len());
    it.blanks
        .iter()
        .zip(parts)
        .filter(|(b, want)| !want.is_empty() && b.value.as_deref().map(plain) != Some(plain(want)))
        .map(|(b, text)| b.spot.write(text))
        .collect()
}

/// A field's text to compare: an editor adds spaces and line ends of its own.
fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Which options have to be clicked for the answer.
fn to_click(it: &Item) -> Vec<usize> {
    let a = it.answer.as_deref().unwrap_or("");
    if it.q.qtype == "judgement" {
        let want = a == "true";
        // Unlabelled 对 / 错: the first is 对.
        let pick = it
            .opts
            .iter()
            .position(|o| truthy(&o.text) == Some(want))
            .unwrap_or(if want { 0 } else { 1 });
        return it
            .opts
            .get(pick)
            .filter(|o| o.checked != Some(true))
            .map(|_| pick)
            .into_iter()
            .collect();
    }
    let multiple = it.q.qtype == "multiple";
    (0..it.opts.len())
        .filter(|&i| {
            let on = a.contains(it.opts[i].letter);
            on != it.opts[i].checked.unwrap_or(false) && (on || multiple)
        })
        .collect()
}

/// Does the page now show the answer? (Unknown states count as filled.)
fn filled(it: &Item, now: &Page) -> bool {
    let key = it.key();
    let Some(now) = now.items.iter().find(|i| i.key() == key) else {
        return false;
    };
    let mut probe = it.clone();
    probe.opts = now.opts.clone();
    probe.blanks = now.blanks.clone();
    // Text boxes that do not report their value cannot be checked.
    fill_actions(&probe).iter().all(|a| match a {
        Action::SetText { node, .. } => now.blanks.iter().any(|b| b.spot.node == *node && b.value.is_none()),
        _ => false,
    })
}

// ------------------------------------------------------------------ settings

/// A way to read a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// Its elements: the words the browser or app gives.
    Elements,
    /// The words of a picture, recognised on this computer.
    Words,
    /// The AI looks at the picture.
    Picture,
}

/// The questions that were read since the program started, or that 自动读题 began with.
static SEEN: Lazy<parking_lot::Mutex<HashSet<String>>> = Lazy::new(Default::default);

/// What a page says that was handed in and marked: nothing to answer there.
const MARKED: &[&str] = &["正确答案", "我的答案", "答案解析"];

/// 自动读题: is this a page with questions to answer that was not read yet? Decided from its elements alone, on
/// this device, and narrowly (a question type, answers to give, and 下一题 or 交卷): a form of another kind is
/// left alone. A page is only reported once, so that a reading the user stopped does not begin again.
pub fn new_exam(s: &Snapshot) -> bool {
    if s.secure {
        return false;
    }
    let texts: Vec<String> = s.nodes.iter().map(|n| clean(&n.text)).collect();
    let typed = |t: &String| TYPE_ALONE.is_match(t) || SECTION.is_match(t) || HEADER.captures(t).is_some_and(|c| c.get(2).is_some());
    if !texts.iter().any(typed) || texts.iter().any(|t| MARKED.iter().any(|m| t.contains(m))) {
        return false;
    }
    let page = parse(s);
    let answerable = |i: &Item| i.opts.len() >= 2 || !i.blanks.is_empty();
    if page.done || (page.next.is_none() && page.submit.is_none()) || !page.items.iter().any(answerable) {
        return false;
    }
    let mut seen = SEEN.lock();
    let new = page.keys().iter().any(|k| !seen.contains(k));
    seen.extend(page.keys());
    new
}

pub type Order = [Way; 3];

/// The fastest first.
pub const ORDER: Order = [Way::Elements, Way::Words, Way::Picture];

/// `[screen] order`, e.g. "picture,elements": the ways in it first, the others after them as usual.
fn order(text: &str) -> Order {
    let named = text.split(',').filter_map(|w| match w.trim() {
        "elements" => Some(Way::Elements),
        "words" => Some(Way::Words),
        "picture" => Some(Way::Picture),
        _ => None,
    });
    let mut out: Vec<Way> = Vec::new();
    for w in named.chain(ORDER) {
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out.try_into().unwrap_or(ORDER)
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub auto_fill: bool,
    pub auto_submit: bool,
    pub order: Order,
    /// 自动读题 began it, not the user: there is time to stop it before it is handed in.
    pub by_itself: bool,
}

fn on(ini: &crate::config::Ini, key: &str, default: &str) -> bool {
    ini.get_or("screen", key, default).trim().eq_ignore_ascii_case("true")
}

/// `[screen] enabled`: the hotkey / floating button only exist when it is on.
pub fn enabled(ini: &crate::config::Ini) -> bool {
    on(ini, "enabled", "false")
}

/// `[screen] auto`: 自动读题, on unless it was switched off (only with 屏幕读题 itself on).
pub fn auto(ini: &crate::config::Ini) -> bool {
    enabled(ini) && on(ini, "auto", "true")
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
            order: order(&ini.get_or("screen", "order", "")),
            by_itself: false,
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
pub const ENABLE_WARNING: &str = "屏幕读题会读取你打开的题目页面，交给你设置的题库或 AI 作答，并按设置自动填写、自动交卷，一题一页的会接着翻到下一题，可以随时停止。\n\n“自动读题”默认打开：在某个 APP 或浏览器里手动读过一次题之后，那里再出现新题目会自己读，不用每次点。为此 Lumi 会在本机查看那个 APP 或浏览器的页面文字，不是题目的不处理、不发送；别的应用不看。自动读的，交卷前倒数 5 秒。不需要可以在这一页关掉。\n\n在考试中使用可能违反学校的考试纪律或学术诚信规定，可能导致成绩作废或受到处分，后果由你自行承担。设置了防截屏或在考试专用环境里的页面不会读取。";

// ------------------------------------------------------------------ help from the AI

/// The page's words are there, only their order is unknown: the AI says which is what. Nothing but
/// numbers comes back, so this takes a second or two.
pub const SORT_PROMPT: &str = "下面是一个网页上的文字，每行是“编号 [类型] 文字”。找出里面的题目，只输出一个 JSON 对象，不要任何说明，也不要作答：\n\
{\"questions\":[{\"type\":\"single|multiple|judgement|completion|shortanswer\",\"title\":[题干的编号],\"options\":[[选项字母和文字的编号]],\"blanks\":[输入框的编号]}],\"next\":“下一题”按钮的编号或 null,\"submit\":“交卷”或“提交”按钮的编号或 null}\n\
选项按页面上的先后顺序。没有题目时 questions 为空数组。";

pub const VISION_PROMPT: &str = "这是一张网页截图，上面有题目。请找出所有题目，只输出一个 JSON 对象，不要任何说明，也不要作答：\n\
{\"questions\":[{\"type\":\"single|multiple|judgement|completion|shortanswer\",\"title\":\"题干\",\"options\":[{\"letter\":\"A\",\"text\":\"选项文字\",\"box\":[x0,y0,x1,y1]}],\"blanks\":[[x0,y0,x1,y1]]}],\"next\":[x0,y0,x1,y1]}\n\
box 是该选项可点击位置在图中的坐标，blanks 是每个输入框的坐标，next 是“下一题”按钮的坐标（没有就写 null），都按 0 到 1000 的比例（左上角 0,0，右下角 1000,1000）。没有题目时 questions 为空数组。";

/// The JSON in a reply that may have a code fence or words around it.
fn reply_json(reply: &str) -> Value {
    let from = reply.find(['{', '[']).unwrap_or(0);
    let to = reply.rfind(['}', ']']).map_or(reply.len(), |e| e + 1);
    serde_json::from_str(reply.get(from..to).unwrap_or("")).unwrap_or(Value::Null)
}

fn known_type(t: &Value) -> &'static str {
    match t.as_str().unwrap_or("") {
        "single" => "single",
        "multiple" => "multiple",
        "judgement" => "judgement",
        "completion" => "completion",
        _ => "shortanswer",
    }
}

/// The answer to [`SORT_PROMPT`] as a page.
fn parse_sorted(reply: &str, s: &Snapshot) -> Page {
    let v = reply_json(reply);
    let node = |v: &Value| v.as_u64().and_then(|i| s.nodes.get(i as usize));
    let mut page = Page {
        next: node(&v["next"]).map(Spot::of),
        submit: node(&v["submit"]).map(Spot::of),
        ..Default::default()
    };
    let list = |v: &Value| -> Vec<Node> { v.as_array().into_iter().flatten().filter_map(node).cloned().collect() };
    let words = |ns: &[Node]| {
        ns.iter()
            .map(|n| label(&n.text))
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    for q in v["questions"].as_array().into_iter().flatten() {
        let mut it = Item::default();
        it.q.qtype = known_type(&q["type"]).into();
        let stem = list(&q["title"]);
        let title = words(&stem);
        it.rect = stem.iter().fold([0.0; 4], |r, n| around(r, n.rect));
        it.q.title = HEADER.captures(&title).map_or(title.clone(), |c| c[3].trim().to_string());
        for (i, o) in q["options"].as_array().into_iter().flatten().enumerate() {
            let parts = list(o);
            let Some(first) = parts.iter().find(|n| n.checked.is_some()).or(parts.first()) else {
                continue;
            };
            let text = words(&parts);
            let letter = (b'A' + i.min(25) as u8) as char;
            it.opts.push(Opt {
                letter,
                text: match OPTION.captures(&text).or_else(|| OPTION_GLUED.captures(&text)) {
                    Some(c) if c[1].starts_with(letter) => c[2].trim().to_string(),
                    _ => text,
                },
                spot: Spot::of(first),
                checked: first.checked,
                rect: parts.iter().fold([0.0; 4], |r, n| around(r, n.rect)),
            });
        }
        it.blanks = list(&q["blanks"]).iter().map(Blank::of).collect();
        finish(Some(it), &mut page.items);
    }
    page
}

/// Let the AI sort the page's words into questions. None: no AI, or it found none.
fn sort(tiku: &Tiku, s: &Snapshot) -> Option<Page> {
    let mut text = String::from(SORT_PROMPT);
    let mut sent = 0;
    for (i, n) in s.nodes.iter().enumerate() {
        let t: String = clean(&n.text).chars().take(200).collect();
        if (t.is_empty() && !matches!(n.role.as_str(), "radio" | "checkbox" | "edit")) || sent >= 400 {
            continue;
        }
        sent += 1;
        text.push_str(&format!("\n{i} [{}] {t}", n.role));
    }
    match tiku.look(&text, None)? {
        Ok(reply) => Some(parse_sorted(&reply, s)).filter(|p| !p.items.is_empty()),
        Err(e) => {
            warn!("屏幕读题：让 AI 分出题目失败：{e}");
            None
        }
    }
}

/// The screenshot fallback: the AI reads the picture; clicks go to screen points.
pub fn parse_vision(reply: &str, area: [f64; 4]) -> Page {
    let v = reply_json(reply);
    let place = |b: &Value| -> Option<Node> {
        let v: Vec<f64> = b.as_array()?.iter().filter_map(Value::as_f64).collect();
        (v.len() == 4 && v[2] > v[0] && v[3] > v[1]).then(|| Node {
            rect: [
                area[0] + v[0] / 1000.0 * area[2],
                area[1] + v[1] / 1000.0 * area[3],
                (v[2] - v[0]) / 1000.0 * area[2],
                (v[3] - v[1]) / 1000.0 * area[3],
            ],
            ..Default::default()
        })
    };
    let spot = |b: &Value| place(b).as_ref().map(Spot::of);
    let mut page = Page {
        next: spot(&v["next"]),
        ..Default::default()
    };
    // a bare list is what the prompt asked for before
    for q in v["questions"].as_array().or(v.as_array()).into_iter().flatten() {
        let mut it = Item::default();
        it.q.qtype = known_type(&q["type"]).into();
        let title = clean(q["title"].as_str().unwrap_or(""));
        it.q.title = HEADER.captures(&title).map_or(title.clone(), |c| c[3].trim().to_string());
        for (i, o) in q["options"].as_array().into_iter().flatten().enumerate() {
            let Some(at) = place(&o["box"]) else { continue };
            it.opts.push(Opt {
                letter: o["letter"]
                    .as_str()
                    .and_then(|s| s.chars().next())
                    .unwrap_or((b'A' + i.min(25) as u8) as char),
                text: clean(o["text"].as_str().unwrap_or("")),
                spot: Spot::of(&at),
                rect: at.rect,
                checked: None,
            });
        }
        let blanks = q["blanks"].as_array().into_iter().flatten().filter_map(place);
        it.blanks = blanks.map(|n| Blank::of(&n)).collect();
        // without a place to write its answer is still shown
        if it.opts.is_empty() && it.blanks.is_empty() && matches!(it.q.qtype.as_str(), "completion" | "shortanswer") {
            it.blanks.push(Blank::default());
        }
        finish(Some(it), &mut page.items);
    }
    page
}

// ------------------------------------------------------------------ reading a page

/// How a page was read.
#[derive(Debug, Clone, Copy, PartialEq)]
enum How {
    /// Its elements, split here.
    Elements,
    /// Its elements, sorted by the AI.
    Sorted,
    /// The words of a picture of it.
    Words,
    /// The AI looked at the picture.
    Picture,
}

impl How {
    /// Clicks go to elements, and what they did can be read back.
    fn sure(self) -> bool {
        matches!(self, How::Elements | How::Sorted)
    }
}

type Report<'a> = &'a mut dyn FnMut(Value);

fn snapshot(screen: &mut dyn Screen) -> Result<Snapshot, String> {
    let s = screen.snapshot()?;
    match s.secure {
        true => Err("这个页面不允许读取（页面设置了防截屏或在考试专用环境里）".into()),
        false => Ok(s),
    }
}

/// Letters and characters in a page's words.
fn readable(s: &Snapshot) -> usize {
    s.nodes.iter().map(|n| n.text.chars().filter(|c| c.is_alphanumeric()).count()).sum()
}

/// A page's words without numbers (clocks run): whether another page is open now.
fn gist(s: &Snapshot) -> String {
    let words = s.nodes.iter().flat_map(|n| n.text.chars());
    words.filter(|c| c.is_alphanumeric() && !c.is_ascii_digit()).collect()
}

/// The page's elements, once they have stopped growing. A browser builds them only after the first
/// reader asks and fills them in over a moment.
fn steady(screen: &mut dyn Screen, patient: bool) -> Result<(Snapshot, Page), String> {
    let (mut waited, mut size, mut last) = (0, usize::MAX, Vec::new());
    loop {
        let t = std::time::Instant::now();
        let snap = snapshot(screen)?;
        let page = parse(&snap);
        let shape = page.shape();
        let quiet = snap.nodes.len() == size && !snap.building && readable(&snap) > 0;
        if (!shape.is_empty() && shape == last) || (shape.is_empty() && !patient) {
            return Ok((snap, page));
        }
        if waited >= if quiet { 300 } else { screen.patience() } {
            return Ok((snap, page));
        }
        (size, last) = (snap.nodes.len(), shape);
        let read = t.elapsed().as_millis() as u64;
        screen.pause(60);
        waited += 60 + read;
    }
}

/// The ways to try on this page. A way that comes earlier in the order and did not work for the page
/// before is not tried again (the AI takes seconds); the elements cost nothing and always are.
fn ways(order: Order, before: Option<How>) -> Vec<Way> {
    let worked = before.map(|h| match h {
        How::Elements | How::Sorted => Way::Elements,
        How::Words => Way::Words,
        How::Picture => Way::Picture,
    });
    let from = order.iter().position(|w| Some(*w) == worked).unwrap_or(0);
    let keep = |(i, w): (usize, &Way)| (i >= from || *w == Way::Elements).then_some(*w);
    order.iter().enumerate().filter_map(keep).collect()
}

/// Read the page that is open, in the user's order of ways ([`Options::order`]).
fn look(screen: &mut dyn Screen, tiku: &Tiku, order: Order, before: Option<How>, report: Report) -> Result<(Page, How), String> {
    // always first: a page that forbids reading is not looked at in any other way either
    let mut snap = snapshot(screen)?;
    let mut say = |message: &str| report(json!({"phase": "reading", "message": message}));
    let (mut empty, mut plenty, mut why) = (Page::default(), false, None);
    for way in ways(order, before) {
        match way {
            Way::Elements => {
                // what did not work for the last page is not waited for again
                let (now, page) = steady(screen, before.is_none_or(How::sure))?;
                snap = now;
                if !page.items.is_empty() {
                    return Ok((page, How::Elements));
                }
                empty = page;
                info!("屏幕读题：没有直接分出题目，窗口里有 {}", snap.outline());
                plenty = !snap.building && readable(&snap) >= 40;
                if plenty {
                    say("正在让 AI 分出题目…");
                    if let Some(page) = sort(tiku, &snap) {
                        return Ok((page, How::Sorted));
                    }
                }
                if before.is_some_and(How::sure) {
                    // the pages before could be read: this one has no question (the last one led here)
                    return Ok((empty, How::Elements));
                }
            }
            Way::Words => {
                let Some(words) = screen.words() else { continue };
                let page = parse(&words);
                if !page.items.is_empty() {
                    return Ok((page, How::Words));
                }
                info!("屏幕读题：截图里认出 {}，没有分出题目", words.outline());
                if !plenty && readable(&words) >= 40 {
                    say("正在让 AI 分出题目…");
                    if let Some(page) = sort(tiku, &words) {
                        return Ok((page, How::Words));
                    }
                }
            }
            Way::Picture => {
                let Some(img) = screen.screenshot() else { continue };
                say("正在让 AI 看截图…");
                why = match tiku.look(VISION_PROMPT, Some(&img)) {
                    None => Some("页面里读不到题目文字。要让 AI 看截图识题，请在 设置 → 答题来源 里使用 AI".to_string()),
                    Some(Err(e)) => Some(format!("AI 看截图失败：{e}")),
                    Some(Ok(reply)) => {
                        let page = parse_vision(&reply, snap.area);
                        if !page.items.is_empty() {
                            return Ok((page, How::Picture));
                        }
                        None
                    }
                };
            }
        }
    }
    match why {
        Some(e) => Err(e),
        None => Ok((empty, before.unwrap_or(How::Elements))),
    }
}

// ------------------------------------------------------------------ filling

/// How long the page is read for the answers just filled before one counts as not filled. A slow
/// computer's page catches up some seconds after a click.
const FILLED_WAIT: u64 = 5000;

/// How many cells changed between two pictures of an area.
fn changed(a: &[u8], b: &[u8]) -> usize {
    let cells = a.chunks(3).zip(b.chunks(3));
    cells.filter(|(a, b)| a.iter().zip(*b).any(|(x, y)| x.abs_diff(*y) > 36)).count()
}

/// Two pictures of an area differ by more than a cursor.
fn differs(a: &[u8], b: &[u8]) -> bool {
    a.len() != b.len() || changed(a, b) >= 2
}

/// The strongest colour in an area: a ticked option has one, its neighbours are black on white.
fn colour(a: &[u8]) -> u8 {
    a.chunks(3)
        .map(|c| c.iter().max().unwrap_or(&0) - c.iter().min().unwrap_or(&0))
        .max()
        .unwrap_or(0)
}

/// Where an option shows that it is ticked: its letter (in a circle, a box) and its first words.
fn badge(r: [f64; 4]) -> [f64; 4] {
    if r[2] <= 0.0 {
        return r;
    }
    let edge = (r[3] * 0.5).min(16.0);
    [r[0] - edge, r[1] - 4.0, r[2].min(440.0) + edge, r[3] + 8.0]
}

/// The colours of some areas, one grid for each.
type Tints = Vec<Vec<u8>>;

/// The stem of the last question, as it looked last: until that changes, a picture still shows the
/// page before (a browser draws a new page some time after its elements are there).
type Seen = Option<([f64; 4], Vec<u8>)>;

/// The colours around an item's options, in a picture of now. None: there is nothing to compare, or
/// no picture.
fn colours(screen: &mut dyn Screen, it: &mut Item, how: How, seen: &Seen) -> Option<Tints> {
    if !it.silent() {
        return None;
    }
    if how.sure() {
        // on a long page they may be outside the window: the last one first, then all of them
        let last = it.opts.last().map(|o| o.spot.node.clone()).unwrap_or_default();
        screen.place(&last);
        for o in &mut it.opts {
            if let Some([x, y, w, h]) = screen.place(&o.spot.node) {
                (o.rect, o.spot.at) = ([x, y, w, h], Some((x + w / 2.0, y + h / 2.0)));
            }
        }
    }
    let mut areas: Vec<[f64; 4]> = it.opts.iter().map(|o| badge(o.rect)).collect();
    if !areas.iter().all(|a| a[2] > 0.0 && a[3] > 0.0) {
        return None;
    }
    areas.extend(seen.iter().map(|s| s.0));
    for _ in 0..10 {
        let mut now = screen.tint(&areas)?;
        let stem = now.split_off(it.opts.len().min(now.len()));
        if !seen.iter().zip(&stem).any(|(old, new)| !differs(&old.1, new)) {
            return Some(now);
        }
        screen.pause(120);
    }
    // the same words in the same place: another question that begins like the last one
    areas.truncate(it.opts.len());
    screen.tint(&areas)
}

/// Put one answer on the page. `before`: its [`colours`], when they were looked at already. Leaves
/// [`State::Read`] when the page has to be read again to know. False: an element was gone and nothing
/// was done yet.
fn put(screen: &mut dyn Screen, it: &mut Item, how: How, before: Option<Tints>, seen: &mut Seen) -> bool {
    let by_look = it.silent();
    let before = before.or_else(|| colours(screen, it, how, seen));
    if let Some(b) = before.as_ref().filter(|_| it.q.qtype == "multiple") {
        // the page does not say what is ticked, its colours may. One of several is clicked in any case
        let c: Vec<u8> = b.iter().map(|a| colour(a)).collect();
        if c.iter().any(|&x| x < 40) {
            it.opts
                .iter_mut()
                .zip(&c)
                .filter(|(_, &x)| x > 90)
                .for_each(|(o, _)| o.checked = Some(true));
        }
    }
    let clicked = if by_look { to_click(it) } else { vec![] };
    debug!(
        "屏幕读题：第 {} 题（{}）答案 {:?}，点第 {clicked:?} 个，选项在 {:?}",
        it.q.id,
        it.q.qtype,
        it.answer,
        it.opts.iter().map(|o| o.rect).collect::<Vec<_>>()
    );
    for (i, a) in fill_actions(it).iter().enumerate() {
        if let Err(e) = screen.act(a) {
            warn!("屏幕读题：第 {} 题填写失败：{e}", it.q.id);
            it.state = State::Failed;
            return i > 0;
        }
        screen.pause(40);
    }
    let done = if how.sure() { State::Filled } else { State::Unconfirmed };
    if how == How::Words && it.opts.is_empty() {
        // no field that was typed into is still empty in the next picture (the words are not compared: a
        // letter is easily read as another)
        screen.pause(200);
        let empty: Vec<Node> = screen
            .words()
            .map(|w| w.nodes)
            .unwrap_or_default()
            .into_iter()
            .filter(|n| n.role == "edit")
            .collect();
        let still_empty = |r: [f64; 4]| {
            empty.iter().any(|n| {
                let (x, y) = (n.rect[0] + n.rect[2] / 2.0, n.rect[1] + n.rect[3] / 2.0);
                x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]
            })
        };
        let want = matching::split_blanks(it.answer.as_deref().unwrap_or(""), it.blanks.len());
        let there = it.blanks.iter().zip(want).all(|(b, w)| w.is_empty() || !still_empty(b.rect));
        it.state = if there { done } else { State::Failed };
        return true;
    }
    let Some(before) = before else {
        it.state = if by_look || !how.sure() { State::Unconfirmed } else { State::Read };
        return true;
    };
    // seen in the picture: did every option that was clicked change, or was it ticked and still is?
    let stem = Some(badge(it.rect)).filter(|r| r[2] > 0.0 && r[3] > 0.0);
    let areas: Vec<[f64; 4]> = it.opts.iter().map(|o| badge(o.rect)).chain(stem).collect();
    let several = it.q.qtype == "multiple";
    let mut open = clicked;
    let (mut by_hand, mut looks) = (false, 0);
    // a phone takes three pictures a second, a computer twenty
    let started = std::time::Instant::now();
    let after = |looks: u32, few: u32, ms: u128, many: u32| looks >= many || (looks >= few && started.elapsed().as_millis() > ms);
    // the page has to be drawn with it
    screen.pause(60);
    for round in 0..30 {
        screen.pause(if round > 0 { 50 } else { 0 });
        let Some(mut now) = screen.tint(&areas) else {
            if round < 3 {
                continue;
            }
            break;
        };
        looks += 1;
        let stem_now = now.split_off(it.opts.len().min(now.len()));
        *seen = stem.zip(stem_now.into_iter().next());
        // it was ticked and the click took the tick away: put it back
        if let Some(&i) = open
            .iter()
            .find(|&&i| several && colour(&now[i]).saturating_add(60) < colour(&before[i]))
        {
            if it.opts[i].checked.is_none() {
                let _ = screen.act(&it.opts[i].spot.click());
            }
            open.retain(|&x| x != i);
            continue;
        }
        let others = |i: usize| (0..it.opts.len()).filter(move |&j| j != i);
        open.retain(|&i| !differs(&before[i], &now[i]) && (several || colour(&now[i]) < 90 || others(i).any(|j| colour(&now[j]) > 40)));
        if open.is_empty() {
            break;
        }
        if after(looks, 4, 3000, 20) {
            break;
        }
        if after(looks, 2, 700, 8) && !by_hand {
            // the element took the click without doing anything: click it like a hand would
            by_hand = true;
            for &i in &open {
                if let Some((x, y)) = it.opts[i].spot.at {
                    let _ = screen.act(&Action::ClickAt { x, y });
                }
            }
        }
    }
    it.state = if open.is_empty() && looks > 0 {
        done
    } else if looks < 4 {
        State::Unconfirmed
    } else {
        warn!("屏幕读题：第 {} 题点了选项，页面上没有变化", it.q.id);
        State::Failed
    };
    true
}

/// [`put`], once more with the page's elements of now when they changed since the page was read.
fn put_again(screen: &mut dyn Screen, it: &mut Item, how: How, before: Option<Tints>, seen: &mut Seen) {
    if put(screen, it, how, before, seen) || how != How::Elements {
        return;
    }
    let key = it.key();
    let now = snapshot(screen).map(|s| parse(&s)).unwrap_or_default();
    if let Some(now) = now.items.into_iter().find(|i| i.key() == key) {
        (it.opts, it.blanks, it.state) = (now.opts, now.blanks, State::Read);
        put(screen, it, how, None, seen);
    }
}

/// Read back what was filled. The page's elements catch up a moment after a click, on a slow
/// computer some seconds: look again before calling an answer not filled. It is not filled a second
/// time: a click that shows late would be undone.
fn read_back(screen: &mut dyn Screen, items: &mut [Item]) -> Result<Page, String> {
    let (mut waited, mut step) = (0, 40);
    loop {
        let t = std::time::Instant::now();
        let now = parse(&snapshot(screen)?);
        let open: Vec<&mut Item> = items.iter_mut().filter(|i| i.answer.is_some() && i.state == State::Read).collect();
        // the page went on to the next question by itself
        let gone = !now.items.is_empty() && !open.is_empty() && open.iter().all(|i| !now.keys().contains(&i.key()));
        let mut left = 0;
        for it in open {
            it.state = match (filled(it, &now), gone) {
                (true, _) => State::Filled,
                (_, true) => State::Unconfirmed,
                _ if waited >= FILLED_WAIT => {
                    warn!("屏幕读题：第 {} 题填写后页面上没有显示出来", it.q.id);
                    State::Failed
                }
                _ => {
                    left += 1;
                    State::Read
                }
            };
        }
        if left == 0 {
            return Ok(now);
        }
        let read = t.elapsed().as_millis() as u64;
        screen.pause(step);
        waited += step + read;
        step = (step + 40).min(400);
    }
}

/// Two readings of the words of a picture show the same questions: a letter is easily read as
/// another, and a ticked option looks different.
fn alike(a: &Page, b: &Page) -> bool {
    if a.first.is_some() && b.first.is_some() && a.first != b.first {
        return false;
    }
    let words = |p: &Page| {
        let mut w: Vec<char> = p.keys().concat().chars().filter(|c| c.is_alphanumeric()).collect();
        w.sort_unstable();
        w
    };
    let (a, b) = (words(a), words(b));
    let (mut i, mut j, mut same) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal => (i, j, same) = (i + 1, j + 1, same + 1),
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    same * 10 >= a.len().max(b.len()) * 6
}

/// The page before, on its way out: the same question under the same number, but its options are partly gone.
/// (Two questions may share their words, but not their number.)
fn leaving(old: &Page, now: &Page) -> bool {
    let stems = |p: &Page| -> Vec<String> { p.items.iter().map(|i| plain(&i.q.title)).collect() };
    old.first == now.first && stems(old).iter().any(|s| !s.is_empty() && stems(now).contains(s))
}

/// Press 下一题 and wait for other questions. False: the page stayed as it was (the last question).
fn turn(screen: &mut dyn Screen, page: &Page, how: How) -> Result<bool, String> {
    let Some(next) = &page.next else { return Ok(false) };
    let keys = page.keys();
    let read = |screen: &mut dyn Screen| match how {
        How::Words => Ok(screen.words().unwrap_or_default()),
        How::Picture => Ok(Snapshot::default()),
        _ => snapshot(screen),
    };
    let old = gist(&read(screen)?);
    let area = [screen.snapshot()?.area];
    let picture = (how == How::Picture).then(|| screen.tint(&area)).flatten();
    screen.act(&next.click())?;
    let (mut waited, mut limit, mut last) = (0, 4000, String::new());
    while waited < limit {
        let t = std::time::Instant::now();
        screen.pause(if how.sure() { 80 } else { 250 });
        if how == How::Picture {
            let moved = match (&picture, screen.tint(&area)) {
                // more than a clock
                (Some(a), Some(b)) => a.iter().zip(&b).any(|(a, b)| a.len() != b.len() || changed(a, b) >= 60),
                _ => waited > 1200,
            };
            if moved {
                screen.pause(500);
                return Ok(true);
            }
        } else {
            let now = read(screen)?;
            let (there, words) = (parse(&now), gist(&now));
            let same = if how == How::Words {
                alike(page, &there)
            } else {
                there.keys() == keys
            };
            // it may be another question after all when nothing else comes
            if !there.items.is_empty() && !same && (waited > 2500 || !leaving(page, &there)) {
                return Ok(true);
            }
            if there.items.is_empty() {
                // the next page is loading; or it is one that has to be read in another way
                limit = 12_000;
                if (waited > 1500 || how == How::Sorted) && words != old && words == last && readable(&now) >= 20 {
                    return Ok(true);
                }
            }
            last = words;
        }
        waited += t.elapsed().as_millis().max(80) as u64;
    }
    Ok(false)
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

/// Read, answer, fill, turn the page and (when allowed) submit what is on the screen. `report` gets
/// `{"phase", "message", "items", "found", "total"}` at every step, for the panel; `stopped` says
/// that the user pressed 停止.
pub fn run(screen: &mut dyn Screen, tiku: &Tiku, opts: Options, stopped: &dyn Fn() -> bool, report: Report) -> Result<Summary, String> {
    telemetry::count("task.screen.read");
    let mut all: Vec<Item> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut last = Page::default();
    let mut how = None;
    let mut stem: Seen = None;
    // on an exam of several pages: from its first question to its last?
    let (mut paged, mut first) = (false, None);
    // the number the next page has to begin with; a page that begins with another one: something was not read
    let (mut next_no, mut missed) = (None, None);
    for _page in 0..200 {
        report(json!({"phase": "reading", "message": "正在读取页面…", "items": view(&all)}));
        let t = std::time::Instant::now();
        let (page, by) = match look(screen, tiku, opts.order, how, report) {
            Err(e) if !all.is_empty() => {
                // what is on the pages before stays filled and shown
                warn!("屏幕读题：后面的页面没有读成：{e}");
                last = Page::default();
                break;
            }
            r => r?,
        };
        if !by.sure() && !all.is_empty() && alike(&last, &page) {
            // it did not turn: the picture was only read a little differently
            break;
        }
        how = Some(by);
        let from = all.len();
        all.extend(page.items.iter().filter(|i| !seen.contains(&i.key())).cloned());
        if all.len() == from {
            if all.is_empty() {
                return Err("没有在页面上找到题目。请先打开题目页面，再读题".into());
            }
            last = page;
            break;
        }
        info!("屏幕读题：{} 毫秒读到 {} 道题（{by:?}）", t.elapsed().as_millis(), all.len() - from);
        seen.extend(page.keys());
        SEEN.lock().extend(page.keys());
        if from == 0 && page.next.is_some() {
            (paged, first) = (true, page.first);
        }
        if let (Some(want), Some(is)) = (next_no, page.first) {
            if want != is && missed.is_none() {
                missed = Some(want);
            }
        }
        next_no = page.first.map(|f| f + page.items.len() as u32);
        let message = format!("找到 {} 道题", all.len() - from);
        report(json!({"phase": "searching", "message": message, "items": view(&all)}));
        // each answer goes on the page as soon as it is there
        let qs: Vec<Question> = all[from..].iter().map(|i| i.q.clone()).collect();
        let mut before = None;
        tiku.each_answer(&qs, |answer| {
            let Some((i, a)) = answer else {
                // one question a page: how its options look before the click is seen while its answer is
                // on the way
                if opts.auto_fill && qs.len() == 1 {
                    before = colours(screen, &mut all[from], by, &stem);
                }
                return;
            };
            let it = &mut all[from + i];
            settle(tiku, it, a);
            // the answer shows as soon as it is known, then it is put on the page
            report(json!({"phase": "answering", "message": message, "items": view(&all)}));
            let it = &mut all[from + i];
            if opts.auto_fill && it.answer.is_some() && !stopped() {
                put_again(screen, it, by, before.take(), &mut stem);
            }
            report(json!({"phase": "answering", "message": message, "items": view(&all)}));
        });
        last = page;
        if opts.auto_fill && by == How::Elements && !stopped() {
            last = read_back(screen, &mut all[from..])?;
        }
        if opts.auto_fill && by.sure() {
            // a page has one or the other: without both its elements are not all there yet
            for _ in 0..6 {
                if last.next.is_some() || last.submit.is_some() || stopped() {
                    break;
                }
                screen.pause(250);
                let now = parse(&snapshot(screen)?);
                if alike(&last, &now) {
                    last = now;
                }
            }
        }
        for it in all[from..]
            .iter_mut()
            .filter(|i| i.answer.is_some() && opts.auto_fill && !stopped())
        {
            it.state = match it.state {
                // a page sorted by the AI cannot be read back
                State::Read => State::Unconfirmed,
                State::Filled if it.partial() => State::Unsure,
                s => s,
            };
        }
        report(json!({"phase": "filled", "message": "", "items": view(&all)}));
        if !opts.auto_fill || stopped() || last.next.is_none() {
            break;
        }
        report(json!({"phase": "turning", "message": "正在翻到下一题…", "items": view(&all)}));
        if !turn(screen, &last, by)? {
            break;
        }
    }
    let total = all.len();
    let count = |s: State| all.iter().filter(|i| i.state == s).count();
    let found = all.iter().filter(|i| i.answer.is_some()).count();
    let (filled, failed, unconfirmed) = (count(State::Filled), count(State::Failed), count(State::Unconfirmed));
    let partial = all.iter().filter(|i| i.state == State::Unsure && i.answer.is_some()).count();
    telemetry::count_n("task.screen.filled", filled as i64);
    telemetry::count_n("task.screen.failed", failed as i64);
    let mut sum = Summary {
        total,
        found,
        filled,
        failed,
        ..Default::default()
    };
    let enough = total > 0 && found as f64 >= tiku.cover_rate * total as f64 - 1e-9;
    let why_not = if stopped() {
        Some("已停止。填好的留在页面上，请检查后自己交卷".to_string())
    } else if !opts.auto_fill {
        Some("已显示答案（没有打开自动填写）".to_string())
    } else if !opts.auto_submit {
        Some(format!("已填写 {} 题，请检查后自己交卷", filled + unconfirmed))
    } else if failed > 0 {
        let nos: Vec<String> = (1..)
            .zip(&all)
            .filter(|(_, i)| i.state == State::Failed)
            .take(5)
            .map(|(n, _)| n.to_string())
            .collect();
        Some(format!("有 {failed} 题没填上（第 {} 题），请补完后自己交卷", nos.join("、")))
    } else if partial > 0 {
        Some(format!("有 {partial} 题的空没有全部查到答案，请补完后自己交卷"))
    } else if unconfirmed > 0 {
        Some(match how.is_some_and(How::sure) {
            true => "这个页面不显示选了哪个，没法确认都点对了，请检查后自己交卷".to_string(),
            false => "答案是按截图位置点的，没法确认都点对了，请检查后自己交卷".to_string(),
        })
    } else if !enough {
        Some(format!(
            "只有 {found}/{total} 题查到答案，低于 {:.0}%，没有交卷。请补完后自己交卷",
            tiku.cover_rate * 100.0
        ))
    } else if last.submit.is_none() {
        Some("已填写完，没找到交卷按钮，请自己交卷".to_string())
    } else if paged && first != Some(1) {
        let from = match first {
            Some(n) => format!("是从第 {n} 题开始读的"),
            None => "没法确认是从第 1 题开始读的".to_string(),
        };
        Some(format!("已填写 {filled} 题。{from}，请检查前面的题后自己交卷"))
    } else if let Some(no) = missed.filter(|_| paged) {
        Some(format!("第 {no} 题可能没有读到，没有交卷。请检查后自己交卷"))
    } else if paged && last.next.is_some() && !last.at_end {
        Some(format!("已填写 {filled} 题。没法确认这是最后一题，请检查后自己交卷"))
    } else {
        None
    };
    if let Some(msg) = why_not {
        sum.message = msg;
        report(json!({"phase": "not_submitted", "message": sum.message, "items": view(&all), "found": found, "total": total}));
        return Ok(sum);
    }
    if opts.by_itself {
        for left in (1..=5).rev() {
            let message = format!("{left} 秒后自动交卷，不想交就按“停止”");
            report(json!({"phase": "submitting", "message": message, "items": view(&all)}));
            for _ in 0..5 {
                screen.pause(200);
                if stopped() {
                    sum.message = "已停止，没有交卷。填好的留在页面上".into();
                    report(json!({"phase": "not_submitted", "message": sum.message, "items": view(&all), "found": found, "total": total}));
                    return Ok(sum);
                }
            }
        }
    }
    let submit = last.submit.unwrap_or_default();
    let already = gist(&snapshot(screen)?);
    screen.act(&submit.click())?;
    // The page (and its accessibility tree) takes a moment: keep looking for the confirm
    // dialog or the 交卷成功 text instead of reading once after a fixed wait.
    let confirm_in = |s: &Snapshot| {
        let is = |n: &&Node, w: &str| n.id != submit.node && clean(&n.text) == w && n.enabled != Some(false);
        let button = |n: &&Node| matches!(n.role.as_str(), "button" | "link");
        // words without a button around them only when they came with the dialog
        let words = |n: &&Node| !n.id.is_empty() && !button(n) && !already.contains(clean(&n.text).as_str());
        CONFIRM_WORDS
            .iter()
            .find_map(|w| s.nodes.iter().find(|n| button(n) && is(n, w)))
            .or_else(|| CONFIRM_WORDS.iter().find_map(|w| s.nodes.iter().find(|n| words(n) && is(n, w))))
            .map(Spot::of)
    };
    let wait_for = |screen: &mut dyn Screen, ms: u64, dialog: bool| -> Result<(bool, Option<Spot>), String> {
        let mut waited = 0;
        loop {
            let t = std::time::Instant::now();
            screen.pause(200);
            let now = snapshot(screen)?;
            let found = (parse(&now).done, confirm_in(&now).filter(|_| dialog));
            waited += 200 + t.elapsed().as_millis() as u64;
            if found.0 || found.1.is_some() || waited >= ms {
                return Ok(found);
            }
        }
    };
    let (mut done, confirm) = wait_for(screen, 6000, true)?;
    if let (false, Some(c)) = (done, confirm) {
        screen.act(&c.click())?;
        done = wait_for(screen, 8000, false)?.0;
    }
    if !done {
        let what = snapshot(screen).map(|s| s.outline()).unwrap_or_default();
        info!("屏幕读题：点了交卷，没看到交卷成功，窗口里有 {what}");
    }
    sum.submitted = done;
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
        assert_eq!(p.submit.as_ref().map(|s| s.node.as_str()), Some("sub"));
        assert!(p.next.is_none() && !p.done);
    }

    /// Chrome on Linux gives a row that can be clicked as a whole and then its pieces again: the 对 of the first row
    /// was taken for the second option, and 错 clicked on it.
    #[test]
    fn a_word_that_is_told_twice_is_one_option() {
        for rows in [["A对", "B错"], ["A 对", "B 错"], ["A", "B"]] {
            let s = Snapshot {
                nodes: vec![
                    n("k", "text", "判断题"),
                    n("no", "text", "3."),
                    n("sc", "text", "(1.0分)"),
                    n("q", "text", "月球是恒星。"),
                    n("rowA", "text", rows[0]),
                    n("a", "text", "A"),
                    n("at", "text", "对"),
                    n("rowB", "text", rows[1]),
                    n("b", "text", "B"),
                    n("bt", "text", "错"),
                    n("next", "text", "下一题"),
                ],
                ..Default::default()
            };
            let mut p = parse(&s);
            assert_eq!(p.items.len(), 1, "{rows:?}");
            assert_eq!(p.items[0].q.options, "A. 对\nB. 错", "{rows:?}");
            p.items[0].answer = Some("false".into());
            let to = match &fill_actions(&p.items[0])[..] {
                [Action::Click { node }] => node.clone(),
                other => panic!("{other:?}"),
            };
            assert!(["rowB", "b", "bt"].contains(&to.as_str()), "{rows:?}: {to}");
        }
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
        assert_eq!(it.opts[0].spot.node, "a");
        assert_eq!(it.opts[1].spot.node, "b");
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
        let items = parse_vision(reply, [10.0, 20.0, 1000.0, 500.0]).items;
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].opts[0].spot.at, Some((10.0 + 200.0, 20.0 + 110.0)));
        let mut it = items[0].clone();
        it.answer = Some("A".into());
        assert_eq!(fill_actions(&it), vec![Action::ClickAt { x: 210.0, y: 130.0 }]);
        assert!(parse_vision("没有题目", [0.0; 4]).items.is_empty());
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
        /// plain options that are ticked now (they only show it by their colour)
        on: std::collections::BTreeSet<String>,
        /// the platform can take pictures
        picture: bool,
        /// the page gives no elements, only a picture
        blind: bool,
        /// clicks do nothing
        deaf: bool,
        /// empty reads after 下一题
        loads: usize,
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
                on: Default::default(),
                picture: false,
                blind: false,
                deaf: false,
                loads: 0,
            }
        }
        /// A click on a plain option, by the element or by the place.
        fn tick(&mut self, id: &str) {
            let id = id.trim_end_matches('t').to_string();
            let multi = self.snap.nodes.iter().any(|x| x.text == "多选题");
            if !id.starts_with('p') || self.deaf {
                return;
            }
            if multi && self.on.remove(&id) {
                return;
            }
            if !multi {
                self.on.retain(|o| o[..2] != id[..2]);
            }
            self.on.insert(id);
        }
    }
    impl Screen for Fake {
        fn snapshot(&mut self) -> Result<Snapshot, String> {
            if self.empty_reads > 0 || self.blind {
                self.empty_reads = self.empty_reads.saturating_sub(1);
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
                    if self.page + 1 < self.pages.len() {
                        self.page += 1;
                        self.snap = self.pages[self.page].clone();
                        self.empty_reads = self.loads;
                    }
                }
                Action::Click { node } if node.starts_with('p') && self.snap.nodes.iter().any(|x| x.id == *node && x.role == "text") => {
                    self.tick(node)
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
                Action::ClickAt { x, y } => {
                    let hit = |r: &[f64; 4]| *x >= r[0] && *x <= r[0] + r[2] && *y >= r[1] && *y <= r[1] + r[3];
                    if let Some(id) = self
                        .snap
                        .nodes
                        .iter()
                        .find(|n| hit(&n.rect) && n.role == "text")
                        .map(|n| n.id.clone())
                    {
                        self.act(&Action::Click { node: id })?;
                    }
                }
                Action::TypeAt { x, y, text } => {
                    let inside = |r: &[f64; 4]| *x >= r[0] && *x <= r[0] + r[2] && *y >= r[1] && *y <= r[1] + r[3];
                    if let Some(x) = self.snap.nodes.iter_mut().find(|n| n.role == "edit" && inside(&n.rect)) {
                        (x.role, x.text) = ("text".into(), text.clone());
                    }
                }
            }
            Ok(())
        }
        fn words(&mut self) -> Option<Snapshot> {
            self.blind.then(|| {
                let mut s = self.snap.clone();
                s.nodes.iter_mut().for_each(|n| n.id.clear());
                s
            })
        }
        fn tint(&mut self, areas: &[[f64; 4]]) -> Option<Vec<Vec<u8>>> {
            let middle = |r: &[f64; 4]| r[1] + r[3] / 2.0;
            let ticked: Vec<f64> = self
                .snap
                .nodes
                .iter()
                .filter(|n| self.on.contains(&n.id))
                .map(|n| middle(&n.rect))
                .collect();
            self.picture.then(|| {
                let on = |a: &[f64; 4]| ticked.iter().any(|y| (middle(a) - y).abs() < 10.0);
                areas
                    .iter()
                    .map(|a| if on(a) { [58, 139, 255].repeat(4) } else { vec![250; 12] })
                    .collect()
            })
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
                order: ORDER,
                by_itself: false,
            },
            &|| false,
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
                order: ORDER,
                by_itself: false,
            },
            &|| false,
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
            order: ORDER,
            by_itself: false,
        };
        let mut fake = Fake::new(vec![exam()]);
        fake.shown_late = 8;
        let sum = run(&mut fake, &t, opts, &|| false, &mut |_| {}).unwrap();
        assert_eq!((sum.filled, sum.failed), (5, 0), "{sum:?}");
        assert!(sum.submitted, "{sum:?}");
        let once = fake.log.len();

        // never shown: said so, and not submitted
        let mut fake = Fake::new(vec![exam()]);
        fake.shown_late = usize::MAX;
        let sum = run(&mut fake, &t, opts, &|| false, &mut |_| {}).unwrap();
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
                order: ORDER,
                by_itself: false,
            },
            &|| false,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!((sum.found, sum.filled), (2, 2));
        assert!(!sum.submitted);
        assert!(!fake.log.contains(&Action::Click { node: "sub".into() }), "never touched 交卷");
        assert!(sum.message.contains("2/5"), "{}", sum.message);
    }

    #[test]
    fn a_blank_without_an_answer_is_not_handed_in() {
        let _d = data_dir();
        let srv = adapter(&[
            ("水的化学式", "H2O"),
            ("地球绕太阳", "一年"),
            ("哺乳动物", "鲸#蝙蝠"),
            ("月球是恒星", "错"),
            ("中国的首都", "北京"),
        ]);
        let t = tiku(&srv);
        let mut fake = Fake::new(vec![exam()]);
        let sum = run(&mut fake, &t, FILL, &|| false, &mut |_| {}).unwrap();
        assert_eq!((sum.found, sum.filled, sum.failed), (5, 4, 0), "{sum:?}");
        assert!(fake.submitted == 0 && sum.message.contains("没有全部查到"), "{sum:?}");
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
                    order: ORDER,
                    by_itself: false,
                },
                &|| false,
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
                order: ORDER,
                by_itself: false,
            },
            &|| false,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!((sum.total, sum.filled), (2, 2), "{sum:?}");
        assert!(sum.submitted);
        let sub_at = fake.log.iter().position(|a| *a == Action::Click { node: "sub".into() }).unwrap();
        let next_at = fake.log.iter().position(|a| *a == Action::Click { node: "nx".into() }).unwrap();
        assert!(next_at < sub_at && fake.log.contains(&Action::Click { node: "p2b".into() }));
    }

    /// A page of plain blocks, as the phone's exam page and many others are: number, points and stem
    /// apart, options without a role, nothing that says what is ticked.
    fn blocks(no: usize, kind: &str, stem: &[&str], options: &[&str]) -> Snapshot {
        let at = |id: String, role: &str, text: &str, x: f64, y: f64| Node {
            rect: [x, y, 20.0 * text.chars().count().max(1) as f64, 30.0],
            ..n(&id, role, text)
        };
        let mut nodes = vec![
            at("title".into(), "text", "戏曲常识 期末考试", 30.0, 10.0),
            at("clock".into(), "text", &format!("剩余时间 58:{no:02}"), 900.0, 10.0),
            at("card".into(), "other", "", 20.0, 80.0),
            at("kind".into(), "text", kind, 40.0, 100.0),
            at("no".into(), "text", &format!("{no}."), 40.0, 150.0),
            at("points".into(), "text", "(1.0分)", 70.0, 150.0),
        ];
        for (i, t) in stem.iter().enumerate() {
            nodes.push(at(format!("stem{i}"), "text", t, 200.0 + 300.0 * i as f64, 150.0));
        }
        for (i, t) in options.iter().enumerate() {
            let y = 220.0 + 80.0 * i as f64;
            let letter = (b'A' + i as u8) as char;
            nodes.push(at(format!("p{no}box{i}"), "other", "", 20.0, y));
            nodes.push(at(format!("p{no}{letter}"), "text", &letter.to_string(), 50.0, y));
            nodes.push(at(format!("p{no}{letter}t"), "text", t, 100.0, y));
        }
        if options.is_empty() {
            nodes.push(Node {
                value: Some(String::new()),
                ..at(format!("p{no}in"), "edit", "", 40.0, 220.0)
            });
        }
        nodes.push(at("back".into(), "text", "上一题", 40.0, 700.0));
        nodes.push(at("nx".into(), "text", "下一题", 600.0, 700.0));
        Snapshot {
            nodes,
            ..Default::default()
        }
    }

    #[test]
    fn a_page_of_plain_blocks_is_split() {
        let p = parse(&blocks(3, "单选题", &["徽班进京在", "1790", "年"], &["对", "1.5 倍", "1790", "年"]));
        assert_eq!(p.items.len(), 1);
        let it = &p.items[0];
        assert_eq!((it.q.qtype.as_str(), it.q.title.as_str()), ("single", "徽班进京在 1790 年"));
        assert_eq!(it.q.options, "A. 对\nB. 1.5 倍\nC. 1790\nD. 年");
        assert_eq!(it.opts[1].spot.node, "p3B");
        assert_eq!(p.next.map(|s| s.node).as_deref(), Some("nx"));
        assert!(p.submit.is_none());

        let p = parse(&blocks(4, "填空题", &["中国的首都是____。"], &[]));
        assert_eq!((p.items[0].q.qtype.as_str(), p.items[0].blanks.len()), ("completion", 1));
        let p = parse(&blocks(5, "判断题", &["月球是恒星。"], &["对", "错"]));
        assert_eq!((p.items[0].q.qtype.as_str(), p.items[0].opts.len()), ("judgement", 2));
    }

    #[test]
    fn questions_without_a_number_or_type_are_found_by_their_options() {
        let line = |id: &str, role: &str, text: &str, y: f64| Node {
            rect: [40.0, y, 400.0, 30.0],
            ..n(id, role, text)
        };
        let s = Snapshot {
            nodes: vec![
                line("h", "text", "随堂测验", 0.0),
                line("q1", "text", "光在真空中的速度约为", 100.0),
                line("a", "text", "A3×10^8 m/s", 200.0),
                line("b", "text", "B自主选择", 260.0),
                line("q2", "text", "水在标准大气压下的沸点是", 400.0),
                line("r1", "radio", "50 ℃", 500.0),
                line("r2", "radio", "100 ℃", 560.0),
                line("q3", "text", "月球绕着哪颗行星转", 700.0),
                line("s1", "radio", "", 800.0),
                line("s1t", "text", "地球", 800.0),
                line("s2", "radio", "", 860.0),
                line("s2t", "text", "火星", 860.0),
                line("ok", "button", "提 交", 960.0),
            ],
            ..Default::default()
        };
        let p = parse(&s);
        let got: Vec<(&str, &str)> = p.items.iter().map(|i| (i.q.title.as_str(), i.q.options.as_str())).collect();
        assert_eq!(
            got,
            vec![
                ("光在真空中的速度约为", "A. 3×10^8 m/s\nB. 自主选择"),
                ("水在标准大气压下的沸点是", "A. 50 °C\nB. 100 °C"),
                ("月球绕着哪颗行星转", "A. 地球\nB. 火星"),
            ]
        );
        assert_eq!(p.submit.map(|s| s.node).as_deref(), Some("ok"));
        // words of a page without any question stay words
        let s = Snapshot {
            nodes: vec![line("h", "text", "课程首页", 0.0), line("q", "text", "A 班的公告", 100.0)],
            ..Default::default()
        };
        assert!(parse(&s).items.is_empty());
    }

    #[test]
    fn the_ai_only_says_which_words_belong_together() {
        let s = Snapshot {
            nodes: vec![
                n("h", "text", "第三场"),
                n("q", "text", "京剧形成的标志是"),
                n("x", "text", "◇"),
                n("xt", "text", "徽班进京"),
                n("y", "text", "◆"),
                n("yt", "text", "汉调入京"),
                n("e", "edit", ""),
                n("go", "text", "继续"),
            ],
            ..Default::default()
        };
        assert!(parse(&s).items.is_empty());
        let reply = "好的：```json\n{\"questions\":[{\"type\":\"single\",\"title\":[1],\"options\":[[2,3],[4,5]],\"blanks\":[]},{\"type\":\"completion\",\"title\":[1],\"options\":[],\"blanks\":[6,99]}],\"next\":7,\"submit\":null}\n```";
        let p = parse_sorted(reply, &s);
        assert_eq!(p.items.len(), 2);
        assert_eq!(p.items[0].q.title, "京剧形成的标志是");
        assert_eq!(p.items[0].opts[1].spot.node, "y");
        assert!(p.items[0].q.options.ends_with("汉调入京"), "{}", p.items[0].q.options);
        assert_eq!(p.items[1].blanks.len(), 1);
        assert_eq!(p.next.map(|s| s.node).as_deref(), Some("go"));
        assert!(parse_sorted("没有题目", &s).items.is_empty());
    }

    #[test]
    fn the_picture_says_where_the_field_and_the_next_button_are() {
        let reply = r#"{"questions":[{"type":"completion","title":"4. (1.0分)中国的首都是____。","options":[],"blanks":[[100,400,900,500]]}],"next":[600,800,800,900]}"#;
        let p = parse_vision(reply, [0.0, 0.0, 1000.0, 1000.0]);
        assert_eq!(p.items[0].q.title, "中国的首都是____。");
        let mut it = p.items[0].clone();
        it.answer = Some("北京".into());
        let typed = Action::TypeAt {
            x: 500.0,
            y: 450.0,
            text: "北京".into(),
        };
        assert_eq!(fill_actions(&it), vec![typed]);
        assert_eq!(p.next.map(|s| s.click()), Some(Action::ClickAt { x: 700.0, y: 850.0 }));
    }

    const PLAIN: &[(&str, &str)] = &[
        ("标志性开端", "徽班进京"),
        ("哺乳动物", "鲸#蝙蝠"),
        ("中国的首都", "北京"),
        ("下列说法", "说法二"),
    ];

    const FILL: Options = Options {
        auto_fill: true,
        auto_submit: true,
        order: ORDER,
        by_itself: false,
    };

    fn plain_pages() -> Vec<Snapshot> {
        vec![
            blocks(
                1,
                "单选题",
                &["京剧形成的标志性开端事件是（ ）。"],
                &["徽班进京", "汉调入京", "昆曲改良"],
            ),
            blocks(2, "多选题", &["下列属于哺乳动物的是"], &["鲸", "鲨鱼", "蝙蝠"]),
            // the same words twice, other options
            blocks(3, "单选题", &["下列说法正确的是"], &["说法一", "说法二"]),
            blocks(4, "单选题", &["下列说法正确的是"], &["说法三", "说法二"]),
            blocks(5, "填空题", &["中国的首都是____。"], &[]),
        ]
    }

    #[test]
    fn plain_blocks_are_filled_page_by_page_and_seen_in_the_picture() {
        let _d = data_dir();
        let srv = adapter(PLAIN);
        let t = tiku(&srv);
        let mut fake = Fake::new(plain_pages());
        fake.picture = true;
        // every page is loaded anew: for a moment there is nothing
        fake.loads = 3;
        let mut phases = vec![];
        let sum = run(&mut fake, &t, FILL, &|| false, &mut |v| {
            phases.push(v["phase"].as_str().unwrap_or("").to_string())
        })
        .unwrap();
        assert_eq!(
            (sum.total, sum.found, sum.filled, sum.failed),
            (5, 5, 5, 0),
            "{sum:?} {:?}",
            fake.log
        );
        assert_eq!(fake.on, ["p1A", "p2A", "p2C", "p3B", "p4B"].map(String::from).into());
        assert_eq!(fake.page, 4);
        assert!(phases.contains(&"turning".to_string()));
        assert!(!sum.submitted && sum.message.contains("没找到交卷按钮"), "{}", sum.message);

        // read again: what is ticked already is seen by its colour and stays
        let clicks = fake.log.len();
        fake.page = 1;
        fake.snap = fake.pages[1].clone();
        fake.pages.truncate(2);
        run(&mut fake, &t, FILL, &|| false, &mut |_| {}).unwrap();
        let new: Vec<&Action> = fake.log[clicks..]
            .iter()
            .filter(|a| **a != Action::Click { node: "nx".into() })
            .collect();
        assert!(new.is_empty(), "{new:?}");
    }

    #[test]
    fn without_a_picture_plain_options_are_not_called_filled() {
        let _d = data_dir();
        let srv = adapter(PLAIN);
        let t = tiku(&srv);
        let mut fake = Fake::new(plain_pages()[..1].to_vec());
        fake.pages[0].nodes.push(n("sub", "button", "交卷"));
        fake.snap = fake.pages[0].clone();
        let sum = run(&mut fake, &t, FILL, &|| false, &mut |_| {}).unwrap();
        assert_eq!((sum.total, sum.filled, sum.failed), (1, 0, 0), "{sum:?}");
        assert!(!sum.submitted && fake.submitted == 0 && sum.message.contains("没法确认"), "{sum:?}");
        // a click that changes nothing is said to have failed
        let mut fake = Fake::new(plain_pages()[..1].to_vec());
        fake.picture = true;
        fake.deaf = true;
        let sum = run(&mut fake, &t, FILL, &|| false, &mut |_| {}).unwrap();
        assert_eq!((sum.filled, sum.failed), (0, 1), "{sum:?}");
        assert!(fake.log.iter().any(|a| matches!(a, Action::ClickAt { .. })), "tried like a hand");
    }

    #[test]
    fn a_window_without_elements_is_read_from_its_picture() {
        let _d = data_dir();
        let srv = adapter(PLAIN);
        let t = tiku(&srv);
        let mut fake = Fake::new(plain_pages());
        fake.picture = true;
        fake.blind = true;
        let sum = run(&mut fake, &t, FILL, &|| false, &mut |_| {}).unwrap();
        assert_eq!((sum.total, sum.found, sum.failed), (5, 5, 0), "{sum:?} {:?}", fake.log);
        assert_eq!(fake.on, ["p1A", "p2A", "p2C", "p3B", "p4B"].map(String::from).into());
        assert!(fake.log.iter().any(|a| matches!(a, Action::TypeAt { text, .. } if text == "北京")));
        assert!(!sum.submitted && sum.message.contains("按截图位置"), "{}", sum.message);
    }

    #[test]
    fn a_paged_exam_is_only_handed_in_from_its_first_to_its_last_question() {
        let _d = data_dir();
        let srv = adapter(PLAIN);
        let t = tiku(&srv);
        // 交卷 is on every page
        let go = |from: usize, end: &str, next_on_last: bool| {
            let mut pages = plain_pages()[from..].to_vec();
            for p in &mut pages {
                p.nodes.push(n("sub", "button", "交卷"));
            }
            let last = pages.last_mut().unwrap();
            last.nodes.insert(3, n("at", "text", end));
            if !next_on_last {
                last.nodes.retain(|n| n.id != "nx");
            }
            let mut fake = Fake::new(pages);
            fake.picture = true;
            let sum = run(&mut fake, &t, FILL, &|| false, &mut |_| {}).unwrap();
            assert_eq!(sum.failed, 0, "{sum:?}");
            (fake.submitted, sum.message)
        };
        assert_eq!(go(0, "", false).0, 1);
        assert_eq!(go(0, "5/5", true).0, 1);
        let (submitted, why) = go(0, "", true);
        assert!(submitted == 0 && why.contains("最后一题"), "{why}");
        let (submitted, why) = go(1, "", false);
        assert!(submitted == 0 && why.contains("是从第 2 题开始"), "{why}");
    }

    #[test]
    fn two_looks_at_the_same_picture_are_one_page() {
        let page = |no: usize, o: &[&str]| parse(&blocks(no, "单选题", &["下列说法正确的是（ ）。"], o));
        let a = page(4, &["一年有 13 个月", "地球绕着太阳转"]);
        assert!(alike(&a, &page(4, &["年有 1 3 个月", "地球绕看太阳转"])));
        assert!(!alike(&a, &page(5, &["一年有 13 个月", "地球绕着太阳转"])), "another number");
        let (mut b, mut c) = (page(4, &["水往低处流", "蝙蝠是一种鸟类动物"]), a.clone());
        (b.first, c.first) = (None, None);
        assert!(!alike(&c, &b), "other options");
    }

    /// A page only the AI can split, answered by the same AI: both go through its lanes.
    #[test]
    fn the_ai_sorts_a_page_and_answers_it() {
        let _d = data_dir();
        let srv = crate::testsrv::Server::start(|req| {
            let body: Value = serde_json::from_slice(&req.body).unwrap_or_default();
            let ask = body["messages"]
                .as_array()
                .and_then(|m| m.last())
                .map(|m| m["content"].to_string())
                .unwrap_or_default();
            let reply = if ask.contains("编号 [类型] 文字") {
                r#"{"questions":[{"type":"single","title":[1],"options":[[2,3],[4,5]],"blanks":[]}],"next":null,"submit":null}"#
            } else {
                r#"{"Answer":["汉调入京"]}"#
            };
            crate::testsrv::Reply::json(&json!({"choices": [{"message": {"content": reply}}]}))
        });
        let ini = crate::config::Ini::parse(&format!(
            "[tiku]\nprovider = AI\nendpoint = {}/v1\nkey = k\nmodel = m\nmin_interval_seconds = 3\ncover_rate = 0.8\n",
            srv.origin
        ));
        let t = Tiku::for_screen(&ini);
        let at = |id: &str, text: &str, y: f64| Node {
            rect: [40.0, y, 300.0, 30.0],
            ..n(id, "text", text)
        };
        let mut fake = Fake::new(vec![Snapshot {
            nodes: vec![
                at("h", "第三场 戏曲常识抢答，请在一分钟之内选出你的答案", 0.0),
                at("q", "哪一件事比京剧的形成早，并且和它有直接的关系", 100.0),
                at("p1A", "◇", 200.0),
                at("p1At", "昆曲改良运动在江南各地兴起", 200.0),
                at("p1B", "◆", 300.0),
                at("p1Bt", "汉调入京", 300.0),
            ],
            ..Default::default()
        }]);
        fake.picture = true;
        let started = std::time::Instant::now();
        let sum = run(&mut fake, &t, FILL, &|| false, &mut |_| {}).unwrap();
        assert_eq!((sum.total, sum.found, sum.filled), (1, 1, 1), "{sum:?} {:?}", fake.log);
        assert_eq!(fake.on, ["p1B"].map(String::from).into());
        assert!(
            started.elapsed().as_secs_f64() < 2.0,
            "no pause between the two requests: {:?}",
            started.elapsed()
        );
    }

    #[test]
    fn a_page_without_questions_ends_the_reading_with_what_was_filled() {
        let _d = data_dir();
        // an AI that must not be asked to look at the page after the last question
        let srv = crate::testsrv::Server::start(|req| {
            let body = String::from_utf8_lossy(&req.body).to_string();
            assert!(!body.contains("image_url"), "looked at a picture");
            let none = body.contains("编号 [类型] 文字");
            let reply = if none {
                r#"{"questions":[]}"#
            } else {
                r#"{"Answer":["徽班进京"]}"#
            };
            crate::testsrv::Reply::json(&json!({"choices": [{"message": {"content": reply}}]}))
        });
        let ini = crate::config::Ini::parse(&format!(
            "[tiku]\nprovider = AI\nendpoint = {}/v1\nkey = k\nmodel = m\n",
            srv.origin
        ));
        let t = Tiku::for_screen(&ini);
        let sheet = "答题卡：下面是你的作答情况，请检查每一题是否已经作答，确认没有遗漏以后再离开这个页面，考试时间结束会自动收卷";
        let mut fake = Fake::new(vec![
            plain_pages()[0].clone(),
            Snapshot {
                nodes: vec![n("a", "text", sheet)],
                ..Default::default()
            },
        ]);
        fake.picture = true;
        let sum = run(&mut fake, &t, FILL, &|| false, &mut |_| {}).unwrap();
        assert_eq!((sum.total, sum.filled), (1, 1), "{sum:?}");
        assert!(!sum.submitted && sum.message.contains("没找到交卷按钮"), "{sum:?}");
    }

    #[test]
    fn stopping_leaves_the_rest_alone() {
        let _d = data_dir();
        let srv = adapter(PLAIN);
        let t = tiku(&srv);
        let mut fake = Fake::new(plain_pages());
        fake.picture = true;
        let stop = std::cell::Cell::new(false);
        let sum = run(&mut fake, &t, FILL, &|| stop.get(), &mut |v| {
            if v["items"].as_array().is_some_and(|i| i.len() == 2) {
                stop.set(true);
            }
        })
        .unwrap();
        assert!(!sum.submitted && sum.message.contains("已停止"), "{sum:?}");
        assert_eq!(fake.page, 1);
        assert_eq!(fake.on, ["p1A"].map(String::from).into());
    }

    #[test]
    fn several_answers_are_asked_for_at_the_same_time() {
        let _d = data_dir();
        let srv = crate::testsrv::Server::start(|_| {
            std::thread::sleep(std::time::Duration::from_millis(250));
            crate::testsrv::Reply::json(&json!({"answer": {"bestAnswer": ["二"]}}))
        });
        let t = tiku(&srv);
        let qs: Vec<Question> = (0..8)
            .map(|i| Question {
                title: format!("第几题 {i}"),
                qtype: "shortanswer".into(),
                ..Default::default()
            })
            .collect();
        let started = std::time::Instant::now();
        let mut first = None;
        let mut got = [false; 8];
        t.each_answer(&qs, |answer| {
            let Some((i, a)) = answer else { return };
            first.get_or_insert_with(|| started.elapsed());
            got[i] = a.0.as_deref() == Some("二");
        });
        assert_eq!(got, [true; 8]);
        // one after the other takes 2 s
        assert!(started.elapsed().as_millis() < 1500, "{:?}", started.elapsed());
        assert!(first.is_some_and(|f| f < started.elapsed() / 2 + std::time::Duration::from_millis(200)));
        // kept answers are there at once
        let again = std::time::Instant::now();
        t.each_answer(&qs, |a| assert_eq!(a.and_then(|a| a.1 .0).as_deref(), Some("二")));
        assert!(again.elapsed().as_millis() < 200);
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
                order: ORDER,
                by_itself: false,
            },
            &|| false,
            &mut |_| {},
        )
        .unwrap_err();
        assert!(e.contains("不允许读取"));
        assert!(fake.log.is_empty());
    }

    #[test]
    fn the_order_of_the_ways_is_the_users() {
        use Way::*;
        assert_eq!(order(""), ORDER);
        assert_eq!(order("elements,words,picture"), ORDER);
        assert_eq!(order("picture"), [Picture, Elements, Words]);
        assert_eq!(order(" words , nonsense,words,picture"), [Words, Picture, Elements]);
        // what worked for the page before is not preceded by what did not; the elements cost nothing
        assert_eq!(ways([Picture, Words, Elements], Some(How::Words)), [Words, Elements]);
        assert_eq!(ways([Picture, Elements, Words], Some(How::Sorted)), [Elements, Words]);
        assert_eq!(ways(ORDER, Some(How::Picture)), [Elements, Picture]);
        assert_eq!(ways([Picture, Elements, Words], None), [Picture, Elements, Words]);
    }

    /// The first way that shows questions is used, and one that cannot be used is passed over.
    #[test]
    fn the_first_way_in_the_order_reads_the_page() {
        let _d = data_dir();
        let srv = adapter(ALL);
        let t = tiku(&srv);
        let by = |blind: bool, o: &str| {
            let mut fake = Fake::new(vec![exam()]);
            fake.blind = blind;
            look(&mut fake, &t, order(o), None, &mut |_| {}).map(|(p, how)| (p.items.len(), how))
        };
        assert_eq!(by(false, ""), Ok((5, How::Elements)));
        // no words can be recognised here, and there is no picture: the elements after all
        assert_eq!(by(false, "words,picture"), Ok((5, How::Elements)));
        assert_eq!(by(true, "").map(|r| r.1), Ok(How::Words));
        assert_eq!(by(true, "words,elements").map(|r| r.1), Ok(How::Words));
    }

    /// Only a page with questions to answer begins 自动读题, and only once.
    #[test]
    fn only_new_questions_begin_a_reading() {
        let _d = data_dir();
        let page = |words: &[(&str, &str)]| Snapshot {
            nodes: words
                .iter()
                .enumerate()
                .map(|(i, (role, t))| n(&format!("w{i}"), role, t))
                .collect(),
            ..Default::default()
        };
        let exam = &[
            ("text", "单选题"),
            ("text", "1. 自动读题的虚构题目是（ ）。"),
            ("radio", "A. 甲"),
            ("radio", "B. 乙"),
            ("button", "下一题"),
        ];
        assert!(new_exam(&page(exam)));
        assert!(!new_exam(&page(exam)), "the same page is not read again");
        // a form, an article, marked work, a page without a way on, a page that forbids reading
        let form = &[("text", "1. 你的性别"), ("radio", "男"), ("radio", "女"), ("button", "提交")];
        assert!(!new_exam(&page(form)));
        assert!(!new_exam(&page(&[
            ("text", "单选题怎么做"),
            ("text", "这是一篇文章。"),
            ("button", "下一页")
        ])));
        let other = |last: (&'static str, &'static str)| {
            let mut w = exam.to_vec();
            w[1].1 = "2. 另一道虚构题目是（ ）。";
            w[4] = last;
            page(&w)
        };
        assert!(!new_exam(&other(("text", "正确答案：A"))));
        assert!(!new_exam(&other(("text", "上一题"))));
        assert!(!new_exam(&Snapshot {
            secure: true,
            ..other(("button", "交卷"))
        }));
        assert!(new_exam(&other(("button", "交卷"))));
    }

    /// Begun by itself: the hand-in is announced and can still be stopped.
    #[test]
    fn a_reading_begun_by_itself_counts_down_before_handing_in() {
        let _d = data_dir();
        let srv = adapter(ALL);
        let t = tiku(&srv);
        let opts = Options { by_itself: true, ..FILL };
        let opts = Options { auto_submit: true, ..opts };
        let mut fake = Fake::new(vec![exam()]);
        let mut said = vec![];
        let sum = run(&mut fake, &t, opts, &|| false, &mut |v| {
            said.push(v["phase"].as_str().unwrap_or("").to_string())
        })
        .unwrap();
        assert!(
            sum.submitted && said.iter().filter(|p| *p == "submitting").count() == 5,
            "{sum:?} {said:?}"
        );

        let mut fake = Fake::new(vec![exam()]);
        let stop = std::cell::Cell::new(false);
        let sum = run(&mut fake, &t, opts, &|| stop.get(), &mut |v| {
            if v["phase"] == "submitting" {
                stop.set(true);
            }
        })
        .unwrap();
        assert!(!sum.submitted && sum.filled == 5 && fake.submitted == 0, "{sum:?}");
        assert!(sum.message.contains("没有交卷"), "{sum:?}");
    }

    /// The first look after filling may not show the buttons at the end of the page yet: that is not the last page.
    #[test]
    fn buttons_that_show_late_are_waited_for() {
        struct Late(Fake, usize);
        impl Screen for Late {
            fn snapshot(&mut self) -> Result<Snapshot, String> {
                let mut s = self.0.snapshot()?;
                if !self.0.log.is_empty() && self.1 > 0 {
                    self.1 -= 1;
                    s.nodes.retain(|x| x.id != "nx");
                }
                Ok(s)
            }
            fn act(&mut self, a: &Action) -> Result<(), String> {
                self.0.act(a)
            }
            fn tint(&mut self, areas: &[[f64; 4]]) -> Option<Vec<Vec<u8>>> {
                self.0.tint(areas)
            }
            fn pause(&mut self, _ms: u64) {}
        }
        let _d = data_dir();
        let srv = adapter(PLAIN);
        let t = tiku(&srv);
        let pages = plain_pages();
        let all = pages.len();
        let mut fake = Fake::new(pages);
        fake.picture = true;
        let sum = run(&mut Late(fake, 3), &t, FILL, &|| false, &mut |_| {}).unwrap();
        assert_eq!(sum.total, all, "{sum:?}");
    }

    /// A question that was passed over is noticed by the numbers: nothing is handed in.
    #[test]
    fn a_missing_question_is_not_handed_in() {
        let _d = data_dir();
        let srv = adapter(PLAIN);
        let t = tiku(&srv);
        let opts = Options { auto_submit: true, ..FILL };
        let mut pages = plain_pages();
        let last = pages.last_mut().unwrap();
        last.nodes.retain(|x| x.id != "nx");
        last.nodes.push(n("sub", "button", "交卷"));
        let mut fake = Fake::new(pages.clone());
        fake.picture = true;
        let whole = run(&mut fake, &t, opts, &|| false, &mut |_| {}).unwrap();
        assert!(whole.submitted, "{whole:?}");
        pages.remove(1);
        let mut fake = Fake::new(pages);
        fake.picture = true;
        let sum = run(&mut fake, &t, opts, &|| false, &mut |_| {}).unwrap();
        assert!(!sum.submitted && sum.message.contains("第 2 题"), "{sum:?}");
    }

    /// While a page goes, its question is still there with fewer options: that is not the next one.
    #[test]
    fn a_page_on_its_way_out_is_not_the_next_one() {
        let old = parse(&blocks(
            1,
            "单选题",
            &["京剧形成的标志是（ ）。"],
            &["徽班进京", "汉调入京", "昆曲改良"],
        ));
        let half = parse(&blocks(1, "单选题", &["京剧形成的标志是（ ）。"], &["徽班进京", "汉调入京"]));
        let twin = parse(&blocks(2, "单选题", &["京剧形成的标志是（ ）。"], &["甲", "乙"]));
        let next = parse(&blocks(2, "判断题", &["月球是恒星。"], &["对", "错"]));
        assert!(leaving(&old, &half));
        assert!(!leaving(&old, &twin) && !leaving(&old, &next));
    }
}
