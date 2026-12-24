//! Answer matching: turning an answer text into the
//! option letters / true-false the form wants, and reading 章节检测 result pages.

use once_cell::sync::Lazy;
use rand::seq::{IndexedRandom, SliceRandom};
use rand::Rng;
use regex::Regex;
use std::collections::HashMap;
use unicode_normalization::UnicodeNormalization;

macro_rules! re {
    ($name:ident, $s:expr) => {
        static $name: Lazy<Regex> = Lazy::new(|| Regex::new($s).unwrap());
    };
}

// ------------------------------------------------------------------ difflib

/// `difflib.SequenceMatcher(None, a, b).ratio()`, same algorithm (autojunk included).
pub fn ratio(a: &[char], b: &[char]) -> f64 {
    let total = a.len() + b.len();
    if total == 0 {
        return 1.0;
    }
    2.0 * matching_chars(a, b) as f64 / total as f64
}

fn matching_chars(a: &[char], b: &[char]) -> usize {
    let n = b.len();
    let mut b2j: HashMap<char, Vec<usize>> = HashMap::new();
    for (j, c) in b.iter().enumerate() {
        b2j.entry(*c).or_default().push(j);
    }
    if n >= 200 {
        let ntest = n / 100 + 1;
        b2j.retain(|_, v| v.len() <= ntest);
    }
    let longest = |alo: usize, ahi: usize, blo: usize, bhi: usize| -> (usize, usize, usize) {
        let (mut besti, mut bestj, mut bestsize) = (alo, blo, 0usize);
        let mut j2len: HashMap<usize, usize> = HashMap::new();
        for i in alo..ahi {
            let mut newj2len: HashMap<usize, usize> = HashMap::new();
            if let Some(js) = b2j.get(&a[i]) {
                for &j in js {
                    if j < blo {
                        continue;
                    }
                    if j >= bhi {
                        break;
                    }
                    let k = j.checked_sub(1).and_then(|p| j2len.get(&p)).copied().unwrap_or(0) + 1;
                    newj2len.insert(j, k);
                    if k > bestsize {
                        besti = i + 1 - k;
                        bestj = j + 1 - k;
                        bestsize = k;
                    }
                }
            }
            j2len = newj2len;
        }
        while besti > alo && bestj > blo && a[besti - 1] == b[bestj - 1] {
            besti -= 1;
            bestj -= 1;
            bestsize += 1;
        }
        while besti + bestsize < ahi && bestj + bestsize < bhi && a[besti + bestsize] == b[bestj + bestsize] {
            bestsize += 1;
        }
        (besti, bestj, bestsize)
    };
    let mut queue = vec![(0usize, a.len(), 0usize, n)];
    let mut total = 0;
    while let Some((alo, ahi, blo, bhi)) = queue.pop() {
        let (i, j, k) = longest(alo, ahi, blo, bhi);
        if k > 0 {
            total += k;
            if alo < i && blo < j {
                queue.push((alo, i, blo, j));
            }
            if i + k < ahi && j + k < bhi {
                queue.push((i + k, ahi, j + k, bhi));
            }
        }
    }
    total
}

// ------------------------------------------------------------------ normalisation

static RADICALS: Lazy<HashMap<char, char>> = Lazy::new(|| {
    let pairs = "⻛风⻔门⻋车⻢马⻣骨⻝食⻜飞⻥鱼⻦鸟⻓长⻅见⻆角⻚页⻨麦⻩黄⻬齐⻮齿⻯龙⻰龟⻊足⻁虎⻄西⻉贝⻈讠\
⻑镸⻒镸⻙韦⻗雨⻘青⻤鬼⻧卤⻪黾⻫齐⻭齿⻱龟⺁厂⺇几⺈刀⺊卜⺌小⺍小⺏尢⺒巳⺓幺⺛旡⺝月⺟母⺠民⺣火⺦丬⺨犭⺩王⺫目\
⺬示⺭礻⺮竹⺶羊⺷羊⺸羊⺻聿⺼肉⻃襾⻌辶⻍辶⻎辶⻏阝⻖阝⻟饣";
    let cs: Vec<char> = pairs.chars().collect();
    cs.chunks(2).map(|p| (p[0], p[1])).collect()
});

/// Ordinary characters for disguised ones (radicals, full-width forms).
pub fn normalize_chars(text: &str) -> String {
    let t: String = text.chars().map(|c| *RADICALS.get(&c).unwrap_or(&c)).collect();
    t.nfkc().collect()
}

re!(LEAD_LETTER, r"^[A-Za-z]\s*[.、:：)?）]?\s*");
re!(SPACES, r"\s+");
re!(PUNCT, r#"[，。！？；：,.!?;:()（）\[\]【】"“”‘’\-_/\\|]"#);

pub fn normalize_text(text: &str) -> String {
    let n = normalize_chars(text);
    let n = LEAD_LETTER.replace(&n, "");
    let n = SPACES.replace_all(&n, "");
    let n = PUNCT.replace_all(&n, "");
    n.to_lowercase()
}

pub fn get_option_text(option: &str) -> String {
    LEAD_LETTER.replace(option, "").trim().to_string()
}

pub fn best_option_by_similarity(target: &str, options: &[String], threshold: f64) -> String {
    if target.is_empty() || options.is_empty() {
        return String::new();
    }
    let tn: Vec<char> = normalize_text(target).chars().collect();
    if tn.is_empty() {
        return String::new();
    }
    let threshold = if tn.len() <= 4 {
        threshold.min(crate::rules::f64_or("match.similarity_short", 0.75))
    } else {
        threshold
    };
    let (mut best_letter, mut best) = (String::new(), 0.0f64);
    for option in options {
        let on: Vec<char> = normalize_text(&get_option_text(option)).chars().collect();
        if on.is_empty() {
            continue;
        }
        let score = ratio(&tn, &on);
        if score > best {
            best = score;
            best_letter = option.chars().next().map(String::from).unwrap_or_default();
        }
    }
    if best >= threshold {
        info!(
            "相似度兜底匹配成功: {} (score={:.2}, threshold={:.2})",
            best_letter, best, threshold
        );
        return best_letter;
    }
    String::new()
}

pub fn is_subsequence(a: &str, o: &str) -> bool {
    let o = normalize_chars(o).to_lowercase();
    let mut it = o.chars();
    normalize_chars(a).to_lowercase().chars().all(|c| it.any(|x| x == c))
}

// ------------------------------------------------------------------ cutting

const CUT_CHARS: [char; 19] = [
    '\n', ',', '，', '|', '\r', '\t', '#', '*', '-', '_', '+', '@', '~', '/', '\\', '.', '&', ' ', '、',
];

/// Split a multi-part answer / option list on the first separator it contains.
pub fn cut(answer: &str) -> Option<Vec<String>> {
    for ch in CUT_CHARS {
        if !answer.contains(ch) {
            continue;
        }
        let res: Vec<String> = answer
            .split(ch)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .collect();
        if !res.is_empty() {
            return Some(res);
        }
    }
    let s = answer.trim();
    if s.is_empty() {
        None
    } else {
        Some(vec![s.to_string()])
    }
}

pub fn multi_cut(answer: &str) -> Option<Vec<String>> {
    let r = cut(answer);
    if r.is_none() {
        warn!("未能从网页中提取题目信息, 以下为相关信息：\n\t{}\n", answer);
        warn!("未能正确提取题目选项信息! 请反馈并提供以上信息");
    }
    r
}

re!(CLEAN_RES, r"^[A-Za-z]\s*[.、:：)?）]?\s*|[.,!?;:，。！？；：]");

pub fn clean_res(items: &[String]) -> Vec<String> {
    items
        .iter()
        .map(|c| {
            if c.chars().count() > 1 {
                CLEAN_RES.replace_all(c, "").trim().to_string()
            } else {
                c.trim().to_string()
            }
        })
        .collect()
}

re!(OPTION_LETTER, r"^([A-Za-z])(?:\s*[.．、:：)）]\s+|\s+|[.．、:：)）])");

/// An option's text or an answer without what the same text may end in; look-alike characters are
/// made the same. The rest counts ("1.5" is not "15", "KB" is not "B").
fn plain_end(s: &str) -> String {
    let t = normalize_chars(s.trim());
    t.trim_end_matches(['。', '.', ',', ';', '!', '、', ' ']).to_string()
}

/// The same, and without its spaces.
fn tidy(s: &str) -> String {
    plain_end(s).chars().filter(|c| !c.is_whitespace()).collect()
}

/// The letter of the one option whose whole text is this answer (as it was given, before anything
/// is removed from it), with or without an option letter in front. `several`: the answer may name
/// more than one option, so spaces in it may separate them ("C D").
fn option_with_text(answer: &str, options: &[String], several: bool) -> Option<String> {
    let parts: Vec<(String, &str)> = options
        .iter()
        .filter_map(|o| OPTION_LETTER.captures(o).map(|c| (c[1].to_string(), o[c[0].len()..].trim())))
        .filter(|(_, text)| !text.is_empty())
        .collect();
    let only = |same: &dyn Fn(&str) -> bool| -> Option<String> {
        let mut hits = parts.iter().filter(|(_, text)| same(text));
        match (hits.next(), hits.next()) {
            (Some((letter, _)), None) => Some(letter.clone()),
            _ => None,
        }
    };
    type Form = fn(&str) -> String;
    let forms: &[Form] = if several { &[plain_end] } else { &[plain_end, tidy] };
    let same = |a: &str, text: &str, form: &Form| {
        let a = form(a);
        !a.is_empty() && form(text) == a
    };
    re!(LEAD, r"^(?:参考|正确)?答案(?:是|为)?\s*[:：]\s*");
    re!(BRACKETS, r"^[（(\[【]\s*([A-Za-z])\s*[）)\]】]\s*");
    let given = answer.trim();
    let a = LEAD.find(given).map_or(given, |m| given[m.end()..].trim());
    if let Some(letter) = only(&|text| text == given).or_else(|| only(&|text| text == a)) {
        return Some(letter);
    }
    let bare = BRACKETS
        .captures(a)
        .or_else(|| OPTION_LETTER.captures(a))
        .map(|c| (c[1].to_string(), a[c[0].len()..].trim()));
    // "C D" may name two options
    let letter = |rest: &str| parts.iter().any(|(l, _)| l.eq_ignore_ascii_case(rest));
    let bare = bare.filter(|(_, rest)| !several || !letter(rest));
    // the option's own line, copied with its letter ("A B型" is not "AB型")
    if let Some((letter, rest)) = &bare {
        let own = |(l, text): &&(String, &str)| l.eq_ignore_ascii_case(letter) && forms.iter().any(|f| same(rest, text, f));
        if let Some((l, _)) = parts.iter().find(own) {
            return Some(l.clone());
        }
    }
    let find = |a: &str| forms.iter().find_map(|f| only(&|text| same(a, text, f)));
    // "A little" is the option "a little", not option A, "little"
    let full = find(a).or_else(|| only(&|text| !plain_end(a).is_empty() && plain_end(text).to_lowercase() == plain_end(a).to_lowercase()));
    let rest = bare.and_then(|(_, rest)| only(&|text| text == rest).or_else(|| find(rest)));
    match (full, rest) {
        (Some(x), Some(y)) if x != y => None,
        (x, y) => x.or(y),
    }
}

/// The option an answer names by nothing but its letter: "B", "B.", "（B）".
fn option_with_letter(answer: &str, options: &[String]) -> Option<String> {
    let a = tidy(answer);
    let a = a.trim_matches(['(', ')', '[', ']', '【', '】', ':']);
    options
        .iter()
        .filter_map(|o| OPTION_LETTER.captures(o).map(|c| c[1].to_string()))
        .find(|letter| letter == a)
}

/// The option that is exactly this answer, by its text or by its letter. Looked at before
/// containment: "1" is also contained in "A 10", and "B" in "A Bob". None when the two disagree
/// ("B" with the options "A E / B H / C B"): then the older rules decide.
fn exact_option(answer: &str, options: &[String], several: bool) -> Option<String> {
    match (option_with_text(answer, options, several), option_with_letter(answer, options)) {
        (Some(text), Some(letter)) if text != letter => None,
        (text, letter) => text.or(letter),
    }
}

/// The options of an answer that names several, when some separator cuts it into options that are
/// all exactly there, by text or all by letter ("1.5、2.5" is not cut at its dots).
fn exact_options(answer: &str, options: &[String]) -> Option<Vec<String>> {
    for sep in ['\n', '#', '|', ';', '；', '\t', ',', '，', '、', ' '] {
        let pieces: Vec<&str> = answer.split(sep).map(str::trim).filter(|s| !s.is_empty()).collect();
        if pieces.len() < 2 {
            continue;
        }
        let all = |f: &dyn Fn(&str) -> Option<String>| pieces.iter().map(|p| f(p)).collect::<Option<Vec<String>>>();
        let texts = all(&|p| option_with_text(p, options, false));
        let letters = all(&|p| option_with_letter(p, options));
        match (texts, letters) {
            (Some(t), Some(l)) if t != l => return None,
            (None, None) => {}
            (t, l) => return t.or(l),
        }
    }
    None
}

/// An answer `check_answer` turns down although it is one of this question's options: "0" or "1"
/// where the options are numbers, or one option with "、" in it ("点面结合、标本兼治", upstream #631).
pub fn is_an_option(answer: &str, qtype: &str, options: &str) -> bool {
    if !matches!(qtype, "single" | "multiple") || options.is_empty() || answer.trim().is_empty() {
        return false;
    }
    // several lines are several answers, no answer to a 单选题
    let lines = answer.trim().contains('\n');
    if !lines && multi_cut(options).is_some_and(|o| option_with_text(answer, &o, qtype == "multiple").is_some()) {
        return true;
    }
    // several letters ("A、B") are no answer to a 单选题
    let letters = answer.split('、').all(|p| p.trim().chars().count() <= 1);
    qtype == "single"
        && answer.contains('、')
        && !letters
        && check_single(&answer.replace('、', ""))
        && !choice_letters(options, answer, false, crate::rules::f64_or("match.similarity", 0.8)).is_empty()
}

/// The option letters an answer picks (single: one letter, multiple: sorted, no repeats): the text
/// is matched to an option by containment, else by similarity. Empty when nothing matches.
pub fn choice_letters(options: &str, res: &str, multiple: bool, similarity: f64) -> String {
    let Some(options) = multi_cut(options) else { return String::new() };
    let pick = |a: &str| -> String {
        if let Some(letter) = exact_option(a, &options, false) {
            return letter;
        }
        let cleaned = clean_res(&[a.to_string()]).concat();
        match options.iter().find(|o| is_subsequence(&cleaned, o)) {
            Some(o) => o.chars().take(1).collect(),
            None => best_option_by_similarity(&cleaned, &options, similarity),
        }
    };
    if multiple {
        // one option may hold a separator itself
        if !res.trim().contains('\n') {
            if let Some(letter) = exact_option(res, &options, true) {
                return letter;
            }
        }
        let list = match exact_options(res, &options) {
            Some(letters) => letters,
            None => match multi_cut(res) {
                Some(list) => list.iter().map(|a| pick(a)).collect(),
                None => return String::new(),
            },
        };
        let mut letters: Vec<char> = list.concat().chars().collect();
        letters.sort();
        letters.dedup();
        letters.into_iter().collect()
    } else {
        pick(res)
    }
}

// ------------------------------------------------------------------ answer checks

pub const TRUE_WORDS: [&str; 9] = ["true", "t", "1", "对", "正确", "√", "是", "yes", "y"];
pub const FALSE_WORDS: [&str; 11] = ["false", "f", "0", "错", "错误", "×", "否", "no", "n", "不对", "不正确"];

pub fn check_single(answer: &str) -> bool {
    let text = answer.trim();
    if text.is_empty() {
        return false;
    }
    for sep in ["\n", "|", "#", "\t", "\r", "、"] {
        if text.split(sep).filter(|p| !p.trim().is_empty()).count() > 1 {
            return false;
        }
    }
    true
}

pub fn check_multiple(answer: &str) -> bool {
    cut(answer).is_some_and(|v| !v.is_empty())
}

/// 1 true, 0 false, -1 neither.
pub fn check_judgement(answer: &str, true_list: &[String], false_list: &[String]) -> i32 {
    let v = answer.trim().to_lowercase();
    if TRUE_WORDS.contains(&v.as_str()) || true_list.iter().any(|x| x.to_lowercase() == v) {
        1
    } else if FALSE_WORDS.contains(&v.as_str()) || false_list.iter().any(|x| x.to_lowercase() == v) {
        0
    } else {
        -1
    }
}

pub fn check_answer(answer: &str, qtype: &str, true_list: &[String], false_list: &[String], skip: bool) -> bool {
    if skip {
        return true;
    }
    match qtype {
        "single" => check_single(answer) && check_judgement(answer, true_list, false_list) == -1,
        "multiple" => check_multiple(answer) && check_judgement(answer, true_list, false_list) == -1,
        "completion" => !answer.is_empty(),
        "judgement" => check_judgement(answer, true_list, false_list) != -1,
        _ => true,
    }
}

// ------------------------------------------------------------------ random answers

pub fn random_answer(options: &str, qtype: &str) -> String {
    let mut answer = String::new();
    if options.is_empty() {
        return answer;
    }
    let mut rng = rand::rng();
    match qtype {
        "multiple" => {
            debug!("当前选项列表[cut前] -> {}", options);
            let list = multi_cut(options);
            debug!("当前选项列表[cut后] -> {:?}", list);
            let Some(list) = list.filter(|l| !l.is_empty()) else {
                error!("选项为空, 未能正确提取题目选项信息! 请反馈并提供以上信息");
                return answer;
            };
            let n = list.len();
            let count = if n <= 1 {
                n
            } else {
                let max = n.min(4);
                let min = n.min(2);
                let weights: Vec<f64> = match max {
                    2 => vec![1.0],
                    3 => vec![0.3, 0.7],
                    4 => vec![0.1, 0.5, 0.4],
                    5 => vec![0.1, 0.4, 0.3, 0.2],
                    _ => vec![0.3, 0.4, 0.3],
                };
                let counts: Vec<usize> = (min..=max).collect();
                let weights: Vec<f64> = weights.into_iter().take(counts.len()).collect();
                let sum: f64 = weights.iter().sum();
                let mut x = rng.random::<f64>() * sum;
                let mut pick = *counts.last().unwrap();
                for (c, w) in counts.iter().zip(weights.iter()) {
                    if x < *w {
                        pick = *c;
                        break;
                    }
                    x -= w;
                }
                pick
            };
            let mut chosen: Vec<&String> = list.iter().collect();
            chosen.shuffle(&mut rng);
            let mut letters: Vec<char> = chosen.into_iter().take(count).filter_map(|o| o.chars().next()).collect();
            letters.sort();
            answer = letters.into_iter().collect();
        }
        "single" => {
            let opts: Vec<&str> = options.split('\n').collect();
            answer = opts
                .choose(&mut rng)
                .and_then(|o| o.chars().next())
                .map(String::from)
                .unwrap_or_default();
        }
        "judgement" => {
            answer = if rng.random::<bool>() { "true".into() } else { "false".into() };
        }
        _ => {}
    }
    info!("随机选择 -> {}", answer);
    answer
}

// ------------------------------------------------------------------ result pages

re!(VIEW_NUM, r#"viewNum">第(\d+)次"#);
re!(VIEW_SCORE, r#"viewScore">([\d.]+)分"#);

pub fn parse_work_record_list(html: &str) -> Vec<(i64, f64)> {
    let times: Vec<String> = VIEW_NUM.captures_iter(html).map(|c| c[1].to_string()).collect();
    let mut scores: Vec<String> = VIEW_SCORE.captures_iter(html).map(|c| c[1].to_string()).collect();
    if times.len() != scores.len() {
        warn!("作答记录次数/成绩数量不匹配({}/{}), 成绩按0处理", times.len(), scores.len());
        scores = vec!["0".into(); times.len()];
    }
    times
        .iter()
        .zip(scores.iter())
        .filter_map(|(t, s)| Some((t.parse().ok()?, s.parse().ok()?)))
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordQuestion {
    pub id: String,
    pub title: String,
    pub type_label: String,
    pub my_answer: String,
    pub correct_answer: String,
    pub correct: Option<bool>,
    pub parse_ok: bool,
}

re!(QBLOCK_START, r#"<div class="TiMu[^"]*singleQuesId" data="(\d+)"[^>]*>"#);
re!(TITLE_RE, r#"(?s)newZy_TItle">(.*?)</span>(.*?)</div>"#);
re!(TAGS, r"<[^>]+>");
re!(MARK_DUI, r#"class="[^"]*marking_dui"#);
re!(MARK_CUO, r#"class="[^"]*marking_(?:cuo|bandui)"#);

fn extract_answer(block: &str, label: &str) -> Option<String> {
    let l = regex::escape(label);
    let pats = [
        format!(r#"(?s){l}[:：]</span>\s*<div class="fl answerCon">\s*(.*?)\s*</div>"#),
        format!(r#"(?s){l}[:：]\s*</span>\s*<div[^>]*class="[^"]*answerCon[^"]*"[^>]*>\s*(.*?)\s*</div>"#),
        format!(r#"(?s){l}[:：]\s*</span>\s*<span[^>]*>\s*(.*?)\s*</span>"#),
    ];
    for p in pats {
        if let Some(m) = Regex::new(&p).ok()?.captures(block) {
            return Some(TAGS.replace_all(&m[1], "").trim().to_string());
        }
    }
    None
}

pub fn parse_work_record_detail(html: &str) -> Vec<RecordQuestion> {
    // <div class="TiMu…singleQuesId" data="(\d+)"…>(.*?)(?=<div class="TiMu|$)
    let starts: Vec<(usize, usize, String)> = QBLOCK_START
        .captures_iter(html)
        .map(|c| {
            let m = c.get(0).unwrap();
            (m.start(), m.end(), c[1].to_string())
        })
        .collect();
    let mut out = Vec::new();
    let mut search_from = 0usize;
    for (start, body_start, id) in starts {
        if start < search_from {
            continue;
        }
        let rest = &html[body_start..];
        let end = rest.find("<div class=\"TiMu").map(|p| body_start + p).unwrap_or(html.len());
        search_from = end;
        let block = &html[body_start..end];
        let (type_label, title) = match TITLE_RE.captures(block) {
            Some(m) => (
                TAGS.replace_all(&m[1], "").trim().to_string(),
                TAGS.replace_all(&m[2], "").to_string(),
            ),
            None => (String::new(), String::new()),
        };
        let title = SPACES.replace_all(&title, " ").trim().to_string();
        let my = extract_answer(block, "我的答案");
        let right = extract_answer(block, "正确答案");
        let correct = if MARK_DUI.is_match(block) {
            Some(true)
        } else if MARK_CUO.is_match(block) {
            Some(false)
        } else {
            None
        };
        out.push(RecordQuestion {
            id,
            title,
            type_label,
            parse_ok: my.is_some() && (right.is_some() || correct.is_some()),
            my_answer: my.unwrap_or_default(),
            correct_answer: right.unwrap_or_default(),
            correct,
        });
    }
    out
}

re!(ANS_LEAD, r"^[A-Z][.、:：)?）]");
re!(ALNUM_UP, r"^[A-Z0-9]+$");

pub fn normalize_answer_text(ans: &str) -> String {
    let s = SPACES.replace_all(ans, "").to_uppercase();
    const T: [&str; 9] = ["TRUE", "T", "1", "对", "正确", "√", "是", "YES", "Y"];
    const F: [&str; 12] = ["FALSE", "F", "0", "错", "错误", "×", "X", "否", "NO", "N", "不对", "不正确"];
    if T.contains(&s.as_str()) {
        return "TRUE".into();
    }
    if F.contains(&s.as_str()) {
        return "FALSE".into();
    }
    if ALNUM_UP.is_match(&s) {
        return s;
    }
    let s = ANS_LEAD.replace(&s, "");
    PUNCT_ANS.replace_all(&s, "").to_string()
}
re!(PUNCT_ANS, r#"[，。、！？；：,.!?;:()（）\[\]【】"“”‘’\-_/\\|]"#);

/// The 章节检测 page is the marked (已批阅) view.
pub fn is_graded_work_page(url: &str, html: &str) -> bool {
    if url.contains("selectWorkQuestionYiPiYue") {
        return true;
    }
    static MARKED: Lazy<Regex> = Lazy::new(|| Regex::new(r#"class="[^"]*(?:myAnswerBx|marking_(?:dui|cuo|bandui))"#).unwrap());
    static FILL: Lazy<Regex> = Lazy::new(|| Regex::new(r#"name="answer\d+""#).unwrap());
    MARKED.is_match(html) && !FILL.is_match(html)
}

pub const WORK_SUBMITTED_MARKS: [&str; 7] = ["待批阅", "已批阅", "已提交", "已完成", "本次成绩", "最终成绩", "查看作答记录"];
pub const WORK_CLOSED_MARKS: [&str; 9] = [
    "已截止",
    "已过期",
    "截止时间已过",
    "作答时间已结束",
    "不在作答时间",
    "未开始",
    "未到开始时间",
    "不允许作答",
    "已关闭",
];

/// 超星's "操作异常，请输入图片中的验证码" page, sent instead of whatever was asked for (after a
/// redirect, so the final address tells; the form's address is on the page too).
pub fn is_captcha_page(url: &str, html: &str) -> bool {
    url.contains("antispiderShowVerify") || html.contains("processVerify.ac")
}

/// Why a submission was refused, as one of a few fixed names: what the statistics count (never
/// the message itself), and what is worth trying again. "closed" (too late, no attempts left)
/// never gets better by sending it again, so only messages that clearly say so count as that:
/// "登录已过期" and "请求次数已达上限，请稍后再试" pass.
pub fn refusal_kind(msg: &str) -> &'static str {
    let has = |marks: &[&str]| marks.iter().any(|m| msg.contains(m));
    let no_attempts = has(&["没有作答机会", "没有答题机会"])
        || (has(&["作答次数", "答题次数", "提交次数", "重做次数"]) && has(&["用完", "用尽", "超过", "超出", "上限", "已达"]));
    // a signature or a connection can also be "已过期" / "已关闭"
    let closed = WORK_CLOSED_MARKS.iter().chain(&["已结束"]).any(|m| {
        msg.contains(m)
            && (!matches!(*m, "已过期" | "已关闭" | "已结束") || has(&["作业", "测验", "检测", "考试", "作答", "答题", "提交时间"]))
    });
    if has(&["登录", "登陆"]) {
        "login"
    } else if has(&["频繁", "过快", "太快", "稍后"]) {
        "busy"
    } else if closed || no_attempts {
        "closed"
    } else if has(&["已提交", "已经提交", "重复提交", "已批阅"]) {
        "submitted"
    } else if has(&["人脸", "验证"]) {
        "verify"
    } else if has(&["权限", "不在班级", "没有加入"]) {
        "access"
    } else if has(&["参数", "无效", "非法"]) {
        "param"
    } else {
        "other"
    }
}

/// An HTTP status that is not 200, as a fixed name for the statistics.
pub fn status_kind(status: u16) -> &'static str {
    match status {
        401 => "http401",
        403 => "http403",
        404 => "http404",
        429 => "http429",
        500..=599 => "http5xx",
        _ => "http_other",
    }
}

/// The answer of a 填空题 for each of its `n` blanks. One blank takes the whole answer (it may
/// hold commas or "#"). Several: AI and question banks separate them by lines, "；", "|", wide gaps,
/// commas or "#". The strongest separator in the answer counts, the weaker ones then belong to the
/// words ("1,000\n2,000"), unless it gives too few parts: then all of them at once, or "、". Words are
/// not cut at a single space ("New York"), Chinese ones are.
pub fn split_blanks(answer: &str, n: usize) -> Vec<String> {
    let answer = answer.trim();
    if n <= 1 {
        return vec![answer.to_string()];
    }
    re!(MIXED, r"[;；,，\n|]+|\s{2,}");
    re!(GAP, r"\s{2,}");
    // what stands between two answers is no part of them
    let end = |c: char| c.is_whitespace() || [';', '；', ',', '，', '|'].contains(&c);
    let parts = |p: Vec<&str>| -> Vec<String> {
        p.iter()
            .map(|p| p.trim_matches(end).to_string())
            .filter(|p| !p.is_empty())
            .collect()
    };
    let by = |seps: &[char]| parts(answer.split(seps).collect());
    let strong = [by(&['\n']), by(&[';', '；']), by(&['|']), parts(GAP.split(answer).collect())];
    let strong = strong.into_iter().find(|p| p.len() > 1);
    let weak = strong.is_none();
    let commas = by(&[',', '，']);
    let mixed = parts(MIXED.split(answer).collect());
    // "C#，F#": there the "#" belongs to the words
    let raw: Vec<&str> = answer.split('#').filter(|p| !p.trim().is_empty()).collect();
    let word = answer.starts_with('#') || answer.ends_with('#') || raw.iter().any(|p| p.starts_with(['，', ',', '、', ' ']));
    let hash = if weak && !word { parts(raw) } else { vec![] };
    let stops = if weak && mixed.len() < n { by(&['、']) } else { vec![] };
    let words = by(&[' ', '\u{3000}', '\t']);
    let chinese = |w: &String| w.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
    let words = if mixed.len() < 2 && words.iter().all(chinese) {
        words
    } else {
        vec![]
    };

    let more = [strong.unwrap_or_default(), commas];
    let exact = [&more[0], &more[1], &mixed, &hash, &stops, &words];
    // more parts than blanks: the first ones
    let first = more.iter().find(|p| p.len() > 1).filter(|p| p.len() > n);
    let mut found = first
        .filter(|_| !weak)
        .or_else(|| {
            exact
                .iter()
                .find(|p| p.len() == n && (weak || !std::ptr::eq(**p, &more[1])))
                .copied()
        })
        .or(first)
        .or_else(|| [&mixed, &hash, &stops, &words].into_iter().find(|p| p.len() > 1))
        .cloned()
        .unwrap_or_else(|| vec![answer.to_string()]);
    found.resize(n, String::new());
    found
}

/// A 章节检测 page without questions: "submitted", "closed", "empty", or "" (a real error).
pub fn classify_empty_work_page(status: u16, text: &str) -> &'static str {
    if status != 200 {
        return "";
    }
    if WORK_SUBMITTED_MARKS.iter().any(|m| text.contains(m)) {
        "submitted"
    } else if WORK_CLOSED_MARKS.iter().any(|m| text.contains(m)) {
        "closed"
    } else {
        "empty"
    }
}

#[cfg(test)]
mod tests {
    //! Classifying pages without questions, and graded pages.
    use super::*;

    const GRADED: &str = r#"<div class="TiMu newTiMu singleQuesId" data="1"><div class="Zy_TItle"><span class="newZy_TItle">【单选题】</span>题</div><div class="newAnswerBx"><div class="myAnswerBx"><span class="answerFont">我的答案：</span><div class="fl answerCon">C</div><div class="CorrectOrNot"><span class="marking_dui"></span></div></div></div></div>"#;
    const FILLABLE: &str = r#"<form><div class="TiMu singleQuesId" data="1"></div><input type="hidden" name="answer1" value=""></form>"#;

    /// Upstream #631: a right single-choice answer with "、" in its text was thrown away and a random
    /// option taken; so was the answer "1" to a question whose options are numbers.
    #[test]
    fn an_answer_that_is_an_option_is_kept() {
        let kept = |a: &str, t: &str, o: &str| check_answer(a, t, &[], &[], false) || is_an_option(a, t, o);
        const LONG: &str = "A 坚持独立负责、不参与国际组织的活动\nB 坚持党的领导\nC 对外开放";
        assert!(kept("坚持独立负责、不参与国际组织的活动。", "single", LONG));
        assert!(
            kept("坚持独立负责、不参与国际组织活动", "single", LONG),
            "one word less is still that option"
        );
        assert!(kept("1", "single", "A 10\nB 1") && kept("0", "multiple", "A 0\nB 1"));
        assert!(kept("对", "single", "A 对\nB 错"));
        // not one of the options: as before, the next source is asked
        assert!(!kept("1", "single", "A 甲\nB 乙") && !kept("对", "single", LONG));
        assert!(
            !kept("A、B", "single", LONG) && !kept("A、 B、C", "single", LONG),
            "several letters"
        );
        assert!(!kept("苹果、香蕉", "single", "A 苹果\nB 香蕉"), "two options at once");
        assert!(!kept("第一\n第二", "single", "A 第一\nB 第二"));
        assert!(!kept("1\n2", "single", "A 12\nB 3"));
        assert!(!kept("", "single", LONG) && !kept("1", "single", ""));
    }

    #[test]
    fn an_option_that_is_exactly_the_answer_wins() {
        let pick = |options: &str, a: &str| choice_letters(options, a, false, 0.8);
        assert_eq!(pick("A 10\nB 1\nC 0", "1"), "B");
        assert_eq!(pick("A Bob\nB Alice", "B"), "B");
        assert_eq!(pick("A.尊重自然\nB.尊重自然、保护自然", "尊重自然、保护自然"), "B");
        assert_eq!(pick("A 二\nB 四", "四"), "B");
        assert_eq!(choice_letters("A 1\nB 10\nC 0", "1\n0", true, 0.8), "AC");
        assert_eq!(choice_letters("A 甲、乙\nB 甲\nC 乙", "甲、乙", true, 0.8), "A");
        assert_eq!(choice_letters("A C\nB D\nC E\nD F", "C\nD", true, 0.8), "AB");
        // options that are not lettered are still matched by their text
        assert_eq!(pick("对\n错", "错"), "错");
        // an answer with its letter: the text counts, options may be in another order
        assert_eq!(pick("A 上海\nB 北京", "B. 上海"), "A");
        assert_eq!(pick("A 点面结合、标本兼治\nB 点面结合", "点面结合。"), "B");
        // the letter and the text name two options: decided as it always was
        assert_eq!(pick("A E\nB H\nC B", "B"), "B");
        assert_eq!(pick("A mA\nB A\nC V", "A."), "A");
        assert_eq!(pick("A 甲\nB 乙", "（B）"), "B");
        // an option's own line, and a text that only looks as if it began with a letter
        assert_eq!(pick("A B型\nB A型\nC AB型", "A B型"), "A");
        assert_eq!(pick("A a little\nB little\nC a few", "A little"), "A");
        assert_eq!(pick("A take off\nB takeoff", "takeoff."), "B");
        assert_eq!(pick("A a few\nB few", "答案：a few"), "A");
        assert_eq!(pick("A 1.5\nB 15", "（A）1.5"), "A");
        let several = |options: &str, a: &str| choice_letters(options, a, true, 0.8);
        assert_eq!(several("A 1.5\nB 2.5\nC 1\nD 5", "1.5、2.5"), "AB");
        assert_eq!(several("A 1.5\nB 5\nC 1\nD 15", "1.5。"), "A");
        assert_eq!(several("A C++\nB C#\nC Java\nD Python", "C++、C#"), "AB");
        assert_eq!(several("A 甲，乙\nB 甲\nC 丙，丁\nD 戊", "甲，乙#丙，丁"), "AC");
        assert_eq!(several("A 甲\nB 乙\nC 丙", "A、C"), "AC");
        assert_eq!(
            several("A C\nB D\nC E\nD F", "C D"),
            choice_letters("A C\nB D\nC E\nD F", "C\nD", true, 0.8)
        );
    }

    /// Every option is its own answer, also where dots, signs and Latin letters are all that tell
    /// the options apart (the answer used to be compared after these were taken out of it).
    #[test]
    fn every_option_is_found_by_its_own_text() {
        for options in [
            "1.5|15|150|0.15",
            "KB|MB|GB|TB",
            "AB型|B型|A型|O型",
            "kg|g|mg|t",
            "mm|cm|m|km",
            "SRAM|DRAM|ROM|RAM",
            "AC|DC|AB|BC",
            "n-1|n|n+1|-1",
            "HTTP|TTP|FTP|TP",
            "x=1|x=-1|=1|x=0",
            ".5|5|0.5|50",
            "i++|++i|i+1|i",
            "a[0]|a(0)|a0|a",
            "<p>|</p>|<P/>|p",
            "3:2|32|2:3|23",
            "是。|是？|是|不是",
        ] {
            let list: Vec<&str> = options.split('|').collect();
            for sep in [" ", ".", ". ", "、"] {
                let text: Vec<String> = list.iter().zip('A'..).map(|(t, l)| format!("{l}{sep}{t}")).collect();
                let text = text.join("\n");
                for (t, l) in list.iter().zip('A'..) {
                    assert_eq!(choice_letters(&text, t, false, 0.8), l.to_string(), "{t} in {text:?}");
                }
            }
        }
    }

    #[test]
    fn blanks_get_their_own_answer() {
        assert_eq!(split_blanks("extends Thread\nt.start()", 2), ["extends Thread", "t.start()"]);
        assert_eq!(split_blanks("one#two#three", 3), ["one", "two", "three"]);
        assert_eq!(split_blanks("北京；上海", 2), ["北京", "上海"]);
        assert_eq!(split_blanks("北京，上海", 2), ["北京", "上海"]);
        assert_eq!(split_blanks("北京 上海", 2), ["北京", "上海"]);
        assert_eq!(
            split_blanks("实事求是、群众路线、独立自主", 3),
            ["实事求是", "群众路线", "独立自主"]
        );
        assert_eq!(split_blanks("a, b；c", 2), ["a, b", "c"], "the separator that fits the count");
        assert_eq!(split_blanks("1,000\n2,000", 2), ["1,000", "2,000"]);
        assert_eq!(
            split_blanks("C# and foo#bar, baz", 1),
            ["C# and foo#bar, baz"],
            "one blank: as it is"
        );
        // several separators at once
        assert_eq!(split_blanks("甲，乙；丙", 3), ["甲", "乙", "丙"]);
        assert_eq!(split_blanks("中国\n北京，上海", 3), ["中国", "北京", "上海"]);
        assert_eq!(split_blanks("a, b\nc, d", 4), ["a", "b", "c", "d"]);
        // words stay whole
        assert_eq!(split_blanks("New York", 2), ["New York", ""]);
        assert_eq!(split_blanks("look forward to", 2), ["look forward to", ""]);
        assert_eq!(split_blanks("C#；Java", 2), ["C#", "Java"]);
        assert_eq!(split_blanks("C#，F#", 2), ["C#", "F#"]);
        assert_eq!(split_blanks("only", 3), ["only", "", ""]);
        assert_eq!(split_blanks("a\nb\nc", 2), ["a", "b"]);
        assert_eq!(split_blanks("", 2), ["", ""]);
        // what separates two answers belongs to neither
        assert_eq!(split_blanks("50%；3.14；1；", 3), ["50%", "3.14", "1"]);
        assert_eq!(split_blanks("北京，\n上海，天津，", 2), ["北京", "上海，天津"]);
        // "、" and spaces inside an answer, another separator between them, more answers than blanks
        assert_eq!(split_blanks("民主、文明；法治；自由、平等", 2), ["民主、文明", "法治"]);
        assert_eq!(split_blanks("马克思 恩格斯\n列宁\n毛泽东 思想", 2), ["马克思 恩格斯", "列宁"]);
        assert_eq!(split_blanks("#define  #  main", 2), ["#define", "#"]);
        assert_eq!(split_blanks("Hello, world#Yes, I do", 2), ["Hello, world", "Yes, I do"]);
    }

    #[test]
    fn refusals_have_fixed_names() {
        assert_eq!(refusal_kind("作答时间已结束"), "closed");
        assert_eq!(refusal_kind("作答次数已用完"), "closed");
        assert_eq!(refusal_kind("该作业已截止，不能提交"), "closed");
        assert_eq!(refusal_kind("超过提交次数上限"), "closed");
        // these may work a moment later
        assert_eq!(refusal_kind("登录已过期，请重新登录"), "login");
        assert_eq!(refusal_kind("请求次数已达上限，请稍后再试"), "busy");
        assert_eq!(refusal_kind("请求次数已达上限"), "other");
        assert_eq!(refusal_kind("签名已过期"), "other");
        assert_eq!(refusal_kind("连接已关闭，请重试"), "other");
        assert_eq!(refusal_kind("该测验已过期"), "closed");
        assert_eq!(refusal_kind("提交失败，请在截止时间前重新提交"), "other");
        assert_eq!(refusal_kind("请勿重复提交"), "submitted");
        assert_eq!(refusal_kind("操作过于频繁，请稍后再试"), "busy");
        assert_eq!(refusal_kind("无效的参数"), "param");
        assert_eq!(refusal_kind("提交失败"), "other");
        assert_eq!(refusal_kind(""), "other");
        for k in ["closed", "submitted", "busy", "verify", "login", "access", "param", "other", "page"] {
            assert!(crate::telemetry::ok_key(&format!("workid.err_submit.{k}")), "{k}");
        }
        for s in [401, 403, 404, 429, 500, 503, 302] {
            assert!(crate::telemetry::ok_key(&format!("workid.err_fetch.{}", status_kind(s))), "{s}");
        }
    }

    #[test]
    fn the_captcha_page_is_recognized() {
        assert!(is_captcha_page("https://mooc1.chaoxing.com/antispiderShowVerify.ac", ""));
        assert!(is_captcha_page("https://x/", r#"<form action="/html/processVerify.ac">"#));
        assert!(!is_captcha_page("https://mooc1.chaoxing.com/mooc-ans/api/work?api=1", FILLABLE));
    }

    #[test]
    fn empty_work_pages_are_classified() {
        assert_eq!(classify_empty_work_page(200, "<div>作业状态：待批阅</div>"), "submitted");
        assert_eq!(classify_empty_work_page(200, "本次成绩 80 分"), "submitted");
        assert_eq!(classify_empty_work_page(200, "该测验已截止"), "closed");
        assert_eq!(classify_empty_work_page(200, "未到开始时间"), "closed");
        assert_eq!(classify_empty_work_page(200, "<form></form>"), "empty");
        assert_eq!(classify_empty_work_page(500, "已截止"), ""); // a real error stays an error
    }

    #[test]
    fn graded_pages_are_detected() {
        assert!(is_graded_work_page(
            "https://mooc1.chaoxing.com/mooc-ans/work/selectWorkQuestionYiPiYue?x=1",
            ""
        ));
        assert!(is_graded_work_page("https://mooc1.chaoxing.com/mooc-ans/api/work", GRADED));
        assert!(!is_graded_work_page("https://mooc1.chaoxing.com/mooc-ans/api/work", FILLABLE));
        assert!(!is_graded_work_page("", ""));
    }
}
