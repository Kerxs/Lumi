//! AppController: config.ini, the task process, the run panel, settings, the
//! first-run guide and the dialogs. Lives on the UI thread; other threads hand work back with
//! `ui(|app| …)`.

use crate::fields;
use crate::look;
use crate::prefs;
use crate::winsys;
use crate::worker::{self, Worker};
use crate::*;
use serde_json::Value;
use slint::{ComponentHandle, FilterModel, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};
use xxt_core::config::Ini;
use xxt_core::event::Event;
use xxt_core::protocol::Parser;
use xxt_core::schema::{self, Values};
use xxt_core::{account, cloudmodels, palette, secret, telemetry};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const MAX_RESTARTS: u32 = 3;
pub const RESTART_DELAY: Duration = Duration::from_secs(10);
pub const RESTART_RESET: Duration = Duration::from_secs(30 * 60);
pub const HANG: Duration = Duration::from_secs(20 * 60);
pub const EXIT_STOPPED: i32 = 2;
pub const AUTOSAVE: Duration = Duration::from_millis(600);
/// 6 (1.1.0): + Lumi 1.1.0 新功能; 7 (1.2.0): + 屏幕读题; 8 (1.2.0): + 1.2.0 新功能 and 外观. The phone's guide
/// (`MainActivity.kt` `Guide.VERSION`) uses the same number.
pub const ONBOARDING_VERSION: i64 = 8;
pub const ONBOARDING_STEPS: [(&str, i64); 12] = [
    ("welcome", 1),
    ("disclaimer", 1),
    ("account", 1),
    ("auto", 4),
    ("advanced", 1),
    ("telemetry", 5),
    ("upgrade", 6),
    ("upgrade_settings", 6),
    ("upgrade_120", 8),
    ("upgrade_look", 8),
    ("upgrade_screen", 7),
    ("start", 1),
];
/// The setting rows on the page after 1.1.0 新功能 (the answer mode is picked from three cards).
pub const UPGRADE_FIELDS: [&str; 1] = ["tiku.ai_review"];
pub const DISCLAIMER_VERSION: i64 = 1;
pub const LOG_LIMIT: usize = 1200;
pub const WORKS_KEPT: usize = 6;
const PREVIEW_REFRESH_SECONDS: u64 = 90;
const TEMPLATE: &str = include_str!("../../../../config_template.ini");

#[cfg(windows)]
pub const DISCLAIMER: &str = "1. 本软件基于开源项目 Samueli924/chaoxing，遵循 GPL-3.0 协议，仅供学习交流使用，禁止用于任何盈利用途，修改或衍生版本必须同样开源。\n\
2. 本软件与任何课程平台官方都没有关联，不代表其立场。\n\
3. 使用自动化工具可能违反课程平台的用户协议及所在学校的课程或学术诚信规定，可能导致账号受限、封禁或成绩作废。是否使用、如何使用由你自行判断，相关后果由你自行承担。\n\
4. 账号、密码、TOKEN、API Key 和 cookies 加密保存在本机 %APPDATA%\\Lumi 目录（只有当前 Windows 用户能解密），请保管好电脑，不要在公共电脑上使用。\n\
5. 本软件按“现状”提供，不对运行结果、答题正确率或任何直接、间接损失作任何保证或承担责任。\n\
6. 他人或组织使用本软件进行的任何违法违规行为，与作者无关。";

/// The same text; point 4 says where Linux keeps the account (the key ring or a key file).
#[cfg(not(any(windows, target_os = "macos")))]
pub const DISCLAIMER: &str = "1. 本软件基于开源项目 Samueli924/chaoxing，遵循 GPL-3.0 协议，仅供学习交流使用，禁止用于任何盈利用途，修改或衍生版本必须同样开源。\n\
2. 本软件与任何课程平台官方都没有关联，不代表其立场。\n\
3. 使用自动化工具可能违反课程平台的用户协议及所在学校的课程或学术诚信规定，可能导致账号受限、封禁或成绩作废。是否使用、如何使用由你自行判断，相关后果由你自行承担。\n\
4. 账号、密码、TOKEN、API Key 和 cookies 加密保存在本机 ~/.local/share/Lumi 目录（密钥在系统密钥环或只有当前用户能读的密钥文件里），请保管好电脑，不要在公共电脑上使用。\n\
5. 本软件按“现状”提供，不对运行结果、答题正确率或任何直接、间接损失作任何保证或承担责任。\n\
6. 他人或组织使用本软件进行的任何违法违规行为，与作者无关。";

/// The same text; point 4 says where macOS keeps the account.
#[cfg(target_os = "macos")]
pub const DISCLAIMER: &str = "1. 本软件基于开源项目 Samueli924/chaoxing，遵循 GPL-3.0 协议，仅供学习交流使用，禁止用于任何盈利用途，修改或衍生版本必须同样开源。\n\
2. 本软件与任何课程平台官方都没有关联，不代表其立场。\n\
3. 使用自动化工具可能违反课程平台的用户协议及所在学校的课程或学术诚信规定，可能导致账号受限、封禁或成绩作废。是否使用、如何使用由你自行判断，相关后果由你自行承担。\n\
4. 账号、密码、TOKEN、API Key 和 cookies 加密保存在本机 ~/Library/Application Support/Lumi 目录（密钥在只有当前用户能读的密钥文件里），请保管好电脑，不要在公共电脑上使用。\n\
5. 本软件按“现状”提供，不对运行结果、答题正确率或任何直接、间接损失作任何保证或承担责任。\n\
6. 他人或组织使用本软件进行的任何违法违规行为，与作者无关。";

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// Run `f` with the controller on the UI thread (from any thread). Calls made while the
/// controller is busy (a Slint handler fired during an update) run right after.
pub fn ui(f: impl FnOnce(&mut App) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || with_app(f));
}

pub fn with_app(f: impl FnOnce(&mut App) + 'static) {
    APP.with(|cell| match cell.try_borrow_mut() {
        Ok(mut a) => {
            if let Some(app) = a.as_mut() {
                f(app);
            }
        }
        Err(_) => Timer::single_shot(Duration::ZERO, move || with_app(f)),
    });
}

pub fn data_dir() -> PathBuf {
    xxt_core::paths::default_desktop_data_dir()
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.ini")
}

fn pause_file() -> PathBuf {
    data_dir().join("pause.flag")
}

fn refresh_file() -> PathBuf {
    data_dir().join("preview_refresh.flag")
}

pub fn load_config() -> Ini {
    let dir = data_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = config_path();
    if !path.exists() {
        let _ = std::fs::write(&path, TEMPLATE);
    }
    secret::migrate(&path);
    let mut ini = secret::read_config(&path);
    for s in ["common", "tiku", "notification"] {
        if !ini.has_section(s) {
            ini.add_section(s);
        }
    }
    for k in ["username", "password", "course_list"] {
        // template placeholders ("xxx", "xxx,xxx,xxx") become empty fields
        if ini
            .get("common", k)
            .is_some_and(|v| !v.trim().is_empty() && v.split(',').all(|p| p.trim().eq_ignore_ascii_case("xxx")))
        {
            ini.set("common", k, "");
        }
    }
    ini
}

fn parse_int(v: &str) -> i64 {
    let v = v.trim();
    if v.is_empty() {
        0
    } else if v.chars().all(|c| c.is_ascii_digit()) {
        v.parse().unwrap_or(0)
    } else {
        // old installs stored an app version string here: that was disclaimer 1
        1
    }
}

/// (step ids to show, new_only) — controller.onboarding_plan.
pub fn onboarding_plan(done: &str, version: i64, disclaimer: &str) -> (Vec<&'static str>, bool) {
    let (mut steps, new_only) = every_onboarding_step(done, version, disclaimer);
    steps.retain(|s| *s != "upgrade_screen" || crate::screenread::AVAILABLE);
    (steps, new_only)
}

fn every_onboarding_step(done: &str, version: i64, disclaimer: &str) -> (Vec<&'static str>, bool) {
    let need_disclaimer = parse_int(disclaimer) < DISCLAIMER_VERSION;
    let mut finished = done.trim().eq_ignore_ascii_case("true");
    if finished && version <= 0 {
        finished = false;
    }
    if !finished {
        return (
            ONBOARDING_STEPS
                .iter()
                .map(|(s, _)| *s)
                .filter(|s| *s != "disclaimer" || need_disclaimer)
                .collect(),
            false,
        );
    }
    let steps = ONBOARDING_STEPS
        .iter()
        .filter(|(s, since)| {
            (*s == "disclaimer" && need_disclaimer) || (!["disclaimer", "welcome", "start"].contains(s) && *since > version)
        })
        .map(|(s, _)| *s)
        .collect();
    (steps, true)
}

fn normalize_ws(s: &str) -> Vec<char> {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn ss(s: impl AsRef<str>) -> SharedString {
    SharedString::from(s.as_ref())
}

fn now_hms() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

fn type_label(t: &str) -> &'static str {
    match t {
        "single" => "单选题",
        "multiple" => "多选题",
        "judgement" => "判断题",
        "completion" => "填空题",
        "" => "题目",
        _ => "简答题",
    }
}

pub struct VideoEntry {
    pub title: String,
    pub sources: Vec<String>,
    pub local: String,
    pub pos: f64,
    pub percent: i32,
    pub progress: String,
}

struct WorkEntry {
    title: String,
    questions: Vec<QuestionItem>,
    status: String,
    phase: String,
}

/// A finished task process: (stopped by the user, ended unexpectedly — may restart). Exit code 2
/// (login failed, a chapter failed after relogging in) is the task's own decision: no restart.
pub fn exit_kind(code: i32, stopping: bool) -> (bool, bool) {
    let ok = code == 0;
    let stopped = stopping && !ok;
    (stopped, !ok && !stopped && code != EXIT_STOPPED)
}

/// The restart counter after one more automatic restart, or None after MAX_RESTARTS in a row.
/// RESTART_RESET of running since the last start counts as a fresh start.
pub fn next_restart(restarts: u32, since_launch: Duration) -> Option<u32> {
    let restarts = if since_launch > RESTART_RESET { 0 } else { restarts };
    (restarts < MAX_RESTARTS).then_some(restarts + 1)
}

/// The questions of the quiz in view. More of the same quiz changes its rows where they are: a new
/// answer lights up on its card, and the list stays where it was scrolled to.
fn show_questions(model: &VecModel<QuestionItem>, shown: &mut String, title: &str, questions: &[QuestionItem]) {
    if shown != title || model.row_count() != questions.len() {
        *shown = title.to_string();
        model.set_vec(questions.to_vec());
        return;
    }
    for (i, q) in questions.iter().enumerate() {
        if model.row_data(i).as_ref() != Some(q) {
            model.set_row_data(i, q.clone());
        }
    }
}

/// The watchdog looks every minute. A much longer gap between two looks means the computer slept (on
/// Windows the clock runs on meanwhile): the task slept too and is not stuck. Every "stuck" task in
/// the statistics was on Windows.
fn slept(since_last_look: Duration) -> bool {
    since_last_look >= Duration::from_secs(180)
}

/// Exit codes after which the task process has reported its crash itself: an error that ended the
/// run, a panic. Anything else (killed, an access violation) only the window can count.
fn crash_already_reported(code: i32) -> bool {
    code == xxt_core::run::EXIT_CRASH || code == 101
}

/// No output for HANG while running. Paused, waiting for the user or stopping never counts.
pub fn is_hung(running: bool, waiting: bool, silent: Duration) -> bool {
    running && !waiting && silent >= HANG
}

/// After an automatic restart the task asks again: the earlier answers are given without asking.
pub fn replay_answer(e: &Event, chosen_courses: Option<&str>, yes: Option<bool>) -> Option<String> {
    match e {
        Event::CourseList { .. } => chosen_courses.map(str::to_string),
        Event::Prompt { .. } => yes.map(|y| if y { "y" } else { "n" }.to_string()),
        _ => None,
    }
}

/// The courses from `--list-courses` output, or why not (one sentence).
pub fn parse_courses_output(text: &str, code: i32) -> Result<Vec<Value>, String> {
    let mut payload: Option<Value> = None;
    for line in text.lines() {
        if let Some(p) = line.trim().strip_prefix(xxt_core::protocol::COURSES_PREFIX) {
            payload = serde_json::from_str(p).ok();
        }
    }
    let ok = payload.as_ref().and_then(|p| p.get("ok")).is_some_and(xxt_core::util::truthy);
    if !ok {
        return Err(payload
            .as_ref()
            .and_then(|p| p.get("error"))
            .map(xxt_core::util::py_str)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("识别失败（任务组件退出代码 {code}）")));
    }
    Ok(payload
        .and_then(|p| p.get("courses").and_then(Value::as_array).cloned())
        .unwrap_or_default())
}

/// The quiz an update belongs to (the newest unfinished one with that title), or a new one. Only
/// WORKS_KEPT are kept; a new one is shown unless the user picked another in the last 30 s.
fn work_slot(works: &mut Vec<WorkEntry>, sel: &mut i32, picked_at: Option<Instant>, title: &str, create: bool) -> Option<usize> {
    let finished = |s: &str| s == "已提交" || s == "已保存" || s.starts_with("提交失败");
    if let Some(i) = works
        .iter()
        .rposition(|w| (title.is_empty() || w.title == title) && !finished(&w.status))
    {
        return Some(i);
    }
    if !create {
        return None;
    }
    works.push(WorkEntry {
        title: title.to_string(),
        questions: vec![],
        status: String::new(),
        phase: String::new(),
    });
    if works.len() > WORKS_KEPT {
        let dropped = works.len() - WORKS_KEPT;
        works.drain(..dropped);
        *sel = (*sel - dropped as i32).max(-1);
    }
    if *sel < 0 || picked_at.is_none_or(|t| t.elapsed() > Duration::from_secs(30)) {
        *sel = works.len() as i32 - 1;
    }
    Some(works.len() - 1)
}

/// The shown video after video `removed` ended (`len` left): the same one where possible.
pub fn selection_after_removal(sel: usize, removed: usize, len: usize) -> usize {
    if sel > removed || sel >= len {
        sel.saturating_sub(1)
    } else {
        sel
    }
}

/// A refused / failing preview asks the task for fresh addresses, at most every 90 seconds.
pub fn preview_refresh_due(status: u16, last: Option<Instant>) -> bool {
    matches!(status, 0 | 401 | 403 | 404 | 410) && !last.is_some_and(|t| t.elapsed() < Duration::from_secs(PREVIEW_REFRESH_SECONDS))
}

type LogView = FilterModel<Rc<VecModel<LogLine>>, Box<dyn Fn(&LogLine) -> bool>>;

/// The log panel's level filter (ui/models.LEVEL_GROUPS).
pub const LOG_FILTERS: [&str; 4] = ["ALL", "INFO", "WARNING", "ERROR"];

pub fn log_accepts(filter: &str, level: &str) -> bool {
    match filter {
        "INFO" => matches!(level, "INFO" | "SUCCESS"),
        "WARNING" => level == "WARNING",
        "ERROR" => matches!(level, "ERROR" | "CRITICAL"),
        _ => true,
    }
}

/// `time LEVEL    message` per shown line, like LogModel.visibleText.
pub fn visible_log_text(lines: impl IntoIterator<Item = (String, String, String)>, filter: &str) -> String {
    lines
        .into_iter()
        .filter(|(_, level, _)| log_accepts(filter, level))
        .map(|(time, level, message)| format!("{time} {level:<8} {message}").trim().to_string())
        .collect::<Vec<_>>()
        .join(
            "
",
        )
}

/// ui/closeAction: ask (default) / tray / quit. Unset: 1.2.x's `ui/closeToTray=false` becomes quit.
/// Anything else (hand-edited, from a newer version) is ignored instead of matching no option.
pub fn close_action(stored: &str, old_close_to_tray: Option<&str>) -> &'static str {
    match stored {
        "ask" => "ask",
        "tray" => "tray",
        "quit" => "quit",
        "" if old_close_to_tray.is_some_and(|v| v.eq_ignore_ascii_case("false")) => "quit",
        _ => "ask",
    }
}

pub struct App {
    pub w: AppWindow,
    ini: Ini,
    values: Values,
    dirty: bool,
    autosave: Timer,
    // run
    worker: Option<Worker>,
    generation: u64,
    parser: Parser,
    stopping: bool,
    paused: bool,
    hung: bool,
    waiting_input: bool,
    chosen_courses: Option<String>,
    prompt_answer: Option<bool>,
    restarts: u32,
    restart_pending: bool,
    launched_at: Instant,
    last_output: Instant,
    /// When the watchdog last looked (`slept`).
    last_look: Instant,
    started_at: Instant,
    elapsed: u64,
    clock: Timer,
    watchdog: Timer,
    restart_timer: Timer,
    completed: i32,
    logs: Rc<VecModel<LogLine>>,
    // what the panel shows: `logs` through the level filter (全部 / 信息 / 警告 / 错误)
    log_view: Rc<LogView>,
    log_filter: Rc<RefCell<String>>,
    log_errors: i32,
    tasks: Rc<VecModel<TaskItem>>,
    /// The quiz in view and its questions (`show_questions`).
    shown_work: String,
    shown_questions: Rc<VecModel<QuestionItem>>,
    // visual panel
    pub videos: Vec<VideoEntry>,
    pub video_sel: usize,
    works: Vec<WorkEntry>,
    work_sel: i32,
    work_picked_at: Option<Instant>,
    preview_refreshed_at: Option<Instant>,
    preview_noted: Vec<(String, u16)>,
    // dialogs
    manual: Rc<VecModel<ManualItem>>,
    courses: Rc<VecModel<CourseItem>>,
    known_courses: Vec<Value>,
    detect_gen: u64,
    // settings form rows (settings page, guide): updated in place, see fields::sync
    field_rows: Rc<VecModel<SettingField>>,
    guide_rows: Rc<VecModel<SettingField>>,
    // the settings of the 屏幕读题 page
    screen_rows: Rc<VecModel<SettingField>>,
    editing: String,
    prompt_timer: Timer,
    manual_timer: Timer,
    toast_timer: Timer,
    confirm_action: Option<Box<dyn FnOnce(&mut App)>>,
    // settings
    models_gen: u64,
    models_timer: Timer,
    test_gen: u64,
    // guide
    guide_order: Vec<&'static str>,
    guide_pos: usize,
    account_skipped: bool,
    guide_typed: String,
    pub awake: bool,
    pub quitting: bool,
}

impl App {
    pub(crate) fn ctl(&self) -> Ctl<'_> {
        self.w.global::<Ctl>()
    }

    pub fn install(w: AppWindow) {
        let ini = load_config();
        let values = schema::read_values(&ini);
        let logs = Rc::new(VecModel::<LogLine>::default());
        let log_filter = Rc::new(RefCell::new("ALL".to_string()));
        let f = log_filter.clone();
        let accepts: Box<dyn Fn(&LogLine) -> bool> = Box::new(move |l| log_accepts(&f.borrow(), &l.level));
        let log_view = Rc::new(FilterModel::new(logs.clone(), accepts));
        let tasks = Rc::new(VecModel::<TaskItem>::default());
        let shown_questions = Rc::new(VecModel::<QuestionItem>::default());
        let manual = Rc::new(VecModel::<ManualItem>::default());
        let courses = Rc::new(VecModel::<CourseItem>::default());
        let field_rows = Rc::new(VecModel::<SettingField>::default());
        let guide_rows = Rc::new(VecModel::<SettingField>::default());
        let screen_rows = Rc::new(VecModel::<SettingField>::default());
        {
            let c = w.global::<Ctl>();
            c.set_logs(ModelRc::from(log_view.clone()));
            c.set_tasks(ModelRc::from(tasks.clone()));
            c.set_work_questions(ModelRc::from(shown_questions.clone()));
            c.set_manual_items(ModelRc::from(manual.clone()));
            c.set_courses(ModelRc::from(courses.clone()));
            c.set_fields(ModelRc::from(field_rows.clone()));
            c.set_guide_fields(ModelRc::from(guide_rows.clone()));
            c.set_screen_fields(ModelRc::from(screen_rows.clone()));
            c.set_menu(ModelRc::new(VecModel::from(fields::menu())));
            c.set_version(ss(xxt_core::display_version(APP_VERSION)));
            c.set_core_version(ss(xxt_core::hotpatch::label(APP_VERSION, 0)));
            c.set_disclaimer(ss(DISCLAIMER));
            c.set_target_count_chars(normalize_ws(DISCLAIMER).len() as i32);
            c.set_data_dir_text(ss(winsys::DATA_DIR_TEXT));
            c.set_secret_note(ss(winsys::SECRET_NOTE));
        }
        let known: Vec<Value> = serde_json::from_str(&prefs::get_or("courses/known", "[]")).unwrap_or_default();
        let app = App {
            w,
            ini,
            values,
            dirty: false,
            autosave: Timer::default(),
            worker: None,
            generation: 0,
            parser: Parser::new(),
            stopping: false,
            paused: false,
            hung: false,
            waiting_input: false,
            chosen_courses: None,
            prompt_answer: None,
            restarts: 0,
            restart_pending: false,
            launched_at: Instant::now(),
            last_output: Instant::now(),
            last_look: Instant::now(),
            started_at: Instant::now(),
            elapsed: 0,
            clock: Timer::default(),
            watchdog: Timer::default(),
            restart_timer: Timer::default(),
            completed: 0,
            logs,
            log_view,
            log_filter,
            log_errors: 0,
            tasks,
            shown_work: String::new(),
            shown_questions,
            videos: Vec::new(),
            video_sel: 0,
            works: Vec::new(),
            work_sel: -1,
            work_picked_at: None,
            preview_refreshed_at: None,
            preview_noted: Vec::new(),
            manual,
            courses,
            known_courses: known.into_iter().filter(|c| c.get("courseId").is_some()).collect(),
            detect_gen: 0,
            field_rows,
            guide_rows,
            screen_rows,
            editing: String::new(),
            prompt_timer: Timer::default(),
            manual_timer: Timer::default(),
            toast_timer: Timer::default(),
            confirm_action: None,
            models_gen: 0,
            models_timer: Timer::default(),
            test_gen: 0,
            guide_order: Vec::new(),
            guide_pos: 0,
            account_skipped: false,
            guide_typed: String::new(),
            awake: false,
            quitting: false,
        };
        APP.with(|a| *a.borrow_mut() = Some(app));
        connect();
        with_app(|a| {
            a.load_prefs();
            a.refresh_all();
            a.start_telemetry();
            a.open_guide_if_needed();
        });
    }

    // ------------------------------------------------------------------ prefs / theme

    fn load_prefs(&mut self) {
        let c = self.ctl();
        let swatches: Vec<SwatchItem> = palette::PRESETS
            .iter()
            .map(|(name, value)| SwatchItem {
                name: ss(name),
                value: ss(value),
                color: look::color(palette::parse(value).unwrap_or(0)),
            })
            .collect();
        c.set_swatches(ModelRc::new(VecModel::from(swatches)));
        c.set_animations(prefs::get_bool("ui/animations", true));
        c.set_splash(prefs::get_bool("ui/splash", true));
        c.set_alert_on_finish(prefs::get_bool("ui/alertOnFinish", true));
        c.set_update_auto(prefs::get_bool("update/autoCheck", true));
        if xxt_core::debugtools::available() {
            use xxt_core::debugtools::{is_on, FAKE_CLASS, OFFLINE};
            c.set_debug_tools(true);
            c.set_debug_offline(is_on(&data_dir(), OFFLINE));
            c.set_debug_fake_class(is_on(&data_dir(), FAKE_CLASS));
        }
        let close = close_action(&prefs::get_or("ui/closeAction", ""), prefs::get("ui/closeToTray").as_deref());
        c.set_close_action(ss(close));
        let mode = prefs::get_or("ui/previewMode", "single");
        c.set_preview_mode(ss(if ["single", "grid", "off"].contains(&mode.as_str()) {
            &mode
        } else {
            "single"
        }));
        self.apply_theme();
    }

    pub fn apply_theme(&self) {
        let c = self.ctl();
        let t = self.w.global::<Theme>();
        look::apply(&t);
        t.set_motion(c.get_animations());
        c.set_theme_mode(ss(look::mode()));
        let accent = look::accent();
        c.set_accent_custom(!palette::PRESETS.iter().any(|(_, v)| *v == accent));
        c.set_accent_name(ss(palette::name(palette::parse(&accent))));
        if let Some(hue) = palette::parse(&accent).and_then(palette::hue_of) {
            c.set_accent_hue(hue);
        }
        c.set_accent(ss(&accent));
        glass::apply(self);
    }

    /// 主题颜色, typed: used as soon as it is a colour, and until then only said to be none.
    fn type_accent(&self, text: &str) {
        let color = palette::parse(text);
        self.ctl().set_accent_wrong(color.is_none() && !text.trim().is_empty());
        if let Some(c) = color {
            prefs::set("ui/accent", &palette::hex(c));
            self.apply_theme();
        }
    }

    fn set_pref(&mut self, key: &str, value: &str) {
        if key == "ui/accent-typed" {
            return self.type_accent(value);
        }
        prefs::set(key, value);
        let c = self.ctl();
        match key {
            "ui/theme" | "ui/black" | "ui/glass" => self.apply_theme(),
            "ui/accent" => {
                c.set_accent_wrong(false);
                self.apply_theme();
            }
            "ui/animations" => {
                c.set_animations(value == "true");
                self.apply_theme();
            }
            "ui/splash" => c.set_splash(value == "true"),
            "ui/alertOnFinish" => c.set_alert_on_finish(value == "true"),
            _ => {}
        }
    }

    // ------------------------------------------------------------------ config

    fn common(&self, key: &str, default: &str) -> String {
        self.ini
            .get("common", key)
            .map(str::to_string)
            .unwrap_or_else(|| default.to_string())
    }

    fn set_common(&mut self, key: &str, value: &str) {
        if self.common(key, "\u{0}") != value {
            self.ini.set("common", key, value);
            self.mark_dirty();
        }
    }

    /// The values the shared checks expect: the schema's plus the account fields.
    fn check_values(&self) -> Values {
        let mut v = self.values.clone();
        v.insert("common.username".into(), self.common("username", ""));
        v.insert("common.password".into(), self.common("password", ""));
        v.insert(
            "common.use_cookies".into(),
            self.common("use_cookies", "false").trim().to_lowercase(),
        );
        v
    }

    fn account_configured(&self) -> bool {
        let v = self.check_values();
        v["common.use_cookies"] == "true" || (!v["common.username"].trim().is_empty() && !v["common.password"].is_empty())
    }

    /// Red dots: on each settings entry that needs attention, and on the 设置 tab when any does.
    fn refresh_alerts(&self) {
        let alerts = xxt_core::settings::section_alerts(&self.check_values(), Some(&data_dir()), false);
        let c = self.ctl();
        let menu = c.get_menu();
        for i in 0..menu.row_count() {
            if let Some(mut e) = menu.row_data(i) {
                let alert = !e.heading && alerts.contains(&e.id.as_str());
                if e.alert != alert {
                    e.alert = alert;
                    menu.set_row_data(i, e);
                }
            }
        }
        c.set_settings_alert(!alerts.is_empty());
    }

    fn mark_dirty(&mut self) {
        self.refresh_alerts();
        self.dirty = true;
        self.autosave.start(TimerMode::SingleShot, AUTOSAVE, || {
            with_app(|a| {
                a.save_config(true);
            })
        });
    }

    /// The settings as saved (屏幕读题 builds its own answer sources from them).
    pub fn config(&self) -> Ini {
        self.ini.clone()
    }

    pub fn save_config(&mut self, quiet: bool) -> bool {
        self.autosave.stop();
        schema::write_values(&mut self.ini, &self.values);
        let _ = std::fs::create_dir_all(data_dir());
        if let Err(e) = secret::write_config(&self.ini, &config_path()) {
            self.toast(&format!("保存失败：{e}"));
            return false;
        }
        self.dirty = false;
        crate::screenread::refresh_hotkey(self);
        if !quiet {
            self.log("INFO", "配置已保存", "");
        }
        true
    }

    fn reload_config(&mut self) {
        self.ini = load_config();
        self.values = schema::read_values(&self.ini);
        self.dirty = false;
        self.refresh_all();
    }

    fn set_value(&mut self, id: &str, value: &str) {
        if self.values.get(id).map(String::as_str) == Some(value) {
            return;
        }
        if id == "screen.enabled" && value == "true" {
            // the switch stays off until the user has read this
            self.refresh_settings();
            self.ask_confirm(
                "打开屏幕读题",
                xxt_core::screenread::ENABLE_WARNING,
                "我知道了，打开",
                false,
                |a| a.apply_value("screen.enabled", "true"),
            );
            return;
        }
        self.apply_value(id, value);
    }

    /// What a tap in the model list (or a new key) changes: the rules are the core's.
    fn model_list(&self, action: &str, arg: &str) -> Value {
        let get = |k: &str| self.values.get(k).cloned().unwrap_or_default();
        xxt_core::aiproviders::model_list(get, action, arg, false)
    }

    fn models_action(&mut self, action: &str, model: &str) {
        let r = self.model_list(action, model);
        for (id, v) in r["set"].as_object().into_iter().flatten() {
            self.set_value(id, v.as_str().unwrap_or(""));
        }
    }

    /// The marks in the model list and the line under it. The rows stay: the list keeps its place.
    fn show_models(&self) {
        let r = self.model_list("", "");
        let chosen: Vec<&str> = r["models"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let c = self.ctl();
        let rows = c.get_models();
        for (i, row) in rows.iter().enumerate() {
            let place = chosen.iter().position(|m| *m == row.name.as_str()).map_or(0, |p| p as i32 + 1);
            if row.place != place {
                rows.set_row_data(i, ModelItem { place, ..row });
            }
        }
        c.set_models_note(ss(r["note"].as_str().unwrap_or("")));
        c.set_models_can_review(r["canEnable"] == true);
        c.set_models_full(r["full"] == true);
        c.set_models_picked(chosen.len() as i32);
    }

    fn apply_value(&mut self, id: &str, value: &str) {
        if id == "tiku.key" {
            // the models added from the list are asked with the same key
            if let Some(list) = self.model_list("key", value)["set"][xxt_core::aiproviders::FIELD].as_str() {
                self.values.insert(xxt_core::aiproviders::FIELD.into(), list.into());
            }
        }
        self.values.insert(id.to_string(), value.to_string());
        self.mark_dirty();
        if id == "tiku.endpoint" || id == "tiku.key" {
            self.reset_models();
            self.schedule_models();
        }
        if id == "tiku.model" {
            self.ctl().set_test_status(ss(""));
            self.ctl().set_test_kind(ss(""));
        }
        self.refresh_settings();
    }

    // ------------------------------------------------------------------ settings view

    pub fn refresh_all(&mut self) {
        self.refresh_basic();
        self.refresh_settings();
        self.refresh_data();
    }

    fn refresh_basic(&self) {
        let c = self.ctl();
        c.set_username(ss(self.common("username", "")));
        c.set_password(ss(self.common("password", "")));
        c.set_use_cookies(self.common("use_cookies", "false").trim().eq_ignore_ascii_case("true"));
        c.set_course_list(ss(self.common("course_list", "")));
        c.set_jobs(self.common("jobs", "2").trim().parse::<f64>().unwrap_or(2.0) as i32);
        c.set_notopen_action(ss(self.common("notopen_action", "retry")));
        c.set_retry_interval(self.common("retry_interval", "5").trim().parse().unwrap_or(5.0));
        c.set_add_learning_count(self.common("add_learning_count", "false").trim().eq_ignore_ascii_case("true"));
        c.set_target_count(self.common("target_count", "100").trim().parse::<f64>().unwrap_or(100.0) as i32);
        c.set_account_configured(self.account_configured());
        self.refresh_alerts();
        let user = self.common("username", "");
        c.set_account_text(ss(if self.common("use_cookies", "false").trim().eq_ignore_ascii_case("true") {
            "使用 cookies 登录".to_string()
        } else if user.trim().is_empty() {
            "还没有配置账号".to_string()
        } else {
            format!("账号 {}", xxt_core::util::mask_name(user.trim()))
        }));
        self.refresh_course_names();
    }

    fn refresh_course_names(&self) {
        let ids: Vec<String> = self
            .common("course_list", "")
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let names: Vec<String> = ids
            .iter()
            .filter_map(|id| {
                self.known_courses
                    .iter()
                    .find(|c| c.get("courseId").map(xxt_core::util::py_str).as_deref() == Some(id.as_str()))
                    .and_then(|c| c.get("title").and_then(Value::as_str).map(str::to_string))
            })
            .collect();
        let c = self.ctl();
        c.set_course_names(ss(if names.is_empty() {
            String::new()
        } else {
            format!("已选：{}", names.join("、"))
        }));
        c.set_course_names_error(false);
    }

    pub fn refresh_settings(&mut self) {
        let c = self.ctl();
        let section = c.get_section().to_string();
        let groups = fields::group_ids();
        let rows = if groups.contains(&section) {
            fields::section(&section, &self.values, c.get_more_open())
        } else {
            vec![]
        };
        fields::sync(&self.field_rows, rows, &self.editing);
        fields::sync(&self.screen_rows, fields::section("screen", &self.values, false), &self.editing);
        c.set_screen_available(crate::screenread::AVAILABLE);
        c.set_screen_enabled(self.values.get("screen.enabled").is_some_and(|v| v == "true"));
        c.set_screen_hotkey(ss(self.values.get("screen.hotkey").map(String::as_str).unwrap_or("Ctrl+Alt+Q")));
        c.set_provider_picks(ModelRc::new(VecModel::from(fields::provider_picks(&self.values))));
        let endpoint = self.values.get("tiku.endpoint").cloned().unwrap_or_default();
        let custom = self.values.get("tiku.custom_providers").cloned().unwrap_or_default();
        c.set_provider_name(ss(if endpoint.trim().is_empty() {
            String::new()
        } else {
            cloudmodels::identify(&endpoint, &custom)
        }));
        c.set_console_url(ss(cloudmodels::console_url(&endpoint)));
        let backups = xxt_core::aiproviders::parse(&self.values.get("tiku.backup_providers").cloned().unwrap_or_default());
        let rows: Vec<BackupItem> = backups
            .iter()
            .map(|b| BackupItem {
                name: ss(cloudmodels::identify(&b.endpoint, &custom)),
                model: ss(&b.model),
                problem: ss(xxt_core::aiproviders::problem(&b.endpoint, &b.key, &b.model, false)),
            })
            .collect();
        c.set_backups(ModelRc::new(VecModel::from(rows)));
        self.show_models();
        if self.ctl().get_guide_open() {
            self.refresh_guide();
        }
        self.refresh_basic();
    }

    fn refresh_data(&self) {
        let c = self.ctl();
        c.set_log_size(ss(account::log_size_text(&data_dir())));
        c.set_has_cookies(account::has_cookies(&data_dir()));
        c.set_telemetry(self.values.get("common.telemetry").map(|v| v != "false").unwrap_or(true));
        c.set_telemetry_uploads(!telemetry::upload_url().is_empty());
    }

    fn pick_section(&mut self, id: &str) {
        let c = self.ctl();
        c.set_section(ss(id));
        c.set_more_open(false);
        self.refresh_settings();
        self.refresh_data();
        if id == "tiku" && self.ctl().get_models().row_count() == 0 {
            self.schedule_models();
        }
    }

    fn set_answer_mode(&mut self, mode: &str) {
        let current = self.values.get("tiku.provider").cloned().unwrap_or_default();
        self.set_value("tiku.provider", &schema::apply_answer_mode(&current, mode));
    }

    fn toggle_provider(&mut self, value: &str) {
        let current = self.values.get("tiku.provider").cloned().unwrap_or_default();
        let mut list: Vec<String> = current.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        if let Some(i) = list.iter().position(|p| p == value) {
            if list.len() > 1 {
                list.remove(i);
            }
        } else {
            list.push(value.to_string());
        }
        self.set_value("tiku.provider", &schema::order_providers(&list));
    }

    // ---- AI models

    fn reset_models(&mut self) {
        self.models_gen += 1;
        let c = self.ctl();
        c.set_models(ModelRc::default());
        c.set_models_status(ss(""));
        c.set_test_status(ss(""));
        c.set_test_kind(ss(""));
    }

    /// After 0.9 s without typing: fetch the provider's model list.
    fn schedule_models(&mut self) {
        self.models_timer.start(TimerMode::SingleShot, Duration::from_millis(900), || {
            with_app(|a| a.refresh_models(false))
        });
    }

    fn refresh_models(&mut self, by_user: bool) {
        let endpoint = self.values.get("tiku.endpoint").cloned().unwrap_or_default();
        let key = self.values.get("tiku.key").cloned().unwrap_or_default();
        let proxy = self.values.get("tiku.http_proxy").cloned().unwrap_or_default();
        if endpoint.trim().is_empty()
            || (key.trim().is_empty() && !cloudmodels::is_local(&endpoint) && !xxt_core::aichat::is_lan(&endpoint))
        {
            if by_user {
                self.ctl().set_models_status(ss("先选择服务商并填写 API Key"));
            }
            return;
        }
        self.models_gen += 1;
        let gen = self.models_gen;
        self.ctl().set_models_status(ss("正在获取模型列表…"));
        std::thread::spawn(move || {
            let result = cloudmodels::list_models(&endpoint, &key, &proxy, 15.0);
            ui(move |a| {
                if a.models_gen != gen {
                    return;
                }
                match result {
                    Ok(all) => {
                        let (models, hidden) = cloudmodels::chat_models(&all);
                        let status = if models.is_empty() {
                            "没有获取到可用的模型，可以直接填写模型名称".to_string()
                        } else if hidden > 0 {
                            format!("{} 个模型（已隐藏 {} 个不能答题的）", models.len(), hidden)
                        } else {
                            format!("{} 个模型", models.len())
                        };
                        let list: Vec<ModelItem> = models.iter().map(|m| ModelItem { name: ss(m), place: 0 }).collect();
                        a.ctl().set_models(ModelRc::new(VecModel::from(list)));
                        a.show_models();
                        a.ctl().set_models_status(ss(status));
                    }
                    Err(e) => a.ctl().set_models_status(ss(format!("获取失败：{e}"))),
                }
            });
        });
    }

    fn test_ai(&mut self) {
        let endpoint = self.values.get("tiku.endpoint").cloned().unwrap_or_default();
        let key = self.values.get("tiku.key").cloned().unwrap_or_default();
        let model = self.values.get("tiku.model").cloned().unwrap_or_default();
        let proxy = self.values.get("tiku.http_proxy").cloned().unwrap_or_default();
        self.test_gen += 1;
        let gen = self.test_gen;
        self.ctl().set_test_kind(ss("running"));
        self.ctl().set_test_status(ss("正在测试…"));
        std::thread::spawn(move || {
            let started = Instant::now();
            let reason = cloudmodels::test_chat(&endpoint, &key, &model, &proxy, 60.0);
            let secs = started.elapsed().as_secs_f64();
            ui(move |a| {
                if a.test_gen != gen {
                    return;
                }
                if reason.is_empty() {
                    a.ctl().set_test_kind(ss("ok"));
                    a.ctl().set_test_status(ss(format!("可以用（{secs:.1} 秒）")));
                } else {
                    a.ctl().set_test_kind(ss("error"));
                    a.ctl().set_test_status(ss(reason));
                }
            });
        });
    }

    fn detect_local(&mut self) {
        self.ctl().set_local_status(ss("正在检测…"));
        let current = self.values.get("tiku.endpoint").cloned().unwrap_or_default();
        std::thread::spawn(move || {
            let found = crate::localmodels::detect(&current);
            ui(move |a| {
                if let Some((endpoint, model)) = found.first().cloned() {
                    a.values.insert("tiku.endpoint".into(), endpoint.clone());
                    if !model.is_empty() {
                        a.values.insert("tiku.model".into(), model.clone());
                    }
                    a.mark_dirty();
                    a.reset_models();
                    a.ctl().set_local_status(ss(format!(
                        "找到 {} 个：已使用 {}{}",
                        found.len(),
                        endpoint,
                        if model.is_empty() {
                            String::new()
                        } else {
                            format!("（{model}）")
                        }
                    )));
                    a.refresh_settings();
                    a.refresh_models(false);
                } else {
                    a.ctl()
                        .set_local_status(ss("没有找到本机模型服务（llama.cpp、Ollama、LM Studio 等要先启动）"));
                }
            });
        });
    }

    // ---- 服务商 二级菜单

    fn open_picker(&mut self, for_backup: bool) {
        let c = self.ctl();
        c.set_picker_for_backup(for_backup);
        c.set_custom_problem(ss(""));
        let endpoint = if for_backup {
            c.get_backup_endpoint().to_string()
        } else {
            self.values.get("tiku.endpoint").cloned().unwrap_or_default()
        };
        let custom = self.values.get("tiku.custom_providers").cloned().unwrap_or_default();
        let region = if cloudmodels::parse_custom(&custom)
            .iter()
            .any(|x| cloudmodels::normalize_endpoint(&x.endpoint) == cloudmodels::normalize_endpoint(&endpoint))
        {
            "custom".to_string()
        } else {
            cloudmodels::public_providers()
                .iter()
                .find(|p| {
                    cloudmodels::normalize_endpoint(p["endpoint"].as_str().unwrap_or("")) == cloudmodels::normalize_endpoint(&endpoint)
                })
                .and_then(|p| p["region"].as_str().map(str::to_string))
                .unwrap_or_else(|| "cn".into())
        };
        c.set_picker_region(ss(&region));
        self.fill_picker();
        self.ctl().set_picker_open(true);
    }

    fn fill_picker(&self) {
        let region = self.ctl().get_picker_region().to_string();
        let custom = self.values.get("tiku.custom_providers").cloned().unwrap_or_default();
        let items: Vec<CloudProvider> = if region == "custom" {
            cloudmodels::parse_custom(&custom)
                .into_iter()
                .map(|x| CloudProvider {
                    id: ss(&x.endpoint),
                    name: ss(&x.name),
                    endpoint: ss(&x.endpoint),
                    region: ss("custom"),
                    custom: true,
                })
                .collect()
        } else {
            cloudmodels::public_providers()
                .iter()
                .filter(|p| p["region"].as_str() == Some(region.as_str()))
                .map(|p| CloudProvider {
                    id: ss(p["id"].as_str().unwrap_or("")),
                    name: ss(p["name"].as_str().unwrap_or("")),
                    endpoint: ss(p["endpoint"].as_str().unwrap_or("")),
                    region: ss(&region),
                    custom: false,
                })
                .collect()
        };
        self.ctl().set_picker_items(ModelRc::new(VecModel::from(items)));
    }

    fn picker_choose(&mut self, endpoint: &str) {
        let c = self.ctl();
        c.set_picker_open(false);
        if c.get_picker_for_backup() {
            let custom = self.values.get("tiku.custom_providers").cloned().unwrap_or_default();
            c.set_backup_endpoint(ss(endpoint));
            c.set_backup_provider(ss(cloudmodels::identify(endpoint, &custom)));
            return;
        }
        self.set_value("tiku.endpoint", endpoint);
        self.refresh_settings();
    }

    fn add_custom(&mut self, name: &str, endpoint: &str) {
        let existing = self.values.get("tiku.custom_providers").cloned().unwrap_or_default();
        let problem = cloudmodels::custom_problem(name, endpoint, &existing, false);
        self.ctl().set_custom_problem(ss(&problem));
        if !problem.is_empty() {
            return;
        }
        let list = cloudmodels::add_custom(&existing, name, endpoint);
        self.set_value("tiku.custom_providers", &cloudmodels::dump_custom(&list));
        self.fill_picker();
    }

    fn remove_custom(&mut self, endpoint: &str) {
        let existing = self.values.get("tiku.custom_providers").cloned().unwrap_or_default();
        let list = cloudmodels::remove_custom(&existing, endpoint);
        self.set_value("tiku.custom_providers", &cloudmodels::dump_custom(&list));
        // the one in use is gone too, as on the phone
        let used = self.values.get("tiku.endpoint").cloned().unwrap_or_default();
        if cloudmodels::normalize_endpoint(&used) == cloudmodels::normalize_endpoint(endpoint) {
            self.set_value("tiku.endpoint", "");
        }
        self.fill_picker();
    }

    // ---- 备用服务商

    fn backup_action(&mut self, action: &str, index: i32) {
        use xxt_core::aiproviders as ap;
        let text = self.values.get("tiku.backup_providers").cloned().unwrap_or_default();
        let i = index as i64;
        match action {
            "add" | "edit" => {
                let list = ap::parse(&text);
                let entry = if action == "edit" {
                    list.get(index as usize).cloned()
                } else {
                    None
                };
                let custom = self.values.get("tiku.custom_providers").cloned().unwrap_or_default();
                let c = self.ctl();
                c.set_backup_index(if action == "edit" { index } else { -1 });
                let endpoint = entry.as_ref().map(|e| e.endpoint.clone()).unwrap_or_default();
                c.set_backup_endpoint(ss(&endpoint));
                c.set_backup_provider(ss(if endpoint.is_empty() {
                    String::new()
                } else {
                    cloudmodels::identify(&endpoint, &custom)
                }));
                c.set_backup_key(ss(entry.as_ref().map(|e| e.key.clone()).unwrap_or_default()));
                c.set_backup_model(ss(entry.as_ref().map(|e| e.model.clone()).unwrap_or_default()));
                c.set_backup_problem(ss(""));
                c.set_backup_open(true);
            }
            "up" => self.set_value("tiku.backup_providers", &ap::dump(&ap::move_entry(&text, i, -1))),
            "down" => self.set_value("tiku.backup_providers", &ap::dump(&ap::move_entry(&text, i, 1))),
            "remove" => self.set_value("tiku.backup_providers", &ap::dump(&ap::remove(&text, i))),
            "promote" => {
                let primary = ap::Profile {
                    endpoint: self.values.get("tiku.endpoint").cloned().unwrap_or_default(),
                    key: self.values.get("tiku.key").cloned().unwrap_or_default(),
                    model: self.values.get("tiku.model").cloned().unwrap_or_default(),
                };
                let (first, rest) = ap::promote(&text, i, &primary);
                self.values.insert("tiku.endpoint".into(), first.endpoint);
                self.values.insert("tiku.key".into(), first.key);
                self.values.insert("tiku.model".into(), first.model);
                self.set_value("tiku.backup_providers", &ap::dump(&rest));
                self.reset_models();
                self.refresh_settings();
            }
            _ => {}
        }
    }

    fn backup_save(&mut self, endpoint: &str, key: &str, model: &str) {
        use xxt_core::aiproviders as ap;
        let problem = ap::problem(endpoint, key, model, false);
        if !problem.is_empty() {
            self.ctl().set_backup_problem(ss(problem));
            return;
        }
        let text = self.values.get("tiku.backup_providers").cloned().unwrap_or_default();
        let index = self.ctl().get_backup_index() as i64;
        let list = ap::save(&text, index, endpoint, key, model);
        self.ctl().set_backup_open(false);
        self.set_value("tiku.backup_providers", &ap::dump(&list));
    }

    // ------------------------------------------------------------------ data & privacy

    fn clear_account(&mut self) {
        if self.worker.is_some() {
            self.toast("任务运行中，停止后再清除账号数据。");
            return;
        }
        self.ask_confirm(
            "清除账号数据",
            "删除保存的账号、密码和 cookies？清除后需要重新填写才能运行。",
            "清除",
            true,
            |a| {
                account::clear_account_data(&data_dir(), Some(&config_path()));
                a.reload_config();
                a.refresh_data();
                a.toast("已清除账号、密码和 cookies。");
            },
        );
    }

    fn clear_logs(&mut self) {
        let mut removed = 0;
        for p in account::log_files(&data_dir()) {
            let ok = if p.file_name().is_some_and(|n| n == "gui.log") {
                std::fs::write(&p, "").is_ok()
            } else {
                std::fs::remove_file(&p).is_ok()
            };
            if ok {
                removed += 1;
            }
        }
        self.logs.clear();
        self.log_errors = 0;
        self.ctl().set_log_errors(0);
        self.refresh_data();
        self.toast(&format!("已清除运行日志（{removed} 个文件）。"));
    }

    fn reset_defaults(&mut self) {
        if self.worker.is_some() {
            self.toast("任务运行中，停止后再恢复默认设置。");
            return;
        }
        self.ask_confirm(
            "恢复默认设置",
            "除账号信息外，所有设置恢复为默认值。",
            "恢复默认",
            true,
            |a| {
                let keep: Vec<(String, String)> = ["username", "password", "use_cookies"]
                    .iter()
                    .map(|k| (k.to_string(), a.common(k, "")))
                    .collect();
                let _ = std::fs::remove_file(config_path());
                a.ini = load_config();
                for (k, v) in keep {
                    a.ini.set("common", &k, &v);
                }
                a.values = schema::read_values(&a.ini);
                a.save_config(false);
                a.refresh_all();
                a.toast("已恢复默认设置（账号信息保留）。");
            },
        );
    }

    fn set_telemetry(&mut self, on: bool) {
        self.values
            .insert("common.telemetry".into(), if on { "true" } else { "false" }.into());
        self.mark_dirty();
        telemetry::configure(on, Some(&data_dir()), "gui");
        self.refresh_data();
    }

    fn start_telemetry(&mut self) {
        // older configs have the old default (false): turned on once, the guide explains it
        if !prefs::get_bool("telemetry/asked", false) {
            prefs::set_bool("telemetry/asked", true);
            if self.values.get("common.telemetry").map(String::as_str) == Some("false") {
                self.values.insert("common.telemetry".into(), "true".into());
                self.mark_dirty();
            }
        }
        let on = self.values.get("common.telemetry").map(|v| v != "false").unwrap_or(true);
        telemetry::configure(on, Some(&data_dir()), "gui");
        telemetry::count("app.start");
        telemetry::gauge(&format!("cfg.preview_{}", self.ctl().get_preview_mode()), 1.0);
        std::thread::spawn(|| telemetry::flush(0.0));
        self.refresh_data();
    }

    pub fn note(&self, key: &str) {
        telemetry::count(key);
    }

    /// 反馈问题: the dialog keeps what was written last time until it is sent.
    fn feedback(&mut self) {
        self.ctl().set_feedback_open(true);
    }

    /// 调试工具 (debug builds only; the section is not in a release build's menu).
    fn debug_action(&mut self, action: &str) {
        use xxt_core::debugtools::{self as dt, FAKE_CLASS, OFFLINE};
        if !dt::available() {
            return;
        }
        let c = self.ctl();
        match action {
            "offline:1" | "offline:0" => {
                let on = action.ends_with('1');
                dt::set(&data_dir(), OFFLINE, on);
                c.set_debug_offline(on);
                self.toast(if on { "调试：已断网" } else { "调试：网络已恢复" });
            }
            "fakeclass:1" | "fakeclass:0" => {
                let on = action.ends_with('1');
                dt::set(&data_dir(), FAKE_CLASS, on);
                c.set_debug_fake_class(on);
                self.toast(if on {
                    "调试：下次开始任务时进入假上课"
                } else {
                    "调试：假上课已关闭"
                });
            }
            "exam:0" | "exam:1" => match dt::fake_exam_page(action.ends_with('1')) {
                Some(url) => {
                    winsys::open_url(&url);
                    self.toast("调试：已在浏览器里打开假练习页，切过去按屏幕读题的快捷键");
                }
                None => self.toast("调试：打不开假练习页"),
            },
            "hotfix" => crate::hotfixbadge::demo(self),
            "update" => crate::updater::fake(self),
            _ => crate::uiscript::do_step(self, action),
        }
    }

    /// The issue (title, body) the dialog would open now.
    pub(crate) fn feedback_issue(&self) -> (String, String) {
        let c = self.ctl();
        let description = c.get_feedback_text().to_string();
        let body = xxt_core::feedback::report(&data_dir(), &self.values, &description, &c.get_core_version(), c.get_feedback_log());
        (xxt_core::feedback::title(&description), body)
    }

    fn feedback_send(&mut self) {
        let (title, body) = self.feedback_issue();
        winsys::open_url(&telemetry::feedback_url(&body, &title));
        self.ctl().set_feedback_text(ss(""));
    }

    // ------------------------------------------------------------------ log / toast / confirm

    pub fn log(&mut self, level: &str, message: &str, time: &str) {
        let time: String = if time.is_empty() {
            now_hms()
        } else {
            time.split('.').next().unwrap_or(time).to_string()
        };
        if level == "ERROR" || level == "CRITICAL" {
            self.log_errors += 1;
            self.ctl().set_log_errors(self.log_errors);
        }
        // only the oldest lines go when the panel is full (a full reset rebuilds every row)
        if self.logs.row_count() >= LOG_LIMIT {
            self.logs.remove(0);
        }
        self.logs.push(LogLine {
            level: ss(level),
            time: ss(time),
            message: ss(message),
        });
    }

    fn set_log_filter(&mut self, filter: &str) {
        let filter = if LOG_FILTERS.contains(&filter) { filter } else { "ALL" };
        *self.log_filter.borrow_mut() = filter.to_string();
        self.log_view.reset();
        self.ctl().set_log_filter(ss(filter));
    }

    /// 复制当前日志: the lines the panel shows under the current filter (LogModel.visibleText).
    fn copy_logs(&mut self) {
        let text = visible_log_text(
            self.logs
                .iter()
                .map(|l| (l.time.to_string(), l.level.to_string(), l.message.to_string())),
            &self.log_filter.borrow(),
        );
        if text.is_empty() {
            self.toast("没有可复制的日志。");
        } else if winsys::set_clipboard(&text) {
            self.toast("已复制当前显示的日志。");
        } else {
            self.toast("复制失败：剪贴板被其他程序占用，请稍后再试。");
        }
    }

    pub fn toast(&mut self, text: &str) {
        self.ctl().set_toast(ss(text));
        self.toast_timer.start(TimerMode::SingleShot, Duration::from_millis(3600), || {
            with_app(|a| a.ctl().set_toast(ss("")))
        });
    }

    fn ask_confirm(&mut self, title: &str, text: &str, button: &str, danger: bool, then: impl FnOnce(&mut App) + 'static) {
        let c = self.ctl();
        c.set_confirm_title(ss(title));
        c.set_confirm_text(ss(text));
        c.set_confirm_button(ss(button));
        c.set_confirm_danger(danger);
        self.confirm_action = Some(Box::new(then));
        self.ctl().set_confirm_open(true);
    }

    // ------------------------------------------------------------------ run

    fn set_status(&self, text: &str, kind: &str) {
        self.ctl().set_status(ss(text));
        self.ctl().set_status_kind(ss(kind));
    }

    fn sync_running(&self) {
        self.ctl().set_running(self.worker.is_some() || self.restart_pending);
    }

    fn worker_args(mode: &str) -> Vec<String> {
        vec![
            mode.to_string(),
            config_path().to_string_lossy().into_owned(),
            data_dir().to_string_lossy().into_owned(),
        ]
    }

    fn base_env() -> Vec<(String, String)> {
        vec![
            ("XXTPLUS_VERSION".into(), APP_VERSION.into()),
            ("PYTHONUTF8".into(), "1".into()),
            ("PYTHONUNBUFFERED".into(), "1".into()),
        ]
    }

    fn start(&mut self) {
        if self.worker.is_some() {
            return;
        }
        self.restarts = 0;
        self.restart_pending = false;
        self.chosen_courses = None;
        self.prompt_answer = None;
        self.launch();
    }

    fn launch(&mut self) {
        if self.worker.is_some() {
            return;
        }
        let v = self.check_values();
        let p = xxt_core::settings::account_problem(&v, Some(&data_dir()));
        if !p.is_empty() {
            self.toast(&format!("{p}。"));
            return;
        }
        let p = xxt_core::settings::start_problem(&v, Some(&data_dir()), false);
        if !p.is_empty() {
            self.toast(&format!("{p}（设置 → 答题来源）"));
            return;
        }
        if !self.save_config(false) {
            return;
        }
        let Some((program, hot_env, hotfix)) = worker::task_program(true) else {
            self.toast("找不到任务运行组件");
            return;
        };
        let _ = std::fs::remove_file(pause_file());
        let _ = std::fs::remove_file(refresh_file());
        let mut env = Self::base_env();
        env.extend(hot_env);
        env.push(("CHAOXING_DESKTOP_PREVIEW".into(), "1".into()));
        env.push(("CHAOXING_PAUSE_FILE".into(), pause_file().to_string_lossy().into_owned()));
        env.push((
            "CHAOXING_PREVIEW_REFRESH_FILE".into(),
            refresh_file().to_string_lossy().into_owned(),
        ));
        self.generation += 1;
        let gen = self.generation;
        let start = |program: &std::path::Path, env: &[(String, String)]| {
            Worker::start(
                program,
                &Self::worker_args("--worker"),
                env,
                &data_dir(),
                move |text| ui(move |a| a.on_output(gen, &text, false)),
                move |code| ui(move |a| a.on_finished(gen, code)),
            )
        };
        let mut started = start(&program, &env);
        if started.is_err() && hotfix.as_ref().is_some_and(|h| h.program.is_some()) {
            // the hot fix's program does not start: this exe, as if there were no hot fix
            env.retain(|(k, _)| k != xxt_core::hotpatch::ENV_N && k != "XXTPLUS_OCR_MODEL");
            if let Some(own) = worker::worker_program() {
                started = start(&own, &env);
            }
        } else if let Some((_, text)) = hotfix.as_ref().and_then(|h| xxt_core::hotpatch::take_notice(&data_dir(), h)) {
            let (label, notes) = text.split_once('\n').unwrap_or((text.as_str(), ""));
            let c = self.ctl();
            c.set_hotfix_label(ss(label));
            c.set_hotfix_notes(ss(notes));
            c.set_hotfix_open(true);
        }
        let w = match started {
            Ok(w) => w,
            Err(e) => {
                self.toast(&format!("启动失败：{e}"));
                return;
            }
        };
        self.worker = Some(w);
        self.stopping = false;
        self.paused = false;
        self.ctl().set_paused(false);
        self.parser = Parser::new();
        self.tasks.clear();
        self.completed = 0;
        let c = self.ctl();
        c.set_current_course(ss(""));
        c.set_current_chapter(ss(""));
        c.set_completed_count(0);
        self.started_at = Instant::now();
        self.elapsed = 0;
        self.ctl().set_elapsed(ss("00:00"));
        self.clock
            .start(TimerMode::Repeated, Duration::from_secs(1), || with_app(|a| a.tick()));
        self.works.clear();
        self.work_sel = -1;
        self.show_work();
        self.manual.clear();
        self.clear_videos();
        self.set_status("正在运行", "running");
        self.sync_running();
        self.log("INFO", "任务进程已启动。", "");
        self.launched_at = Instant::now();
        self.last_output = Instant::now();
        self.last_look = Instant::now();
        self.waiting_input = false;
        self.hung = false;
        self.watchdog
            .start(TimerMode::Repeated, Duration::from_secs(60), || with_app(|a| a.check_hang()));
        if winsys::keep_awake(true) {
            self.awake = true;
            self.log("INFO", "运行期间不会自动睡眠（屏幕仍可关闭）。", "");
        }
    }

    fn tick(&mut self) {
        if self.paused {
            return;
        }
        self.elapsed = self.started_at.elapsed().as_secs();
        let (h, m, s) = (self.elapsed / 3600, self.elapsed / 60 % 60, self.elapsed % 60);
        self.ctl().set_elapsed(ss(if h > 0 {
            format!("{h}:{m:02}:{s:02}")
        } else {
            format!("{m:02}:{s:02}")
        }));
    }

    fn stop(&mut self) {
        if self.worker.is_none() {
            if self.restart_pending {
                self.restart_pending = false;
                self.restart_timer.stop();
                self.log("INFO", "已取消自动重新开始。", "");
                self.set_status("已停止", "idle");
                self.sync_running();
            }
            return;
        }
        self.set_paused(false);
        self.stopping = true;
        if let Some(w) = self.worker.as_mut() {
            w.stop(Duration::from_millis(1800));
        }
        self.log("WARNING", "已发送停止请求。", "");
    }

    fn set_paused(&mut self, value: bool) {
        if value {
            let _ = std::fs::create_dir_all(data_dir());
            if let Err(e) = std::fs::write(pause_file(), "paused") {
                self.toast(&format!("暂停失败：{e}"));
                return;
            }
        } else {
            let _ = std::fs::remove_file(pause_file());
        }
        if self.paused == value {
            return;
        }
        self.paused = value;
        self.ctl().set_paused(value);
        crate::preview::pause(value);
        if self.worker.is_some() {
            if value {
                self.set_status("已暂停", "paused");
            } else {
                self.started_at = Instant::now() - Duration::from_secs(self.elapsed);
                self.last_output = Instant::now();
                self.set_status("正在运行", "running");
            }
        }
    }

    fn pause(&mut self) {
        if self.worker.is_none() || self.paused {
            return;
        }
        self.set_paused(true);
        if self.paused {
            self.log("INFO", "已暂停：正在进行的请求完成后停下，视频观看时长不计入暂停的时间", "");
        }
    }

    fn resume(&mut self) {
        if self.worker.is_none() || !self.paused {
            return;
        }
        self.set_paused(false);
        self.log("INFO", "已继续运行", "");
    }

    fn write_stdin(&mut self, text: &str) {
        if let Some(w) = self.worker.as_mut() {
            w.write_line(text);
        }
    }

    fn on_output(&mut self, gen: u64, text: &str, final_: bool) {
        if gen != self.generation {
            return;
        }
        if !text.is_empty() {
            self.last_output = Instant::now();
        }
        for e in self.parser.feed(text, final_) {
            self.handle_event(e);
        }
    }

    fn handle_event(&mut self, e: Event) {
        if let Some(answer) = replay_answer(&e, self.chosen_courses.as_deref(), self.prompt_answer) {
            if matches!(e, Event::CourseList { .. }) {
                self.log("INFO", "自动重新开始：沿用之前选择的课程。", "");
            }
            self.write_stdin(&answer);
            return;
        }
        match e {
            Event::Log { level, message, time } => self.log(&level, &message, &time),
            Event::Activity { kind, value } => match kind.as_str() {
                "course" => self.ctl().set_current_course(ss(&value)),
                "chapter" => self.ctl().set_current_chapter(ss(&value)),
                "task_started" => self.task_start(&value),
                "task_pending" | "task_failed" => {
                    let state = &kind["task_".len()..];
                    self.task_finish(&value, state);
                    self.end_video(&value);
                }
                "task_finished" => {
                    self.completed += 1;
                    self.ctl().set_completed_count(self.completed);
                    self.task_finish(&value, "done");
                    self.end_video(&value);
                }
                _ => {}
            },
            Event::Progress {
                name,
                percent,
                done,
                total,
            } => {
                self.task_upsert(&name, Some(percent as i32), &done, &total);
                if let Some(i) = self.videos.iter().position(|v| v.title == name) {
                    if let Some(sec) = xxt_core::protocol::clock_seconds(&done) {
                        let v = &mut self.videos[i];
                        v.pos = sec;
                        v.percent = percent as i32;
                        v.progress = format!("{done} / {total}");
                        crate::preview::sync(&v.title, sec);
                    }
                    self.publish_videos();
                }
            }
            Event::VideoPreview {
                source,
                title,
                sources,
                message,
            } => self.on_video(&source, &title, sources, &message),
            Event::WorkPreview { phase, data } => self.on_work(&phase, &data),
            Event::ManualTask {
                course,
                chapter,
                kind,
                name,
                resolved,
                checking,
            } => self.on_manual(course, chapter, kind, name, resolved, checking),
            Event::CourseList { courses } => {
                self.waiting_input = true;
                self.open_courses(courses, false);
            }
            Event::Prompt { text } => {
                self.waiting_input = true;
                let c = self.ctl();
                c.set_prompt_text(ss(&text));
                c.set_prompt_countdown(60);
                c.set_prompt_open(true);
                self.prompt_timer.start(TimerMode::Repeated, Duration::from_secs(1), || {
                    with_app(|a| {
                        let left = a.ctl().get_prompt_countdown() - 1;
                        a.ctl().set_prompt_countdown(left.max(0));
                        if left <= 0 {
                            a.answer_prompt("y");
                        }
                    })
                });
            }
            Event::Notify { text } => self.toast(&text),
        }
    }

    fn answer_prompt(&mut self, answer: &str) {
        self.prompt_timer.stop();
        self.ctl().set_prompt_open(false);
        let yes = answer == "y";
        self.prompt_answer = Some(yes);
        self.waiting_input = false;
        self.write_stdin(if yes { "y" } else { "n" });
    }

    // ---- task list (models.TaskModel)

    fn task_find(&self, name: &str) -> Option<usize> {
        (0..self.tasks.row_count()).find(|&i| self.tasks.row_data(i).is_some_and(|t| t.name == name))
    }

    fn task_start(&mut self, name: &str) {
        match self.task_find(name) {
            Some(i) => {
                let mut t = self.tasks.row_data(i).unwrap();
                t.status = ss("running");
                t.percent = 0;
                self.tasks.set_row_data(i, t);
            }
            None => self.task_upsert(name, None, "", ""),
        }
    }

    fn task_finish(&mut self, name: &str, state: &str) {
        if self.task_find(name).is_none() {
            self.task_upsert(name, None, "", "");
        }
        if let Some(i) = self.task_find(name) {
            let mut t = self.tasks.row_data(i).unwrap();
            t.status = ss(state);
            if state == "done" {
                t.percent = 100;
            }
            self.tasks.set_row_data(i, t);
        }
    }

    fn task_upsert(&mut self, name: &str, percent: Option<i32>, done: &str, total: &str) {
        match self.task_find(name) {
            Some(i) => {
                let mut t = self.tasks.row_data(i).unwrap();
                if let Some(p) = percent {
                    t.percent = p;
                }
                if !done.is_empty() {
                    t.done = ss(done);
                    t.total = ss(total);
                }
                self.tasks.set_row_data(i, t);
            }
            None => {
                self.tasks.insert(
                    0,
                    TaskItem {
                        name: ss(name),
                        status: ss("running"),
                        percent: percent.unwrap_or(0),
                        done: ss(done),
                        total: ss(total),
                    },
                );
                while self.tasks.row_count() > 30 {
                    self.tasks.remove(self.tasks.row_count() - 1);
                }
            }
        }
    }

    fn tasks_finish_running(&mut self) {
        for i in 0..self.tasks.row_count() {
            let mut t = self.tasks.row_data(i).unwrap();
            if t.status == "running" {
                t.status = ss("stopped");
                self.tasks.set_row_data(i, t);
            }
        }
    }

    // ---- videos

    fn publish_videos(&mut self) {
        if self.video_sel >= self.videos.len() {
            self.video_sel = 0;
        }
        let items: Vec<VideoItem> = self
            .videos
            .iter()
            .map(|v| VideoItem {
                title: ss(&v.title),
                percent: v.percent,
                progress: ss(&v.progress),
                message: ss(""),
            })
            .collect();
        let c = self.ctl();
        c.set_videos(ModelRc::new(VecModel::from(items)));
        c.set_video_index(self.video_sel as i32);
        crate::preview::show(self);
    }

    fn clear_videos(&mut self) {
        self.videos.clear();
        self.video_sel = 0;
        self.publish_videos();
    }

    fn end_video(&mut self, title: &str) {
        if let Some(i) = self.videos.iter().position(|v| v.title == title) {
            self.videos.remove(i);
            self.video_sel = selection_after_removal(self.video_sel, i, self.videos.len());
            self.publish_videos();
        }
    }

    fn on_video(&mut self, source: &str, title: &str, sources: Vec<String>, message: &str) {
        if self.ctl().get_preview_mode() == "off" {
            return;
        }
        if source.is_empty() {
            if !message.is_empty() {
                self.toast(message);
            }
            return;
        }
        let list = if sources.is_empty() { vec![source.to_string()] } else { sources };
        let Some(local) = crate::preview::register(&list) else {
            self.log("WARNING", "视频地址不是超星域名，已忽略", "");
            return;
        };
        match self.videos.iter_mut().find(|v| v.title == title) {
            Some(v) => {
                v.sources = list;
                v.local = local;
            }
            None => self.videos.push(VideoEntry {
                title: title.to_string(),
                sources: list,
                local,
                pos: -1.0,
                percent: 0,
                progress: String::new(),
            }),
        }
        self.preview_noted.clear();
        self.publish_videos();
    }

    pub fn on_preview_problem(&mut self, url: &str, status: u16, reason: &str) {
        if self.worker.is_none() || !self.videos.iter().any(|v| v.sources.iter().any(|s| s == url)) {
            return;
        }
        let key = (url.to_string(), status);
        if !self.preview_noted.contains(&key) {
            self.preview_noted.push(key);
            self.note("preview.fail");
            let line = match status {
                502 => format!(
                    "视频预览：所有视频地址都暂时连不上{}，会自动重试（不影响任务运行）。",
                    if reason.is_empty() {
                        String::new()
                    } else {
                        format!("（原因：{reason}）")
                    }
                ),
                0 => "视频预览：视频多次加载失败，正在重新获取视频地址（不影响任务运行）。".into(),
                s => format!("视频预览：视频服务器拒绝了当前地址（HTTP {s}，可能已过期），正在重新获取（不影响任务运行）。"),
            };
            self.log("WARNING", &line, "");
        }
        if !preview_refresh_due(status, self.preview_refreshed_at) {
            return;
        }
        self.preview_refreshed_at = Some(Instant::now());
        let _ = std::fs::write(refresh_file(), "refresh");
    }

    fn set_preview_mode(&mut self, mode: &str) {
        if !["single", "grid", "off"].contains(&mode) || self.ctl().get_preview_mode() == mode {
            return;
        }
        prefs::set("ui/previewMode", mode);
        self.ctl().set_preview_mode(ss(mode));
        if mode == "off" {
            self.works.clear();
            self.work_sel = -1;
            self.show_work();
            self.clear_videos();
        } else if self.worker.is_some() && self.videos.is_empty() {
            let _ = std::fs::write(refresh_file(), "refresh");
        }
        crate::preview::show(self);
    }

    // ---- quizzes

    fn work_item(&mut self, title: &str, create: bool) -> Option<usize> {
        work_slot(&mut self.works, &mut self.work_sel, self.work_picked_at, title, create)
    }

    fn questions(data: &Value, pending: bool) -> Vec<QuestionItem> {
        let mut out = Vec::new();
        for (n, q) in data.get("questions").and_then(Value::as_array).into_iter().flatten().enumerate() {
            let s = |k: &str| q.get(k).map(xxt_core::util::py_str).unwrap_or_default();
            let t = s("type");
            let answer = s("answer");
            let options = match t.as_str() {
                "judgement" => String::new(),
                "single" | "multiple" => s("options")
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n"),
                _ => String::new(),
            };
            let shown_answer = if t == "judgement" {
                match answer.as_str() {
                    "true" => "正确".into(),
                    "false" => "错误".into(),
                    other => other.to_string(),
                }
            } else {
                answer
            };
            out.push(QuestionItem {
                index: q.get("index").and_then(Value::as_i64).unwrap_or(n as i64 + 1) as i32,
                qtype: ss(type_label(&t)),
                title: ss(s("title")),
                options: ss(options),
                answer: ss(if pending { String::new() } else { shown_answer }),
                source: ss(if pending { String::new() } else { s("source") }),
                origin: ss(s("origin")),
            });
        }
        out
    }

    fn on_work(&mut self, phase: &str, data: &Value) {
        if phase == "submitted" || phase == "saved" {
            self.completed += 1;
            self.ctl().set_completed_count(self.completed);
        }
        if self.ctl().get_preview_mode() == "off" {
            return;
        }
        let title = data.get("title").map(xxt_core::util::py_str).unwrap_or_default();
        match phase {
            "questions" | "filled" => {
                let t = if title.is_empty() { "章节检测".to_string() } else { title };
                let i = self.work_item(&t, true).unwrap();
                let w = &mut self.works[i];
                w.questions = Self::questions(data, phase == "questions");
                w.phase = phase.into();
                w.status = if phase == "questions" {
                    "正在查找答案".into()
                } else if data.get("submit").is_some_and(xxt_core::util::truthy) {
                    "正在提交".into()
                } else {
                    "仅保存，不提交".into()
                };
            }
            _ => {
                let Some(i) = self.work_item(&title, false) else { return };
                let w = &mut self.works[i];
                w.phase = phase.into();
                w.status = match phase {
                    "submitted" => "已提交".into(),
                    "saved" => "已保存".into(),
                    "failed" => format!("提交失败：{}", data.get("msg").map(xxt_core::util::py_str).unwrap_or_default()),
                    _ => w.status.clone(),
                };
            }
        }
        self.show_work();
    }

    fn show_work(&mut self) {
        let c = self.ctl();
        c.set_work_count(self.works.len() as i32);
        c.set_work_index(self.work_sel);
        match self.works.get(self.work_sel.max(0) as usize).filter(|_| self.work_sel >= 0) {
            Some(w) => {
                c.set_work_title(ss(&w.title));
                c.set_work_status(ss(&w.status));
                c.set_work_phase(ss(&w.phase));
                show_questions(&self.shown_questions, &mut self.shown_work, &w.title, &w.questions);
            }
            None => {
                c.set_work_title(ss(""));
                c.set_work_status(ss(""));
                c.set_work_phase(ss(""));
                self.shown_questions.set_vec(vec![]);
            }
        }
    }

    // ---- 需要手动完成

    fn push_configured(&self) -> bool {
        let p = self.values.get("notification.provider").cloned().unwrap_or_default();
        let url = self.values.get("notification.url").cloned().unwrap_or_default();
        !p.trim().is_empty() && p != "Local" && !url.trim().is_empty()
    }

    fn on_manual(&mut self, course: String, chapter: String, kind: String, name: String, resolved: bool, checking: bool) {
        if checking {
            let what = if name.is_empty() {
                kind.clone()
            } else {
                format!("{kind}「{name}」")
            };
            self.toast(&format!("{what}可能需要手动完成，正在确认中…"));
            return;
        }
        let found = (0..self.manual.row_count()).find(|&i| self.manual.row_data(i).is_some_and(|m| m.course == course && m.name == name));
        if resolved {
            if let Some(i) = found {
                self.manual.remove(i);
                self.toast(&format!("「{name}」已自动完成，不需要手动处理了"));
                if self.manual.row_count() == 0 {
                    self.manual_close();
                }
            }
            return;
        }
        if (0..self.manual.row_count()).any(|i| {
            self.manual
                .row_data(i)
                .is_some_and(|m| m.course == course && m.chapter == chapter && m.kind == kind && m.name == name)
        }) {
            return;
        }
        self.manual.push(ManualItem {
            course: ss(&course),
            chapter: ss(&chapter),
            kind: ss(&kind),
            name: ss(&name),
        });
        if self.push_configured() {
            self.toast(&format!("发现需要手动完成的{kind}，已推送提醒"));
        } else {
            self.ctl().set_manual_countdown(60);
            self.ctl().set_manual_open(true);
            self.manual_timer.start(TimerMode::Repeated, Duration::from_secs(1), || {
                with_app(|a| {
                    let left = a.ctl().get_manual_countdown() - 1;
                    a.ctl().set_manual_countdown(left.max(0));
                    if left <= 0 {
                        a.manual_close();
                    }
                })
            });
        }
    }

    fn manual_close(&mut self) {
        self.manual_timer.stop();
        self.ctl().set_manual_open(false);
    }

    // ---- end of a run

    fn on_finished(&mut self, gen: u64, code: i32) {
        if gen != self.generation {
            return;
        }
        self.on_output(gen, "", true);
        self.set_paused(false);
        self.clock.stop();
        self.watchdog.stop();
        let _ = std::fs::remove_file(refresh_file());
        if self.awake {
            winsys::keep_awake(false);
            self.awake = false;
        }
        self.tasks_finish_running();
        let ok = code == 0;
        let (stopped, unexpected) = exit_kind(code, self.stopping);
        self.stopping = false;
        if stopped {
            self.log("INFO", "任务已停止。", "");
        } else if code == EXIT_STOPPED {
            self.log("ERROR", "任务已停止，原因见上方日志。", "");
        } else if !self.hung {
            self.log(if ok { "INFO" } else { "ERROR" }, &format!("任务进程结束，退出码：{code}"), "");
        }
        self.worker = None;
        self.prompt_timer.stop();
        self.ctl().set_prompt_open(false);
        if self.ctl().get_courses_open() && !self.ctl().get_courses_select() {
            self.ctl().set_courses_open(false);
        }
        self.clear_videos();
        if unexpected && self.schedule_restart(code) {
            self.sync_running();
            return;
        }
        self.sync_running();
        if stopped {
            self.set_status("已停止", "idle");
        } else {
            self.set_status(if ok { "已完成" } else { "已退出" }, if ok { "done" } else { "error" });
            if self.ctl().get_alert_on_finish() {
                crate::tray::notify(
                    "Lumi 课光",
                    if ok {
                        "任务已完成"
                    } else {
                        "任务已退出，请查看日志"
                    },
                );
                crate::flash_window(self);
            }
        }
    }

    fn schedule_restart(&mut self, code: i32) -> bool {
        let Some(next) = next_restart(self.restarts, self.launched_at.elapsed()) else {
            self.log("ERROR", &format!("任务进程连续 {MAX_RESTARTS} 次意外退出，已停止。请查看上面的日志；确认账号、网络和设置都正常后重新开始，超星会保留已看的进度。"), "");
            return false;
        };
        self.restarts = next;
        if self.hung {
            self.note("worker.hang");
        } else if !crash_already_reported(code) {
            self.note("worker.crash");
        }
        self.note("worker.restart");
        let reason = if self.hung {
            "长时间没有响应".to_string()
        } else {
            format!("意外退出（退出码 {code}）")
        };
        self.log(
            "WARNING",
            &format!(
                "任务进程{reason}，{} 秒后自动重新开始（第 {}/{MAX_RESTARTS} 次），超星会保留已看的进度。",
                RESTART_DELAY.as_secs(),
                self.restarts
            ),
            "",
        );
        self.restart_pending = true;
        self.set_status("即将重新开始", "paused");
        self.restart_timer.start(TimerMode::SingleShot, RESTART_DELAY, || {
            with_app(|a| {
                if !a.restart_pending || a.worker.is_some() {
                    return;
                }
                a.restart_pending = false;
                a.launch();
                if a.worker.is_none() {
                    a.set_status("已退出", "error");
                    a.sync_running();
                }
            })
        });
        true
    }

    fn check_hang(&mut self) {
        let gap = std::mem::replace(&mut self.last_look, Instant::now()).elapsed();
        if slept(gap) {
            self.last_output = Instant::now();
        }
        let silent = self.last_output.elapsed();
        if !is_hung(self.worker.is_some(), self.paused || self.waiting_input || self.stopping, silent) {
            return;
        }
        self.hung = true;
        self.log(
            "WARNING",
            &format!("任务已经 {} 分钟没有任何输出，可能卡住了，正在结束任务进程…", silent.as_secs() / 60),
            "",
        );
        if let Some(w) = self.worker.as_ref() {
            w.kill();
        }
    }

    // ------------------------------------------------------------------ courses

    fn open_courses(&mut self, list: Vec<Value>, select: bool) {
        let current: Vec<String> = self.common("course_list", "").split(',').map(|s| s.trim().to_string()).collect();
        self.courses.clear();
        for c in &list {
            let s = |k: &str| c.get(k).map(xxt_core::util::py_str).unwrap_or_default();
            let id = s("courseId");
            self.courses.push(CourseItem {
                picked: select && current.contains(&id),
                id: ss(&id),
                clazz: ss(s("clazzId")),
                title: ss(s("title")),
                teacher: ss(s("teacher")),
            });
        }
        self.ctl().set_courses_select(select);
        self.update_picked();
        self.ctl().set_courses_open(true);
    }

    fn update_picked(&self) {
        let n = self.picked_ids().len() as i32;
        self.ctl().set_courses_picked(n);
    }

    fn picked_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        for i in 0..self.courses.row_count() {
            let c = self.courses.row_data(i).unwrap();
            if c.picked && !ids.contains(&c.id.to_string()) {
                ids.push(c.id.to_string());
            }
        }
        ids
    }

    fn courses_done(&mut self, ok: bool) {
        self.ctl().set_courses_open(false);
        let select = self.ctl().get_courses_select();
        let ids = self.picked_ids();
        if select {
            if ok {
                self.set_common("course_list", &ids.join(","));
                self.refresh_basic();
            }
            return;
        }
        if !ok {
            self.stop();
            return;
        }
        let joined = ids.join(",");
        self.chosen_courses = Some(joined.clone());
        self.waiting_input = false;
        self.write_stdin(&joined);
        self.log(
            "INFO",
            &format!(
                "已选择课程：{}",
                if ids.is_empty() {
                    "全部课程".to_string()
                } else {
                    ids.join(", ")
                }
            ),
            "",
        );
    }

    fn detect_courses(&mut self) {
        if self.ctl().get_detect_state() == "running" || self.worker.is_some() {
            return;
        }
        if !self.account_configured() {
            self.toast("请先在设置中填写账号和密码，或开启 cookies 登录。");
            return;
        }
        if !self.save_config(false) {
            return;
        }
        let Some((program, hot_env, _)) = worker::task_program(false) else {
            self.toast("找不到任务运行组件");
            return;
        };
        let mut env = Self::base_env();
        env.extend(hot_env);
        self.detect_gen += 1;
        let gen = self.detect_gen;
        let buffer = std::sync::Arc::new(parking_lot::Mutex::new(String::new()));
        let b2 = buffer.clone();
        let started = Worker::start(
            &program,
            &Self::worker_args("--list-courses"),
            &env,
            &data_dir(),
            move |t| b2.lock().push_str(&t),
            move |code| {
                let text = std::mem::take(&mut *buffer.lock());
                ui(move |a| a.on_courses(gen, &text, code));
            },
        );
        match started {
            Ok(w) => {
                self.ctl().set_detect_state(ss("running"));
                self.log("INFO", "正在登录并识别课程…", "");
                // 90 s at most
                let w = std::sync::Arc::new(parking_lot::Mutex::new(Some(w)));
                let w2 = w.clone();
                Timer::single_shot(Duration::from_secs(90), move || {
                    if let Some(w) = w2.lock().take() {
                        w.kill();
                    }
                });
                // the timer's closure keeps the worker until then (this used to leak the Arc)
                drop(w);
            }
            Err(e) => self.toast(&format!("启动失败：{e}")),
        }
    }

    fn on_courses(&mut self, gen: u64, text: &str, code: i32) {
        if gen != self.detect_gen {
            return;
        }
        let courses = match parse_courses_output(text, code) {
            Ok(c) => c,
            Err(err) => {
                self.courses_failed(&err);
                return;
            }
        };
        prefs::set("courses/known", &serde_json::to_string(&courses).unwrap_or_else(|_| "[]".into()));
        self.known_courses = courses.clone();
        self.ctl().set_detect_state(ss("done"));
        self.log("SUCCESS", &format!("识别到 {} 门课程", courses.len()), "");
        self.open_courses(courses, true);
    }

    fn courses_failed(&mut self, err: &str) {
        self.ctl().set_detect_state(ss("error"));
        self.log("ERROR", &format!("识别课程失败：{err}"), "");
        self.toast(&format!("识别课程失败：{err}"));
        self.ctl().set_course_names(ss(format!("识别课程失败：{err}")));
        self.ctl().set_course_names_error(true);
    }

    // ------------------------------------------------------------------ first-run guide

    fn open_guide_if_needed(&mut self) {
        if std::env::var("CHAOXING_DESKTOP_ONBOARDING").as_deref() == Ok("1") {
            self.open_guide(ONBOARDING_STEPS.iter().map(|(s, _)| *s).collect(), false);
            return;
        }
        let (steps, new_only) = onboarding_plan(
            &prefs::get_or("onboarding/done", "false"),
            prefs::get_i64("onboarding/version", 0),
            &prefs::get_or("onboarding/disclaimerVersion", ""),
        );
        if !steps.is_empty() {
            self.open_guide(steps, new_only);
        }
    }

    fn open_guide(&mut self, ids: Vec<&'static str>, new_only: bool) {
        let need_disclaimer = ids.contains(&"disclaimer");
        let mut order: Vec<&'static str> = Vec::new();
        for id in ids {
            let id = if id == "disclaimer" { "welcome" } else { id };
            // a new user sets these on the other pages (自动完成, 答题来源, 开始使用)
            if !new_only && (id == "auto" || id == "telemetry" || id.starts_with("upgrade")) {
                continue;
            }
            if !order.contains(&id) {
                order.push(id);
            }
        }
        if order.is_empty() {
            order = vec!["welcome", "account", "advanced", "start"];
        }
        self.guide_order = order;
        self.guide_pos = 0;
        self.account_skipped = false;
        self.guide_typed.clear();
        let c = self.ctl();
        c.set_guide_new_only(new_only);
        c.set_need_disclaimer(need_disclaimer);
        c.set_agreed(false);
        c.set_typed_count(0);
        c.set_matched_count(0);
        let titles: Vec<SharedString> = self
            .guide_order
            .iter()
            .map(|id| {
                ss(match *id {
                    "welcome" => {
                        if need_disclaimer {
                            "欢迎与声明"
                        } else {
                            "欢迎"
                        }
                    }
                    "account" => "账号",
                    "auto" => "自动完成",
                    "advanced" => "答题来源",
                    "telemetry" => "匿名统计",
                    "upgrade" => "1.1.0 新功能",
                    "upgrade_settings" => "答题设置",
                    "upgrade_120" => "1.2.0 新功能",
                    "upgrade_look" => "外观",
                    "upgrade_screen" => "屏幕读题",
                    _ => "开始使用",
                })
            })
            .collect();
        c.set_guide_steps(ModelRc::new(VecModel::from(titles)));
        c.set_guide_open(true);
        self.refresh_guide();
    }

    fn refresh_guide(&self) {
        let c = self.ctl();
        let step = self.guide_order.get(self.guide_pos).copied().unwrap_or("welcome");
        c.set_guide_index(self.guide_pos as i32);
        c.set_guide_step(ss(step));
        c.set_guide_account_skipped(self.account_skipped);
        let rows = match step {
            "auto" => fields::rows(&["auto"], &self.values, false),
            "advanced" => {
                let others: Vec<String> = fields::group_ids().into_iter().filter(|g| g != "auto").collect();
                let refs: Vec<&str> = others.iter().map(String::as_str).collect();
                fields::rows(&refs, &self.values, c.get_more_open())
            }
            "upgrade_settings" => {
                c.set_guide_ai_mode(ss(xxt_core::answer::AiMode::parse(
                    self.values.get("tiku.ai_mode").map(String::as_str).unwrap_or(""),
                )
                .key()));
                let get = |k: &str| self.values.get(&format!("tiku.{k}")).cloned().unwrap_or_default();
                c.set_guide_ai_count(
                    xxt_core::aiproviders::profiles(get)
                        .iter()
                        .filter(|p| !p.endpoint.trim().is_empty())
                        .count() as i32,
                );
                let groups = fields::group_ids();
                let refs: Vec<&str> = groups.iter().map(String::as_str).collect();
                fields::rows(&refs, &self.values, true)
                    .into_iter()
                    .filter(|f| UPGRADE_FIELDS.contains(&f.id.as_str()))
                    .collect()
            }
            "start" if !c.get_guide_new_only() => fields::rows(&["auto"], &self.values, false),
            _ => vec![],
        };
        fields::sync(&self.guide_rows, rows, &self.editing);
        let (can, problem) = match step {
            "welcome" if c.get_need_disclaimer() => (c.get_agreed(), String::new()),
            "advanced" => {
                let p = xxt_core::settings::guide_problem(&self.values, false);
                (p.is_empty(), p)
            }
            _ => (true, String::new()),
        };
        c.set_guide_can_next(can);
        c.set_guide_problem(ss(problem));
    }

    fn disclaimer_typed(&mut self, text: &str) {
        self.guide_typed = text.to_string();
        let typed = normalize_ws(text);
        let target = normalize_ws(DISCLAIMER);
        let matched = typed.iter().zip(target.iter()).take_while(|(a, b)| a == b).count();
        let c = self.ctl();
        c.set_typed_count(typed.len() as i32);
        c.set_matched_count(matched as i32);
        c.set_agreed(typed == target);
        self.refresh_guide();
    }

    fn guide_next(&mut self) {
        let step = self.guide_order.get(self.guide_pos).copied().unwrap_or("start");
        if !self.ctl().get_guide_can_next() {
            return;
        }
        if step == "account" {
            self.account_skipped = false;
        }
        if ["account", "auto", "advanced", "upgrade_settings"].contains(&step) && !self.save_config(true) {
            return;
        }
        if step == "welcome" && self.ctl().get_need_disclaimer() {
            prefs::set("onboarding/disclaimerVersion", &DISCLAIMER_VERSION.to_string());
        }
        if self.guide_pos + 1 < self.guide_order.len() {
            self.guide_pos += 1;
            self.ctl().set_more_open(false);
            self.refresh_guide();
        } else {
            self.finish_guide();
        }
    }

    fn guide_back(&mut self) {
        if self.guide_pos > 0 {
            self.guide_pos -= 1;
            self.refresh_guide();
        }
    }

    fn guide_later(&mut self) {
        let step = self.guide_order.get(self.guide_pos).copied().unwrap_or("start");
        match step {
            "account" => {
                self.account_skipped = true;
                self.guide_pos = (self.guide_pos + 1).min(self.guide_order.len() - 1);
            }
            "advanced" => {
                self.save_config(true);
                self.guide_pos = self.guide_order.len() - 1;
            }
            _ => self.guide_pos = (self.guide_pos + 1).min(self.guide_order.len() - 1),
        }
        self.refresh_guide();
    }

    fn guide_skip(&mut self) {
        if self.ctl().get_need_disclaimer() && !self.ctl().get_agreed() {
            self.toast("请先写完免责声明");
            return;
        }
        self.finish_guide();
    }

    fn finish_guide(&mut self) {
        if self.dirty {
            self.save_config(true);
        }
        prefs::set_bool("onboarding/done", true);
        prefs::set("onboarding/version", &ONBOARDING_VERSION.to_string());
        prefs::set("onboarding/disclaimerVersion", &DISCLAIMER_VERSION.to_string());
        let c = self.ctl();
        c.set_guide_open(false);
        c.set_page(ss(if self.account_skipped { "settings" } else { "run" }));
        if self.account_skipped {
            c.set_section(ss("account"));
        }
        self.refresh_all();
    }

    fn restart_guide(&mut self) {
        prefs::set_bool("onboarding/done", false);
        self.open_guide(
            ONBOARDING_STEPS.iter().map(|(s, _)| *s).filter(|s| *s != "disclaimer").collect(),
            false,
        );
    }

    // ------------------------------------------------------------------ shutdown

    pub fn shutdown(&mut self) {
        if self.dirty {
            self.save_config(true);
        }
        telemetry::count("app.exit");
        telemetry::gauge(&format!("cfg.preview_{}", self.ctl().get_preview_mode()), 1.0);
        telemetry::save("app");
        let _ = std::fs::remove_file(pause_file());
        if let Some(w) = self.worker.take() {
            w.kill();
        }
        if self.awake {
            winsys::keep_awake(false);
        }
        crate::preview::shutdown();
        telemetry::flush(2.0);
    }

    pub fn has_run(&self) -> bool {
        self.worker.is_some() || self.restart_pending
    }
}

// ---------------------------------------------------------------------- callbacks

fn connect() {
    APP.with(|cell| {
        let b = cell.borrow();
        let app = b.as_ref().unwrap();
        let c = app.w.global::<Ctl>();
        macro_rules! on {
            // rustfmt writes an empty parameter list `| |` as the single token `||`
            ($m:ident, || $body:expr) => {
                c.$m(move || { with_app(move |a| { let _ = &a; ($body)(a) }) });
            };
            ($m:ident, | $($p:ident : $t:ty),* | $body:expr) => {
                c.$m(move |$($p: $t),*| { $(let $p = $p.clone();)* with_app(move |a| { let _ = &a; ($body)(a) }) });
            };
        }
        on!(on_start, || |a: &mut App| a.start());
        on!(on_stop, || |a: &mut App| {
            if a.worker.is_some() {
                a.ask_confirm(
                    "停止任务",
                    "立即结束当前任务进程？未完成的章节可在下次启动时重试。",
                    "停止",
                    true,
                    |a| a.stop(),
                );
            } else {
                a.stop();
            }
        });
        on!(on_pause, || |a: &mut App| a.pause());
        on!(on_resume, || |a: &mut App| a.resume());
        on!(on_set_course_list, |t: SharedString| move |a: &mut App| {
            a.set_common("course_list", t.trim());
            a.refresh_course_names();
        });
        on!(on_detect_courses, || |a: &mut App| a.detect_courses());
        on!(on_set_jobs, |n: i32| move |a: &mut App| {
            a.set_common("jobs", &n.to_string());
            a.ctl().set_jobs(n);
        });
        on!(on_set_notopen, |v: SharedString| move |a: &mut App| {
            a.set_common("notopen_action", &v);
            a.ctl().set_notopen_action(v);
        });
        on!(on_set_preview_mode, |m: SharedString| move |a: &mut App| a.set_preview_mode(&m));
        on!(on_set_log_filter, |f: SharedString| move |a: &mut App| a.set_log_filter(&f));
        on!(on_copy_logs, || |a: &mut App| a.copy_logs());
        on!(on_pick_video, |i: i32| move |a: &mut App| {
            if (i as usize) < a.videos.len() {
                a.video_sel = i as usize;
                a.publish_videos();
            }
        });
        on!(on_pick_work, |i: i32| move |a: &mut App| {
            if (i as usize) < a.works.len() {
                a.work_sel = i;
                a.work_picked_at = Some(Instant::now());
                a.show_work();
            }
        });
        on!(on_show_panel, |work: bool| move |a: &mut App| {
            a.ctl().set_showing_work(work);
            crate::preview::show(a);
        });
        on!(on_video_area, |x: f32, y: f32, w: f32, h: f32, v: bool| move |a: &mut App| {
            crate::preview::place(a, x, y, w, h, v)
        });

        on!(on_pick_section, |id: SharedString| move |a: &mut App| a.pick_section(&id));
        on!(on_field_changed, |id: SharedString, v: SharedString| move |a: &mut App| {
            // the row being typed in stays (fields::sync): it keeps the focus
            a.editing = id.to_string();
            a.set_value(&id, &v);
            a.editing.clear();
        });
        on!(on_toggle_more, || |a: &mut App| {
            let open = !a.ctl().get_more_open();
            a.ctl().set_more_open(open);
            a.refresh_settings();
        });
        on!(on_set_account, |u: SharedString, p: SharedString| move |a: &mut App| {
            a.set_common("username", u.trim());
            a.set_common("password", &p);
            a.ctl().set_account_configured(a.account_configured());
            a.refresh_alerts();
        });
        on!(on_set_use_cookies, |v: bool| move |a: &mut App| {
            a.set_common("use_cookies", if v { "true" } else { "false" });
            a.refresh_basic();
            a.refresh_data();
        });
        on!(on_set_retry_interval, |v: f32| move |a: &mut App| a
            .set_common("retry_interval", &format!("{}", (v as f64 * 10.0).round() / 10.0)));
        on!(on_set_close_action, |v: SharedString| move |a: &mut App| {
            prefs::set("ui/closeAction", &v);
            a.ctl().set_close_action(v);
        });
        on!(on_set_learning, |on: bool, n: i32| move |a: &mut App| {
            a.set_common("add_learning_count", if on { "true" } else { "false" });
            a.set_common("target_count", &n.to_string());
            a.ctl().set_add_learning_count(on);
            a.ctl().set_target_count(n);
        });
        on!(on_pick_hue, |h: f32| move |a: &mut App| a
            .set_pref("ui/accent", &palette::hex(palette::from_hue(h))));
        on!(on_set_pref, |k: SharedString, v: SharedString| move |a: &mut App| a
            .set_pref(&k, &v));
        on!(on_set_telemetry, |v: bool| move |a: &mut App| a.set_telemetry(v));
        on!(on_open_data_dir, || |_a: &mut App| {
            let _ = std::fs::create_dir_all(data_dir());
            winsys::open_path(&data_dir());
        });
        on!(on_open_config, || |a: &mut App| {
            if !config_path().exists() {
                a.save_config(true);
            }
            winsys::open_path(&config_path());
        });
        on!(on_reload_config, || |a: &mut App| {
            if a.worker.is_some() {
                a.toast("任务运行中，停止后再重新载入配置。");
                return;
            }
            a.reload_config();
            a.toast("已重新载入配置文件。");
        });
        on!(on_clear_logs, || |a: &mut App| a.clear_logs());
        on!(on_clear_account, || |a: &mut App| a.clear_account());
        on!(on_reset_defaults, || |a: &mut App| a.reset_defaults());
        on!(on_feedback, || |a: &mut App| a.feedback());
        on!(on_feedback_send, |send: bool| move |a: &mut App| {
            a.ctl().set_feedback_open(false);
            if send {
                a.feedback_send();
            }
        });
        on!(on_open_url, |u: SharedString| move |_a: &mut App| winsys::open_url(&u));
        on!(on_restart_guide, || |a: &mut App| a.restart_guide());
        on!(on_debug, |action: SharedString| move |a: &mut App| a.debug_action(&action));
        on!(on_check_update, || |a: &mut App| crate::updater::check(a, true));
        on!(on_show_update, || |a: &mut App| a.ctl().set_update_open(true));
        on!(on_install_update, || |a: &mut App| crate::updater::install(a));
        on!(on_update_close, || |a: &mut App| a.ctl().set_update_open(false));
        on!(on_hotfix_close, || |a: &mut App| {
            a.ctl().set_hotfix_open(false);
            crate::hotfixbadge::closed(a);
        });
        on!(on_set_update_auto, |v: bool| move |a: &mut App| {
            prefs::set_bool("update/autoCheck", v);
            a.ctl().set_update_auto(v);
        });

        on!(on_toggle_provider, |v: SharedString| move |a: &mut App| a.toggle_provider(&v));
        on!(on_set_answer_mode, |m: SharedString| move |a: &mut App| a.set_answer_mode(&m));
        on!(on_pick_model, |m: SharedString| move |a: &mut App| a.models_action("pick", &m));
        on!(on_toggle_model, |m: SharedString| move |a: &mut App| a.models_action("toggle", &m));
        on!(on_refresh_models, || |a: &mut App| a.refresh_models(true));
        on!(on_test_ai, || |a: &mut App| a.test_ai());
        on!(on_detect_local, || |a: &mut App| a.detect_local());
        on!(on_backup_action, |act: SharedString, i: i32| move |a: &mut App| a
            .backup_action(&act, i));
        on!(on_open_picker, |b: bool| move |a: &mut App| a.open_picker(b));
        on!(on_close_picker, || |a: &mut App| a.ctl().set_picker_open(false));
        on!(on_picker_region_changed, |r: SharedString| move |a: &mut App| {
            a.ctl().set_picker_region(r);
            a.ctl().set_custom_problem(ss(""));
            a.fill_picker();
        });
        on!(on_picker_choose, |e: SharedString| move |a: &mut App| a.picker_choose(&e));
        on!(on_add_custom, |n: SharedString, e: SharedString| move |a: &mut App| a
            .add_custom(&n, &e));
        on!(on_remove_custom, |e: SharedString| move |a: &mut App| a.remove_custom(&e));
        on!(on_backup_save, |e: SharedString, k: SharedString, m: SharedString| {
            move |a: &mut App| a.backup_save(&e, &k, &m)
        });
        on!(on_backup_cancel, || |a: &mut App| a.ctl().set_backup_open(false));

        on!(on_toggle_course, |i: i32| move |a: &mut App| {
            if let Some(mut c) = a.courses.row_data(i as usize) {
                c.picked = !c.picked;
                a.courses.set_row_data(i as usize, c);
                a.update_picked();
            }
        });
        on!(on_courses_all, |on: bool| move |a: &mut App| {
            for i in 0..a.courses.row_count() {
                let mut c = a.courses.row_data(i).unwrap();
                c.picked = on;
                a.courses.set_row_data(i, c);
            }
            a.update_picked();
        });
        on!(on_courses_done, |ok: bool| move |a: &mut App| a.courses_done(ok));
        on!(on_prompt_answer, |v: SharedString| move |a: &mut App| a.answer_prompt(&v));
        on!(on_manual_close, || |a: &mut App| a.manual_close());
        on!(on_close_choice, |choice: SharedString, remember: bool| move |a: &mut App| {
            a.ctl().set_close_open(false);
            if choice == "cancel" {
                return;
            }
            if remember {
                prefs::set("ui/closeAction", &choice);
                a.ctl().set_close_action(choice.clone());
            }
            if choice == "tray" {
                crate::hide_to_tray(a);
            } else {
                crate::quit(a);
            }
        });
        on!(on_confirm, |ok: bool| move |a: &mut App| {
            a.ctl().set_confirm_open(false);
            if let Some(f) = a.confirm_action.take() {
                if ok {
                    f(a);
                }
            }
        });

        on!(on_disclaimer_typed, |t: SharedString| move |a: &mut App| a.disclaimer_typed(&t));
        on!(on_guide_next, || |a: &mut App| a.guide_next());
        on!(on_guide_back, || |a: &mut App| a.guide_back());
        on!(on_guide_skip, || |a: &mut App| a.guide_skip());
        on!(on_guide_later, || |a: &mut App| a.guide_later());

        on!(on_minimize, || |a: &mut App| crate::window_minimize(a));
        on!(on_screen_read, || |a: &mut App| crate::screenread::read_behind(a));
        c.on_screen_stop(crate::screenread::stop);
        on!(on_toggle_maximize, || |a: &mut App| crate::window_toggle_maximize(a));
        on!(on_close_window, || |a: &mut App| crate::request_close(a));
        on!(on_drag_window, || |a: &mut App| crate::window_drag(a));
        on!(on_resize_window, |side: SharedString| move |a: &mut App| crate::window_resize(
            a, &side
        ));
    });
}

#[cfg(test)]
mod tests {
    // every system's steps; `onboarding_plan` leaves 屏幕读题 out on macOS
    use super::every_onboarding_step as onboarding_plan;
    use super::*;

    #[test]
    fn log_filter_groups_and_visible_text_match_python() {
        let lines = |v: &[(&str, &str, &str)]| -> Vec<(String, String, String)> {
            v.iter().map(|(t, l, m)| (t.to_string(), l.to_string(), m.to_string())).collect()
        };
        let all = lines(&[
            ("10:00:01", "INFO", "开始"),
            ("10:00:02", "SUCCESS", "登录成功"),
            ("10:00:03", "WARNING", "网络慢"),
            ("10:00:04", "ERROR", "出错"),
            ("10:00:05", "CRITICAL", "崩溃"),
        ]);
        assert_eq!(visible_log_text(all.clone(), "ALL").lines().count(), 5);
        assert_eq!(
            visible_log_text(all.clone(), "INFO"),
            "10:00:01 INFO     开始
10:00:02 SUCCESS  登录成功"
        );
        assert_eq!(visible_log_text(all.clone(), "WARNING"), "10:00:03 WARNING  网络慢");
        assert_eq!(visible_log_text(all.clone(), "ERROR").lines().count(), 2);
        // unknown filter shows everything; a line without time is trimmed
        assert_eq!(visible_log_text(all, "bogus").lines().count(), 5);
        assert_eq!(visible_log_text(lines(&[("", "INFO", "x")]), "ALL"), "INFO     x");
        assert!(LOG_FILTERS.iter().all(|f| log_accepts(f, "ERROR") == matches!(*f, "ALL" | "ERROR")));
    }

    #[test]
    fn close_action_defaults_migrates_and_ignores_bad_values() {
        assert_eq!(close_action("", None), "ask");
        assert_eq!(close_action("", Some("true")), "ask");
        // 1.2.x: closeToTray=false meant "quit"
        assert_eq!(close_action("", Some("false")), "quit");
        assert_eq!(close_action("", Some("False")), "quit");
        for v in ["ask", "tray", "quit"] {
            assert_eq!(close_action(v, Some("false")), v);
        }
        // hand-edited / unknown values used to select no option and act as "ask" silently
        assert_eq!(close_action("minimize", None), "ask");
        assert_eq!(close_action("TRAY", None), "ask");
    }

    #[test]
    fn plan_matches_python() {
        let (s, n) = onboarding_plan("false", 0, "");
        assert_eq!(
            s,
            vec![
                "welcome",
                "disclaimer",
                "account",
                "auto",
                "advanced",
                "telemetry",
                "upgrade",
                "upgrade_settings",
                "upgrade_120",
                "upgrade_look",
                "upgrade_screen",
                "start"
            ]
        );
        assert!(!n);
        let (s, n) = onboarding_plan("true", ONBOARDING_VERSION, "1");
        assert!(s.is_empty() && n);
        let (s, n) = onboarding_plan("true", 4, "1.2.9");
        assert_eq!(
            s,
            vec![
                "telemetry",
                "upgrade",
                "upgrade_settings",
                "upgrade_120",
                "upgrade_look",
                "upgrade_screen"
            ]
        );
        assert!(n);
        let (s, _) = onboarding_plan("true", 3, "");
        assert_eq!(
            s,
            vec![
                "disclaimer",
                "auto",
                "telemetry",
                "upgrade",
                "upgrade_settings",
                "upgrade_120",
                "upgrade_look",
                "upgrade_screen"
            ]
        );
        let (s, _) = onboarding_plan("false", 5, "1");
        assert!(!s.contains(&"disclaimer"));
    }

    // ---- exit codes, restarts, previews, onboarding

    #[test]
    fn exit_codes_decide_what_happens() {
        assert_eq!(exit_kind(0, false), (false, false), "done");
        assert_eq!(exit_kind(0, true), (false, false), "done while stopping");
        assert_eq!(exit_kind(1, true), (true, false), "the user stopped it");
        assert_eq!(exit_kind(1, false), (false, true), "crashed: restart");
        assert_eq!(exit_kind(-1, false), (false, true), "killed after hanging: restart");
        assert_eq!(exit_kind(EXIT_STOPPED, false), (false, false), "login failed etc.: no restart");
    }

    #[test]
    fn three_restarts_then_give_up_and_count_again_after_30_minutes() {
        let soon = Duration::from_secs(60);
        assert_eq!(next_restart(0, soon), Some(1));
        assert_eq!(next_restart(2, soon), Some(3));
        assert_eq!(next_restart(3, soon), None);
        assert_eq!(
            next_restart(3, RESTART_RESET + Duration::from_secs(1)),
            Some(1),
            "ran well for 30 minutes"
        );
        assert_eq!(next_restart(3, RESTART_RESET), None);
    }

    #[test]
    fn new_answers_change_only_their_own_cards() {
        let q = |i: i32, answer: &str| QuestionItem {
            index: i,
            answer: answer.into(),
            ..Default::default()
        };
        let (model, mut shown) = (VecModel::default(), String::new());
        show_questions(&model, &mut shown, "第一章", &[q(1, ""), q(2, "")]);
        assert_eq!((model.row_count(), shown.as_str()), (2, "第一章"));
        show_questions(&model, &mut shown, "第一章", &[q(1, "A"), q(2, "")]);
        assert_eq!(model.row_data(0).unwrap().answer, "A");
        assert_eq!(model.row_data(1).unwrap(), q(2, ""));
        show_questions(&model, &mut shown, "第二章", &[q(1, "")]);
        assert_eq!((model.row_count(), shown.as_str()), (1, "第二章"));
    }

    #[test]
    fn a_computer_that_slept_does_not_mean_a_stuck_task() {
        assert!(!slept(Duration::from_secs(60)));
        assert!(!slept(Duration::from_secs(120)), "a busy computer looks late");
        assert!(slept(HANG));
    }

    #[test]
    fn the_task_process_counts_its_own_crash() {
        assert!(crash_already_reported(1) && crash_already_reported(101));
        assert!(!crash_already_reported(-1) && !crash_already_reported(-1073741819));
    }

    #[test]
    fn hang_only_when_running_and_not_waiting() {
        assert!(is_hung(true, false, HANG));
        assert!(!is_hung(true, false, HANG - Duration::from_secs(1)));
        assert!(!is_hung(true, true, HANG * 3), "paused / waiting for the user / stopping");
        assert!(!is_hung(false, false, HANG * 3));
    }

    #[test]
    fn a_restart_gives_the_earlier_answers() {
        let list = Event::CourseList { courses: vec![] };
        let ask = Event::Prompt {
            text: "是否继续运行？(Y/n):".into(),
        };
        assert_eq!(replay_answer(&list, Some("100,200"), None).as_deref(), Some("100,200"));
        assert_eq!(replay_answer(&list, None, Some(true)), None, "first time: ask the user");
        assert_eq!(replay_answer(&ask, None, Some(false)).as_deref(), Some("n"));
        assert_eq!(replay_answer(&ask, Some("1"), None), None);
        let log = Event::Log {
            level: "INFO".into(),
            message: "x".into(),
            time: String::new(),
        };
        assert_eq!(replay_answer(&log, Some("1"), Some(true)), None);
    }

    #[test]
    fn course_detection_output() {
        let p = xxt_core::protocol::COURSES_PREFIX;
        let ok = format!("登录成功\n{p}{{\"ok\": true, \"courses\": [{{\"courseId\": \"1\", \"title\": \"大学物理\"}}]}}\n");
        let c = parse_courses_output(&ok, 0).unwrap();
        assert_eq!((c.len(), c[0]["title"].as_str()), (1, Some("大学物理")));
        let bad = format!("{p}{{\"ok\": false, \"error\": \"登录失败：密码错误\"}}");
        assert_eq!(parse_courses_output(&bad, 2).unwrap_err(), "登录失败：密码错误");
        assert_eq!(parse_courses_output("Traceback…", 1).unwrap_err(), "识别失败（任务组件退出代码 1）");
        assert_eq!(
            parse_courses_output(&format!("{p}{{broken"), 0).unwrap_err(),
            "识别失败（任务组件退出代码 0）"
        );
    }

    fn quiz(works: &mut Vec<WorkEntry>, sel: &mut i32, picked: Option<Instant>, title: &str) -> usize {
        work_slot(works, sel, picked, title, true).unwrap()
    }

    #[test]
    fn quizzes_keep_six_and_follow_unless_the_user_picked_one() {
        let (mut works, mut sel) = (Vec::new(), -1);
        for i in 0..8 {
            quiz(&mut works, &mut sel, None, &format!("检测{i}"));
            works.last_mut().unwrap().status = "已提交".into();
        }
        assert_eq!(works.len(), WORKS_KEPT);
        assert_eq!(works[0].title, "检测2");
        assert_eq!(sel, WORKS_KEPT as i32 - 1, "the newest is shown");
        // the user looked at an older one a moment ago: a new quiz does not take over
        sel = 1;
        quiz(&mut works, &mut sel, Some(Instant::now()), "检测8");
        assert_eq!(
            (works[sel as usize].title.as_str(), works.len()),
            ("检测3", WORKS_KEPT),
            "same quiz, shifted by one"
        );
        // an update to an unfinished quiz finds it; a finished one gets a new entry
        let i = quiz(&mut works, &mut sel, None, "检测8");
        assert_eq!(works[i].title, "检测8");
        assert_eq!(work_slot(&mut works, &mut sel, None, "检测7", false), None, "finished");
        assert_eq!(
            work_slot(&mut works, &mut sel, None, "", false),
            Some(i),
            "a result without a title"
        );
    }

    #[test]
    fn ended_video_keeps_the_selection_on_the_same_one() {
        // [a, b, c] showing c; a ends -> [b, c] still c
        assert_eq!(selection_after_removal(2, 0, 2), 1);
        // showing a; c ends -> a
        assert_eq!(selection_after_removal(0, 2, 2), 0);
        // showing the last, it ends -> the one before
        assert_eq!(selection_after_removal(2, 2, 2), 1);
        assert_eq!(selection_after_removal(0, 0, 0), 0);
    }

    #[test]
    fn preview_refresh_only_when_refused_and_at_most_every_90_seconds() {
        assert!(preview_refresh_due(403, None));
        assert!(preview_refresh_due(0, None), "the page gave up");
        assert!(
            !preview_refresh_due(502, None),
            "can't connect: the proxy retries, no new address needed"
        );
        assert!(!preview_refresh_due(404, Some(Instant::now())));
        assert!(preview_refresh_due(410, Instant::now().checked_sub(Duration::from_secs(91))));
    }

    #[test]
    fn quiz_rows_for_the_panel() {
        let data = serde_json::json!({"questions": [
            {"index": 3, "type": "judgement", "title": "地球是圆的", "answer": "true", "source": "cover", "origin": "ai"},
            {"type": "single", "title": "选一个", "options": "A 甲\n\n B 乙 ", "answer": "A", "source": "random", "origin": ""}
        ]});
        let rows = App::questions(&data, false);
        assert_eq!((rows[0].index, rows[0].answer.as_str(), rows[0].origin.as_str()), (3, "正确", "ai"));
        assert_eq!((rows[1].index, rows[1].options.as_str()), (2, "A 甲\nB 乙"));
        let pending = App::questions(&data, true);
        assert!(pending.iter().all(|r| r.answer.is_empty() && r.source.is_empty()), "still looking");
    }

    /// Who sees what after updating. A new install's full guide has no 新功能 pages (open_guide
    /// drops them when not new_only); 1.0.x users (5) see 1.1.0's and 1.2.0's, 1.1.0 users only 1.2.0's.
    #[test]
    fn guide_after_updating_to_1_2_0() {
        for (seen, want) in [
            (
                1,
                vec![
                    "auto",
                    "telemetry",
                    "upgrade",
                    "upgrade_settings",
                    "upgrade_120",
                    "upgrade_look",
                    "upgrade_screen",
                ],
            ),
            (
                2,
                vec![
                    "auto",
                    "telemetry",
                    "upgrade",
                    "upgrade_settings",
                    "upgrade_120",
                    "upgrade_look",
                    "upgrade_screen",
                ],
            ),
            (
                3,
                vec![
                    "auto",
                    "telemetry",
                    "upgrade",
                    "upgrade_settings",
                    "upgrade_120",
                    "upgrade_look",
                    "upgrade_screen",
                ],
            ),
            (
                4,
                vec![
                    "telemetry",
                    "upgrade",
                    "upgrade_settings",
                    "upgrade_120",
                    "upgrade_look",
                    "upgrade_screen",
                ],
            ),
            (
                5,
                vec!["upgrade", "upgrade_settings", "upgrade_120", "upgrade_look", "upgrade_screen"],
            ),
            (6, vec!["upgrade_120", "upgrade_look", "upgrade_screen"]),
            // someone who tried 1.2.0 Beta1 to Beta7
            (7, vec!["upgrade_120", "upgrade_look"]),
            (8, vec![]),
        ] {
            assert_eq!(onboarding_plan("true", seen, "1"), (want, true), "seen {seen}");
        }
        let (full, new_only) = onboarding_plan("false", 0, "");
        assert!(
            !new_only && full.contains(&"upgrade_screen"),
            "open_guide drops it from the full guide"
        );
        assert_eq!(ONBOARDING_VERSION, 8);
    }

    #[test]
    fn guide_plan_every_case() {
        let (s, n) = onboarding_plan("true", 3, "1.2.7");
        assert_eq!(
            (s, n),
            (
                vec![
                    "auto",
                    "telemetry",
                    "upgrade",
                    "upgrade_settings",
                    "upgrade_120",
                    "upgrade_look",
                    "upgrade_screen"
                ],
                true
            ),
            "accepted before: not written out again"
        );
        assert_eq!(
            onboarding_plan("true", ONBOARDING_VERSION, "1.2.9"),
            (vec![], true),
            "old value: an app version"
        );
        assert_eq!(onboarding_plan("true", ONBOARDING_VERSION, ""), (vec!["disclaimer"], true));
        let (s, n) = onboarding_plan("false", ONBOARDING_VERSION, "1");
        assert_eq!(
            s,
            ONBOARDING_STEPS
                .iter()
                .map(|(s, _)| *s)
                .filter(|s| *s != "disclaimer")
                .collect::<Vec<_>>()
        );
        assert!(!n);
        assert!(ONBOARDING_STEPS.iter().all(|(_, v)| (1..=ONBOARDING_VERSION).contains(v)));
        assert_eq!((parse_int("1.2.9"), parse_int("3"), parse_int("")), (1, 3, 0));
    }
}
