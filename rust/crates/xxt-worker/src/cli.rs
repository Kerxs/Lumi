//! `lumi --cli …`: the app without a window, for computers without a screen (a server, an AI
//! agent's virtual machine, SSH). Same data folder, same encrypted config.ini and the same task
//! code as the window; the events of a run are printed as plain text instead of protocol lines.
//!
//!   lumi --cli init                     account and password (asked in the terminal)
//!   lumi --cli set <section.key> <value>  one setting, e.g. `tiku.provider AI`
//!   lumi --cli show                     the settings (secrets hidden)
//!   lumi --cli courses                  the account's courses
//!   lumi --cli run [--yes]              one run; `--yes` takes every default answer (all courses
//!                                       unless common.course_list is set; continue when the AI
//!                                       check fails), for runs nobody watches
//!
//! `--data <folder>` (before the command) uses another data folder. Exit codes are the task
//! process's: 0 done, 1 failed, 2 stopped (login failed …), 3 no account.

use parking_lot::Mutex;
use std::io::{BufRead, IsTerminal, Write};
use std::path::Path;
use std::sync::Arc;
use xxt_core::config::Ini;
use xxt_core::event::{self, Event, Input, Sink};

const TEMPLATE: &str = include_str!("../../../../config_template.ini");

pub const USAGE: &str = "Lumi 课光 命令行（没有窗口的电脑用）

用法: lumi --cli [--data <数据文件夹>] <命令>

  init                       填写账号和密码
  set <分区.名称> <值>        改一项设置，例如: set tiku.provider AI
  show                       查看设置（密码、Key 不显示）
  courses                    列出课程
  run [--yes]                开始运行；--yes 用默认回答（没设 common.course_list 时学全部课程），适合无人值守

设置项与 config.ini 相同（窗口版的设置也写在这里）。";

/// Run a `--cli` command line (args[0] is the program, args[1] is `--cli`).
pub fn main(args: &[String]) -> i32 {
    let mut rest: Vec<&str> = args.iter().skip(2).map(String::as_str).collect();
    let mut data_dir = xxt_core::paths::default_desktop_data_dir();
    if rest.first() == Some(&"--data") {
        let Some(dir) = rest.get(1) else {
            eprintln!("--data 后面要写数据文件夹");
            return 2;
        };
        data_dir = crate::abs(dir);
        rest.drain(..2);
    }
    let Some((&command, params)) = rest.split_first() else {
        println!("{USAGE}");
        return 0;
    };
    if matches!(command, "help" | "--help" | "-h") {
        println!("{USAGE}");
        return 0;
    }
    if let Err(e) = prepare(&data_dir) {
        eprintln!("{e}");
        return 1;
    }
    let config = xxt_core::paths::config_path();
    match (command, params) {
        ("init", []) => init(&config),
        ("set", [key, value]) => set(&config, key, value),
        ("show", []) => show(&config),
        ("courses", []) => courses(&config, &data_dir),
        ("run", p) if p.iter().all(|a| *a == "--yes") => run(&config, &data_dir, !p.is_empty()),
        _ => {
            eprintln!("{USAGE}");
            2
        }
    }
}

/// The data folder and, on Linux, the data key (`syskey.rs`): nothing is saved unencrypted.
fn prepare(data_dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(data_dir).map_err(|e| format!("无法创建数据文件夹: {e}"))?;
    xxt_core::paths::set_data_dir(data_dir);
    crate::load_data_key(data_dir).map_err(|e| format!("无法读取数据密钥: {e}"))
}

/// config.ini as the window sees it: the template's settings, every setting of the settings form
/// (`schema.json`, with its default) and what is already saved.
fn load(config: &Path) -> Ini {
    let mut ini = Ini::parse(TEMPLATE);
    for f in xxt_core::schema::fields() {
        if !f.section.is_empty() && !f.key.is_empty() && !ini.has_option(&f.section, &f.key) {
            ini.set(&f.section, &f.key, &f.default);
        }
    }
    let saved = xxt_core::secret::read_config(config);
    for section in saved.sections().map(str::to_string).collect::<Vec<_>>() {
        for (k, v) in saved.items(&section) {
            ini.set(&section, &k, &v);
        }
    }
    ini
}

fn save(ini: &Ini, config: &Path) -> i32 {
    match xxt_core::secret::write_config(ini, config) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("保存失败: {e}");
            1
        }
    }
}

fn ask(prompt: &str, hidden: bool) -> String {
    print!("{prompt}");
    let _ = std::io::stdout().flush();
    let echo_off = hidden && std::io::stdin().is_terminal() && stty("-echo");
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    if echo_off {
        stty("echo");
        println!();
    }
    line.trim_end_matches(['\r', '\n']).to_string()
}

/// Turn the terminal's echo off / on (password input). False when there is no `stty`.
fn stty(arg: &str) -> bool {
    #[cfg(unix)]
    {
        std::process::Command::new("stty") // Linux: PATH only
            .arg(arg)
            .stdin(std::process::Stdio::inherit())
            .status()
            .is_ok_and(|s| s.success())
    }
    #[cfg(not(unix))]
    {
        let _ = arg;
        false
    }
}

fn init(config: &Path) -> i32 {
    let mut ini = load(config);
    println!("账号和密码加密保存在本机，只有这个系统用户能读取。");
    let username = ask("手机号: ", false);
    let password = ask("密码（输入时不显示）: ", true);
    if username.trim().is_empty() || password.is_empty() {
        eprintln!("账号和密码都要填写");
        return 2;
    }
    ini.set("common", "username", username.trim());
    ini.set("common", "password", &password);
    ini.set("common", "use_cookies", "false");
    let code = save(&ini, config);
    if code == 0 {
        println!("已保存。下一步: lumi --cli courses 查看课程，lumi --cli run 开始运行。");
        println!("答题来源等其他设置: lumi --cli show 查看，lumi --cli set <分区.名称> <值> 修改。");
    }
    code
}

/// Only settings that exist (the template's, or already in config.ini): a typo is refused.
fn set(config: &Path, key: &str, value: &str) -> i32 {
    let Some((section, name)) = key.split_once('.') else {
        eprintln!("设置项写成 分区.名称，例如 common.course_list");
        return 2;
    };
    let mut ini = load(config);
    if !ini.has_option(section, name) {
        eprintln!("没有这个设置项: {key}（lumi --cli show 列出全部）");
        return 2;
    }
    ini.set(section, name, value);
    let code = save(&ini, config);
    if code == 0 {
        println!("{key} 已保存");
    }
    code
}

fn show(config: &Path) -> i32 {
    let ini = load(config);
    let labels: std::collections::HashMap<(String, String), String> = xxt_core::schema::fields()
        .into_iter()
        .filter(|f| !f.label.is_empty())
        .map(|f| ((f.section, f.key), f.label))
        .collect();
    for section in ini.sections().map(str::to_string).collect::<Vec<_>>() {
        println!("[{section}]");
        for (k, v) in ini.items(&section) {
            let shown = if xxt_core::secret::is_secret(&section, &k) && !v.is_empty() && !v.eq_ignore_ascii_case("xxx") {
                "******".to_string()
            } else {
                v
            };
            match labels.get(&(section.clone(), k.clone())) {
                Some(label) => println!("{k} = {shown}    # {label}"),
                None => println!("{k} = {shown}"),
            }
        }
        println!();
    }
    0
}

/// The worker's set-up with a plain-text sink.
fn start(data_dir: &Path, input: Option<Arc<dyn Input>>) {
    crate::prepare_dir(data_dir);
    event::install(Arc::new(Text::new()), input, false);
    xxt_core::telemetry::install_panic_hook("worker.crash");
}

fn courses(config: &Path, data_dir: &Path) -> i32 {
    let ini = xxt_core::run::load_config(config);
    let mut n = xxt_core::hotpatch::env_n();
    if n == 0 {
        if let Some(active) = xxt_core::hotpatch::resolve(data_dir, Some(&ini), xxt_core::rules::should_fetch()) {
            n = active.hotfix.n;
            if let Some(program) = &active.program {
                match run_hotfix(program, n, data_dir, &["courses"]) {
                    Ok(code) => return code,
                    Err(e) => {
                        // the installed program, as if there were no hot fix
                        eprintln!("热更新的任务程序启动失败，改用自带版本：{e}");
                        n = 0;
                    }
                }
            }
        }
    }
    start(data_dir, None);
    xxt_core::rules::activate(data_dir, Some(&ini), xxt_core::rules::should_fetch(), false);
    xxt_core::hotpatch::enter(data_dir, n);
    let payload = xxt_core::courses::list_courses(config);
    if !payload["ok"].as_bool().unwrap_or(false) {
        eprintln!("{}", payload["error"].as_str().unwrap_or("读取课程失败"));
        return payload["code"].as_i64().unwrap_or(1) as i32;
    }
    let list = payload["courses"].as_array().cloned().unwrap_or_default();
    print!("{}", course_table(&list));
    println!("\n只学其中几门: lumi --cli set common.course_list <课程ID,课程ID>；留空学全部。");
    0
}

fn course_table(list: &[serde_json::Value]) -> String {
    let s = |c: &serde_json::Value, k: &str| c[k].as_str().unwrap_or("").to_string();
    let mut out = String::new();
    for c in list {
        let teacher = s(c, "teacher");
        out.push_str(&format!(
            "{:<12} {}{}\n",
            s(c, "courseId"),
            s(c, "title"),
            if teacher.is_empty() {
                String::new()
            } else {
                format!("（{teacher}）")
            }
        ));
    }
    out
}

fn run(config: &Path, data_dir: &Path, defaults: bool) -> i32 {
    let ini = xxt_core::run::load_config(config);
    let mut n = xxt_core::hotpatch::env_n();
    if n == 0 {
        // the installed program: a hot fix for this version runs instead (downloaded now)
        if let Some(active) = xxt_core::hotpatch::resolve(data_dir, Some(&ini), xxt_core::rules::should_fetch()) {
            if let Some((title, text)) = xxt_core::hotpatch::take_notice(data_dir, &active) {
                println!("{title}\n{text}\n");
            }
            n = active.hotfix.n;
            xxt_core::hotpatch::begin(data_dir, n);
            if let Some(program) = &active.program {
                let args: &[&str] = if defaults { &["run", "--yes"] } else { &["run"] };
                match run_hotfix(program, n, data_dir, args) {
                    Ok(code) => return code,
                    Err(e) => {
                        // the installed program, as if there were no hot fix
                        eprintln!("热更新的任务程序启动失败，改用自带版本：{e}");
                        n = 0;
                    }
                }
            }
        }
    }
    let input: Option<Arc<dyn Input>> = if defaults { None } else { Some(Arc::new(Terminal)) };
    start(data_dir, input);
    xxt_core::rules::activate(data_dir, Some(&ini), xxt_core::rules::should_fetch(), true);
    xxt_core::hotpatch::enter(data_dir, n);
    let code = xxt_core::run::run(config);
    if code == xxt_core::run::EXIT_STOPPED {
        xxt_core::rules::not_its_fault();
        xxt_core::hotpatch::not_its_fault();
    }
    code
}

/// The same command in the hot fix's program, in this terminal; its exit code.
fn run_hotfix(program: &Path, n: i64, data_dir: &Path, command: &[&str]) -> std::io::Result<i32> {
    let mut cmd = std::process::Command::new(program);
    cmd.arg("--cli").arg("--data").arg(data_dir).args(command);
    cmd.envs(xxt_core::hotpatch::child_env(n));
    Ok(cmd.status()?.code().unwrap_or(1))
}

/// Questions of a run, answered in the terminal.
struct Terminal;

impl Input for Terminal {
    fn read_line(&self, prompt: &str) -> String {
        let p = if prompt.ends_with(": ") || prompt.ends_with(':') {
            prompt.to_string()
        } else {
            format!("{prompt}（直接回车 = 全部）: ")
        };
        ask(&p, false)
    }
}

/// Events as text: log lines with the time, progress on one line in a terminal (every 10 % when
/// the output goes to a file), the courses as a table, tasks to do by hand.
struct Text {
    tty: bool,
    last: Mutex<(String, u32)>,
}

impl Text {
    fn new() -> Self {
        Text {
            tty: std::io::stdout().is_terminal(),
            last: Mutex::new((String::new(), 0)),
        }
    }
}

impl Sink for Text {
    fn emit(&self, e: &Event) {
        let mut last = self.last.lock();
        let Some(text) = render(e, self.tty, &mut last) else { return };
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(text.as_bytes());
        let _ = out.flush();
    }
}

/// One event as text; `last` is the progress line shown last (name, percent).
fn render(e: &Event, tty: bool, last: &mut (String, u32)) -> Option<String> {
    // a progress line in a terminal stays open (\r); anything else starts below it
    let close = |last: &mut (String, u32)| {
        let open = tty && !last.0.is_empty() && last.1 < 100;
        last.0.clear();
        if open {
            "\n"
        } else {
            ""
        }
    };
    Some(match e {
        Event::Log { level, message, .. } => {
            let tag = match level.as_str() {
                "ERROR" | "CRITICAL" => "错误 ",
                "WARNING" => "注意 ",
                _ => "",
            };
            format!("{}{} {tag}{message}\n", close(last), chrono::Local::now().format("%H:%M:%S"))
        }
        Event::Progress {
            name,
            percent,
            done,
            total,
        } => {
            let p = (*percent).min(100);
            let same = last.0 == *name;
            if !tty && same && p / 10 == last.1 / 10 && p < 100 {
                return None;
            }
            let lead = if same { "" } else { close(last) };
            *last = (name.clone(), p);
            let filled = (p as usize) / 5;
            let bar = format!("{}{}", "#".repeat(filled), "-".repeat(20 - filled));
            if tty {
                format!(
                    "{lead}\r{name} [{bar}] {p:>3}% {done}/{total}\x1b[K{}",
                    if p >= 100 { "\n" } else { "" }
                )
            } else {
                format!("{lead}{name} [{bar}] {p:>3}% {done}/{total}\n")
            }
        }
        Event::Activity { kind, value } => {
            let label = match kind.as_str() {
                "course" => "课程",
                "chapter" => "章节",
                _ => return None,
            };
            format!("{}== {label}: {value}\n", close(last))
        }
        Event::ManualTask {
            course,
            chapter,
            name,
            resolved,
            checking,
            ..
        } => {
            if *resolved || *checking {
                return None;
            }
            format!("{}需要手动完成: {course} / {chapter} / {name}\n", close(last))
        }
        Event::CourseList { courses } => format!("{}课程:\n{}", close(last), course_table(courses)),
        Event::Notify { text } | Event::Prompt { text } => format!("{}{text}\n", close(last)),
        Event::VideoPreview { .. } | Event::WorkPreview { .. } => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn log(level: &str, m: &str) -> Event {
        Event::Log {
            level: level.into(),
            message: m.into(),
            time: "t".into(),
        }
    }
    fn progress(name: &str, p: u32) -> Event {
        Event::Progress {
            name: name.into(),
            percent: p,
            done: "1".into(),
            total: "2".into(),
        }
    }

    #[test]
    fn progress_goes_to_a_file_every_ten_percent() {
        let mut last = (String::new(), 0);
        let lines: Vec<String> = [3, 7, 12, 19, 25, 100]
            .iter()
            .filter_map(|p| render(&progress("视频 1", *p), false, &mut last))
            .collect();
        assert_eq!(lines.len(), 4, "{lines:?}"); // 3, 12, 25, 100
        assert!(lines[3].contains("100%") && lines[3].contains(&"#".repeat(20)));
    }

    #[test]
    fn a_terminal_keeps_progress_on_one_line() {
        let mut last = (String::new(), 0);
        let a = render(&progress("视频", 40), true, &mut last).unwrap();
        assert!(a.starts_with('\r') && !a.ends_with('\n'));
        let b = render(&log("INFO", "下一项"), true, &mut last).unwrap();
        assert!(b.starts_with('\n') && b.ends_with("下一项\n"), "the open line is ended first");
        let c = render(&log("ERROR", "坏了"), true, &mut last).unwrap();
        assert!(!c.starts_with('\n') && c.contains("错误 坏了"));
    }

    #[test]
    fn previews_and_finished_hand_tasks_print_nothing() {
        let mut last = (String::new(), 0);
        let manual = |resolved, checking| Event::ManualTask {
            course: "课".into(),
            chapter: "1.1".into(),
            kind: "read".into(),
            name: "阅读".into(),
            resolved,
            checking,
        };
        assert!(render(&manual(true, false), false, &mut last).is_none());
        assert!(render(&manual(false, true), false, &mut last).is_none());
        assert_eq!(
            render(&manual(false, false), false, &mut last).unwrap(),
            "需要手动完成: 课 / 1.1 / 阅读\n"
        );
        let work = Event::WorkPreview {
            phase: "questions".into(),
            data: json!({}),
        };
        assert!(render(&work, false, &mut last).is_none());
        let list = Event::CourseList {
            courses: vec![json!({"courseId": "123", "title": "高数", "teacher": "王"})],
        };
        assert!(render(&list, false, &mut last).unwrap().contains("123          高数（王）"));
    }

    #[test]
    fn settings_are_kept_encrypted_and_unknown_keys_refused() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.ini");
        // a key of its own (the system's would need the keyring / DPAPI)
        xxt_core::secret::set_data_key(&"11".repeat(32));
        assert_eq!(set(&config, "common.password", "秘密"), 0);
        assert_eq!(set(&config, "common.course_list", "1,2"), 0);
        assert_eq!(
            set(&config, "common.telemetry", "false"),
            0,
            "a setting of the form, not in the template"
        );
        assert_eq!(set(&config, "common.no_such_thing", "x"), 2);
        assert_eq!(set(&config, "nodot", "x"), 2);
        let raw = std::fs::read_to_string(&config).unwrap();
        assert!(!raw.contains("秘密") && raw.contains("enc:v1:"), "{raw}");
        let ini = load(&config);
        assert_eq!(ini.get("common", "password"), Some("秘密"));
        assert_eq!(ini.get("common", "course_list"), Some("1,2"));
        assert_eq!(ini.get("common", "jobs"), Some("2"), "the template's other settings are there");
        xxt_core::secret::set_data_key("");
    }
}
