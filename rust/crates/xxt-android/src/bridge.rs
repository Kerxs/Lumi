//! What the Android app asks of the task core.
//! Plain Rust so it is tested on the desktop; jni.rs only converts strings.

use parking_lot::Mutex;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use xxt_core::config::Ini;
use xxt_core::event::{self, Event, Input, Sink};
use xxt_core::schema::{self, Values};
use xxt_core::{account, cloudmodels, hotpatch, secret, settings, telemetry};

static DATA_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn data_dir() -> PathBuf {
    DATA_DIR.lock().clone().unwrap_or_else(|| PathBuf::from("."))
}

/// `files_dir/data` for the run, the data key from the Android Keystore (DataKey.kt) that encrypts
/// the account, password, keys and cookies, where the captcha model was copied, and the app
/// version / "Android 14" for the anonymous statistics.
pub fn setup(data_dir: &str, data_key: &str, ocr_model: &str, version: &str, os: &str) {
    let dir = PathBuf::from(data_dir);
    let _ = std::fs::create_dir_all(&dir);
    xxt_core::paths::set_data_dir(&dir);
    *DATA_DIR.lock() = Some(dir);
    if !data_key.is_empty() {
        secret::set_data_key(data_key);
    }
    if !ocr_model.is_empty() {
        xxt_core::ocr::set_model_path(PathBuf::from(ocr_model));
    }
    // read by telemetry (app_version / platform); set once, before any run thread exists
    if !version.is_empty() {
        std::env::set_var("XXTPLUS_VERSION", version);
    }
    if !os.is_empty() {
        std::env::set_var("XXTPLUS_OS", os);
    }
}

// ---------------------------------------------------------------- settings

fn basic_fields() -> Value {
    json!([
        {"id": "common.use_cookies", "label": "使用 cookies 登录", "type": "switch", "default": "false",
         "hint": "开启后用导入的 cookies.txt 登录，账号密码不参与登录"},
        {"id": "common.username", "label": "手机号", "type": "text", "default": "",
         "show": {"key": "common.use_cookies", "on": false}},
        {"id": "common.password", "label": "密码", "type": "secret", "default": "",
         "show": {"key": "common.use_cookies", "on": false}},
        {"id": "common.course_list", "label": "课程 ID", "type": "text", "default": "",
         "hint": "多个用英文逗号隔开；留空则开始时选择"},
        {"id": "common.jobs", "label": "同时进行的章节", "type": "number", "default": "2",
         "min": 1, "max": 8, "step": 1, "decimals": 0, "suffix": "个"},
        {"id": "common.retry_interval", "label": "重试等待", "type": "number", "default": "5",
         "min": 1, "max": 120, "step": 1, "decimals": 0, "suffix": "秒"},
        {"id": "common.notopen_action", "label": "章节未开放时", "type": "choice", "default": "retry",
         "options": [{"value": "retry", "label": "等待后重试"}, {"value": "continue", "label": "跳过"}]},
    ])
}

const PLACEHOLDERS: [&str; 3] = ["xxx", "xxxxxx", "xxx,xxx,xxx"];
pub const SYSTEM_PUSH_KEY: &str = "system_default_applied";

/// The desktop's settings form, with what is different on a phone:
/// * 本机模型 → 局域网模型, in the phone's 选择服务商 (a model server on a computer in the same Wi-Fi)
/// * 推送: 系统通知 (Android's notification shade) first, the default
/// * hints that speak of the computer or its keys say what is true on a phone
/// * hidden fields (自定义服务商, edited through the 服务商 picker) are not shown
pub fn settings_schema() -> String {
    let mut groups = Vec::new();
    for group in schema::groups() {
        let mut fields = Vec::new();
        for f in group["fields"].as_array().into_iter().flatten() {
            let mut f = f.clone();
            let ty = f["type"].as_str().unwrap_or("").to_string();
            let id = f["id"].as_str().unwrap_or("").to_string();
            // the phone reads the screen from a floating button, not a hotkey
            if ty == "hidden" || id == "screen.hotkey" {
                continue;
            }
            match id.as_str() {
                "screen.enabled" => {
                    // a switch with "confirm" asks before it turns on (Settings.kt)
                    f["confirm"] = json!(xxt_core::screenread::ENABLE_WARNING.replace("按快捷键或点读题按钮", "点读题按钮"));
                    f["hint"] = json!("打开后在屏幕边上显示一个悬浮按钮，点一下读取当前屏幕上的题目（需要打开无障碍服务）。考试时使用可能违反学校规定，后果自负")
                }
                "screen.order" => {
                    // no recognising of words on the phone
                    if let Some(options) = f["options"].as_array_mut() {
                        options.retain(|o| o["value"].as_str().is_some_and(|v| !v.starts_with("words")));
                        options[0]["hint"] = json!("先读网页或 APP 里的文字，最快，能确认填没填上。读不到时再让 AI 看截图");
                    }
                }
                "common.hot_update" => {
                    f["hint"] = json!("小修复不用重装：后台下载，左上角图标显示进度，下好后告诉你更新了什么，下次打开应用时生效")
                }
                "tiku.http_proxy" => f["hint"] = json!("可选，访问国外的服务需要代理时填写，例如 http://127.0.0.1:7890"),
                "tiku.key" => f["hint"] = json!("在所选服务商的控制台创建；局域网模型服务可以不填"),
                "tiku.url" => {
                    f["hint"] = json!("自建 TikuAdapter 服务的地址（手机要能访问到），例如 http://192.168.1.10:8060/adapter-service/search")
                }
                _ => {}
            }
            if ty == "more" {
                if let Some(h) = f["hint"].as_str() {
                    f["hint"] = json!(h.replace("本机模型", "局域网模型"));
                }
            }
            if ty == "aiprovider" {
                f["label"] = json!("模型服务商");
            }
            if id == "notification.provider" {
                let mut options = vec![json!({"value": "Local", "label": "系统通知（默认）"})];
                options.extend(f["options"].as_array().cloned().unwrap_or_default());
                f["options"] = Value::Array(options);
                f["hint"] = json!("系统通知：直接显示在通知栏，不需要第三方服务");
            } else if f["section"] == "notification" && !f["show"].is_null() {
                let mut show = match &f["show"] {
                    Value::Array(a) => a.clone(),
                    other => vec![other.clone()],
                };
                show.push(json!({"key": "notification.provider", "ne": "Local"}));
                f["show"] = Value::Array(show);
            }
            fields.push(f);
        }
        let mut g = group.clone();
        if g["id"] == "notify" {
            g["subtitle"] = json!("任务结束、出错或需要你处理时告诉你");
        }
        g["fields"] = Value::Array(fields);
        groups.push(g);
    }
    json!({"basic": basic_fields(), "groups": groups, "aiProviders": cloudmodels::public_providers(), "aiRegions": cloudmodels::regions()})
        .to_string()
}

fn read_config(config: &Path, template: &Path) -> Ini {
    if config.exists() {
        let _ = secret::migrate(config); // plain text from older versions -> encrypted
        return secret::read_config(config);
    }
    Ini::load(template).unwrap_or_default()
}

pub fn load_settings(config: &str, template: &str) -> String {
    let ini = read_config(Path::new(config), Path::new(template));
    let mut values = schema::read_values(&ini);
    for f in basic_fields().as_array().unwrap() {
        let id = f["id"].as_str().unwrap();
        let (section, key) = id.split_once('.').unwrap();
        let raw = ini.get_or(section, key, f["default"].as_str().unwrap_or("")).trim().to_string();
        values.insert(
            id.to_string(),
            if PLACEHOLDERS.contains(&raw.to_lowercase().as_str()) {
                String::new()
            } else {
                raw
            },
        );
    }
    // The phone's default push is the system notification (no third-party service). Applied once
    // to a setup where no push can reach the user; after that (SYSTEM_PUSH_KEY) it is the user's.
    if !ini.has_option("notification", SYSTEM_PUSH_KEY) {
        let provider = values.get("notification.provider").cloned().unwrap_or_default();
        if provider != "Local" && (provider.is_empty() || values.get("notification.url").is_none_or(|u| u.is_empty())) {
            values.insert("notification.provider".into(), "Local".into());
        }
    }
    serde_json::to_string(&values).unwrap_or_default()
}

fn parse_values(values_json: &str) -> Values {
    let v: Map<String, Value> = serde_json::from_str(values_json).unwrap_or_default();
    v.into_iter().map(|(k, v)| (k, schema::normalize(&v))).collect()
}

pub fn save_settings(config: &str, template: &str, values_json: &str) -> Result<(), String> {
    let values = parse_values(values_json);
    let path = Path::new(config);
    let mut ini = read_config(path, Path::new(template));
    schema::write_values(&mut ini, &values);
    for f in basic_fields().as_array().unwrap() {
        let id = f["id"].as_str().unwrap();
        let (section, key) = id.split_once('.').unwrap();
        let v = values
            .get(id)
            .cloned()
            .unwrap_or_else(|| f["default"].as_str().unwrap_or("").to_string());
        ini.set(section, key, v.trim());
    }
    ini.set("notification", SYSTEM_PUSH_KEY, "true");
    secret::write_config(&ini, path).map_err(|e| e.to_string())
}

/// Why 开始运行 cannot start ("" = can start): the same rule as the desktop.
pub fn setup_problem(values_json: &str) -> String {
    settings::start_problem(&parse_values(values_json), Some(&data_dir()), true)
}

/// Settings entries needing attention (red dots), comma separated: the same rule as the desktop.
pub fn section_alerts(values_json: &str) -> String {
    settings::section_alerts(&parse_values(values_json), Some(&data_dir()), true).join(",")
}

pub fn guide_problem(values_json: &str) -> String {
    settings::guide_problem(&parse_values(values_json), true)
}

pub fn reset_config(config: &str, template: &str) -> Result<(), String> {
    let old: Map<String, Value> = serde_json::from_str(&load_settings(config, template)).unwrap_or_default();
    let _ = std::fs::remove_file(config);
    let mut values: Map<String, Value> = serde_json::from_str(&load_settings(config, template)).unwrap_or_default();
    for k in ["common.username", "common.password", "common.use_cookies"] {
        if let Some(v) = old.get(k) {
            values.insert(k.into(), v.clone());
        }
    }
    save_settings(config, template, &Value::Object(values).to_string())
}

// ---------------------------------------------------------------- 数据与隐私, 反馈

pub fn data_stats() -> String {
    let d = data_dir();
    json!({"logSize": account::log_size_text(&d), "hasCookies": account::has_cookies(&d)}).to_string()
}

pub fn clear_logs() -> i32 {
    account::log_files(&data_dir())
        .iter()
        .filter(|p| std::fs::remove_file(p).is_ok())
        .count() as i32
}

pub const SHARE_LOG_FILES: usize = 3;

/// The newest run logs in one zip for the share sheet (secrets are masked in the logs already).
/// "" when there is none.
pub fn export_logs(out_dir: &str) -> String {
    let mut files = account::log_files(&data_dir());
    files.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p).and_then(|m| m.modified()).ok()));
    files.truncate(SHARE_LOG_FILES);
    if files.is_empty() {
        return String::new();
    }
    let out = Path::new(out_dir);
    let _ = std::fs::create_dir_all(out);
    for e in std::fs::read_dir(out).into_iter().flatten().flatten() {
        if e.path().extension().is_some_and(|x| x == "zip") {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let path = out.join(chrono::Local::now().format("xxtplus-logs-%Y%m%d-%H%M%S.zip").to_string());
    let write = || -> std::io::Result<()> {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&path)?);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for f in &files {
            z.start_file(f.file_name().unwrap().to_string_lossy(), opts)?;
            std::io::Write::write_all(&mut z, &std::fs::read(f)?)?;
        }
        z.finish()?;
        Ok(())
    };
    match write() {
        Ok(()) => path.display().to_string(),
        Err(_) => String::new(),
    }
}

pub fn clear_account_data(config: &str) {
    account::clear_account_data(&data_dir(), Some(Path::new(config)));
}

/// 反馈问题: the GitHub issue page filled with what the user wrote, the version with its hot fix,
/// the system, the answer settings and (`with_log` "1") the latest run's warnings and errors.
/// {"url"}: the same rule as the desktop (`xxt_core::feedback`).
pub fn feedback(values_json: &str, description: &str, with_log: &str) -> String {
    let version = hotpatch::label(&xxt_core::telemetry::app_version(), hotpatch::running().max(0));
    let body = xxt_core::feedback::report(&data_dir(), &parse_values(values_json), description, &version, with_log == "1");
    let url = telemetry::feedback_url(&body, &xxt_core::feedback::title(description));
    json!({"url": url}).to_string()
}

/// 调试工具 (debug builds): {"available", "offline", "fakeClass", "examPage"} (假练习页: the
/// made-up exam page for 屏幕读题, served in this process; "" in a release build).
pub fn debug_state() -> String {
    use xxt_core::debugtools::{available, fake_exam_page, is_on, FAKE_CLASS, OFFLINE};
    let dir = data_dir();
    let exam = if available() {
        fake_exam_page(false).unwrap_or_default()
    } else {
        String::new()
    };
    json!({"available": available(), "offline": is_on(&dir, OFFLINE), "fakeClass": is_on(&dir, FAKE_CLASS), "examPage": exam}).to_string()
}

/// 调试工具: switch `offline` / `fakeClass` on ("1") or off (no-op in a release build).
pub fn debug_set(name: &str, on: &str) {
    use xxt_core::debugtools::{set, FAKE_CLASS, OFFLINE};
    let flag = match name {
        "offline" => OFFLINE,
        "fakeClass" => FAKE_CLASS,
        _ => return,
    };
    set(&data_dir(), flag, on == "1");
}

pub fn clear_stats() {
    telemetry::clear(Some(&data_dir()));
}

// ---------------------------------------------------------------- AI providers and models

/// 自定义服务商 on the phone: https, or http on the home network. {"ok", "error", "value", "endpoint"}.
pub fn add_custom_provider(saved: &str, name: &str, endpoint: &str) -> String {
    let problem = cloudmodels::custom_problem(name, endpoint, saved, true);
    if !problem.is_empty() {
        return json!({"ok": false, "error": problem}).to_string();
    }
    let value = cloudmodels::dump_custom(&cloudmodels::add_custom(saved, name, endpoint));
    json!({"ok": true, "value": value, "endpoint": cloudmodels::normalize_endpoint(endpoint)}).to_string()
}

pub fn remove_custom_provider(saved: &str, endpoint: &str) -> String {
    cloudmodels::dump_custom(&cloudmodels::remove_custom(saved, endpoint))
}

/// The model list, where several can be chosen (aiproviders::model_list): what a tap changes, and what to show.
pub fn model_list(values_json: &str, action: &str, arg: &str) -> String {
    let values = parse_values(values_json);
    xxt_core::aiproviders::model_list(|k| values.get(k).cloned().unwrap_or_default(), action, arg, true).to_string()
}

pub fn list_models(endpoint: &str, key: &str, proxy: &str) -> String {
    match cloudmodels::list_models(endpoint, key, proxy, 15.0) {
        Ok(all) => {
            let (models, hidden) = cloudmodels::chat_models(&all);
            json!({"ok": true, "models": models, "hidden": hidden}).to_string()
        }
        Err(e) => json!({"ok": false, "error": e}).to_string(),
    }
}

pub fn test_ai(endpoint: &str, key: &str, model: &str, proxy: &str) -> String {
    cloudmodels::test_chat(endpoint, key, model, proxy, 30.0)
}

/// Common ports of model servers (llama.cpp, Ollama, LM Studio, vLLM, text-generation-webui / KoboldCpp).
pub const LAN_PORTS: [u16; 6] = [8080, 11434, 1234, 8000, 5000, 5001];

/// 检测局域网模型: ask `host` (a 192.168.x / 10.x / 172.16–31.x address, optionally with a port)
/// for an OpenAI-style model list on the common ports. {"ok", "found": [{"endpoint","models"}], "error"}.
pub fn detect_lan_models(host: &str) -> String {
    let host = host
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_end_matches('/');
    let (name, port) = match host.rsplit_once(':') {
        Some((h, p)) if p.parse::<u16>().is_ok() => (h.to_string(), p.parse::<u16>().ok()),
        _ => (host.to_string(), None),
    };
    let probe = format!("http://{name}/v1");
    if name.is_empty() || !xxt_core::aichat::is_lan(&probe) {
        return json!({"ok": false, "error": "请填写电脑的局域网地址，例如 192.168.1.10（在电脑上用 ipconfig 查看）"}).to_string();
    }
    let ports: Vec<u16> = match port {
        Some(p) => vec![p],
        None => LAN_PORTS.to_vec(),
    };
    let handles: Vec<_> = ports
        .into_iter()
        .map(|p| {
            let endpoint = format!("http://{name}:{p}/v1");
            std::thread::spawn(move || {
                let models = cloudmodels::list_models(&endpoint, "", "", 2.5).ok()?;
                (!models.is_empty()).then(|| json!({"endpoint": endpoint, "models": models}))
            })
        })
        .collect();
    let found: Vec<Value> = handles.into_iter().filter_map(|h| h.join().ok().flatten()).collect();
    if found.is_empty() {
        return json!({"ok": false, "found": [], "error": format!("{name} 上没有找到模型服务。请确认电脑和手机在同一个网络，模型服务已启动并允许局域网访问（监听 0.0.0.0）")}).to_string();
    }
    json!({"ok": true, "found": found}).to_string()
}

// ---------------------------------------------------------------- hot fixes (xxt_core::hotpatch)

/// Check the channel and download a hot fix for this version (network: off the main thread).
/// What to load at the next start goes to `hotpatch/next.json` (HotLoader.kt checks the file's
/// SHA-256 again before loading it). Returns the label of what is ready ("Version 1.0.2" …).
/// A ready hot fix whose notice was never shown keeps it for `hotfix_ready_notice` (1.1.0: the
/// notice comes as soon as the download is done, not at the next start).
pub fn hotfix_refresh(config: &str) -> String {
    let dir = data_dir();
    let ini = xxt_core::run::load_config(Path::new(config));
    let active = hotpatch::resolve(&dir, Some(&ini), xxt_core::rules::should_fetch());
    let next = hotpatch::root(&dir).join("next.json");
    let n = match &active {
        Some(a) => {
            let (program, sha256) = match (&a.program, &a.hotfix.file) {
                (Some(p), Some(f)) => (p.to_string_lossy().into_owned(), f.sha256.clone()),
                _ => (String::new(), String::new()),
            };
            let body = json!({"app": a.hotfix.app, "n": a.hotfix.n, "program": program, "sha256": sha256});
            let _ = xxt_core::config::write_atomic(&next, body.to_string().as_bytes());
            if let Some((_, text)) = hotpatch::take_notice(&dir, a) {
                *READY_NOTICE.lock() = Some(notice_json(&text));
            }
            a.hotfix.n
        }
        None => {
            let _ = std::fs::remove_file(&next);
            0
        }
    };
    hotpatch::label(&xxt_core::telemetry::app_version(), n)
}

/// This process runs hot fix `n` (0: the built-in core), said by HotLoader.kt after `setup`.
pub fn hotfix_loaded(n: &str) {
    hotpatch::enter(&data_dir(), n.trim().parse().unwrap_or(0));
}

/// Hot fix `n` did not load (or the app died loading it): not used again.
pub fn hotfix_crashed(n: &str) {
    hotpatch::give_up(&data_dir(), n.trim().parse().unwrap_or(0));
}

/// {"label", "notes"} the first time the hot fix this process runs is used, else "".
pub fn hotfix_notice() -> String {
    match hotpatch::running_notice(&data_dir()) {
        Some((_, text)) => notice_json(&text),
        None => String::new(),
    }
}

static READY_NOTICE: parking_lot::Mutex<Option<String>> = parking_lot::Mutex::new(None);

/// The notice of the hot fix `hotfix_refresh` just made ready ({"label", "notes"}), once; else "".
pub fn hotfix_ready_notice() -> String {
    READY_NOTICE.lock().take().unwrap_or_default()
}

/// The hot fix download, per mille; -1 when nothing is downloading (the brand icon's ring).
pub fn hotfix_progress() -> i32 {
    hotpatch::download_progress().map(|p| (p * 1000.0).round() as i32).unwrap_or(-1)
}

fn notice_json(text: &str) -> String {
    let (label, notes) = text.split_once('\n').unwrap_or((text, ""));
    json!({"label": label, "notes": notes}).to_string()
}

// ---------------------------------------------------------------- 识别课程, running

pub fn list_courses(config: &str) -> String {
    let dir = data_dir();
    let _ = std::env::set_current_dir(&dir);
    let ini = xxt_core::run::load_config(Path::new(config));
    xxt_core::rules::activate(&dir, Some(&ini), xxt_core::rules::should_fetch(), false);
    hotpatch::enter(&dir, hotpatch::running());
    let mut payload = xxt_core::courses::list_courses(Path::new(config));
    if let Some(o) = payload.as_object_mut() {
        o.remove("code");
    }
    payload.to_string()
}

/// Where a run sends its events (TaskService.Sink.emit), as JSON.
pub trait JsonSink: Send + Sync {
    fn emit(&self, json: &str);
}

struct Forward(Arc<dyn JsonSink>);

impl Sink for Forward {
    fn emit(&self, e: &Event) {
        self.0.emit(&e.to_json().to_string());
    }
}

/// Answers from the app (course choice, Y/n question): `answer()` feeds the waiting question.
static ANSWERS: Mutex<Option<Sender<String>>> = Mutex::new(None);

struct Answers {
    sink: Arc<dyn JsonSink>,
    rx: Mutex<Receiver<String>>,
}

impl Input for Answers {
    fn read_line(&self, prompt: &str) -> String {
        // The course question is answered in the course picker (the courselist event comes just
        // before it): as a Y/n prompt too, its "继续" sent "y" as the course list (Kerxs/Lumi#1).
        if prompt != xxt_core::run::COURSE_PROMPT {
            self.sink.emit(&json!({"type": "prompt", "text": prompt}).to_string());
        }
        self.rx.lock().recv().unwrap_or_default()
    }
}

pub fn answer(text: &str) {
    if let Some(tx) = ANSWERS.lock().as_ref() {
        let _ = tx.send(text.to_string());
    }
}

/// The phone's network came back or changed: the open connections are dead.
pub fn network_changed() {
    xxt_core::net::reset_connections();
}

/// One run with this config; blocks until it ends. The exit code (0 done, 1 crashed, 2 stopped).
pub fn run(config: &str, data_dir: &str, pause_file: &str, sink: Arc<dyn JsonSink>) -> i32 {
    let dir = PathBuf::from(data_dir);
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::env::set_current_dir(&dir);
    xxt_core::paths::set_data_dir(&dir);
    xxt_core::stop::reset();
    xxt_core::log::init_file(&dir);
    xxt_core::log::expire_logs(&dir);
    xxt_core::debugtools::start_fake_class_if_on(&dir);
    xxt_core::pause::set_flag_path(Some(PathBuf::from(pause_file)));
    // the video preview asks for a fresh address by creating this file (PreviewPlayer.kt)
    let refresh = dir.join("preview_refresh.flag");
    let _ = std::fs::remove_file(&refresh);
    xxt_core::chaoxing::set_preview_refresh_file(Some(refresh));
    let (tx, rx) = channel();
    *ANSWERS.lock() = Some(tx);
    event::install(
        Arc::new(Forward(sink.clone())),
        Some(Arc::new(Answers {
            sink: sink.clone(),
            rx: Mutex::new(rx),
        })),
        true,
    );
    // 本机通知: messages the run sends (finished / error) become Android notifications
    let notify = sink.clone();
    xxt_core::notification::set_local_handler(Some(Arc::new(move |m: &str| {
        notify.emit(&json!({"type": "notify", "text": m}).to_string())
    })));
    telemetry::install_panic_hook("worker.crash");

    let config = PathBuf::from(config);
    let ini = xxt_core::run::load_config(&config);
    xxt_core::rules::activate(&dir, Some(&ini), xxt_core::rules::should_fetch(), true);
    hotpatch::enter(&dir, hotpatch::running());
    hotpatch::begin(&dir, hotpatch::running());
    let code = std::panic::catch_unwind(|| xxt_core::run::run(&config)).unwrap_or_else(|p| {
        let msg = p
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        xxt_core::error!("错误: panic: {}", msg);
        xxt_core::run::EXIT_CRASH
    });
    if code == xxt_core::run::EXIT_STOPPED {
        xxt_core::rules::not_its_fault();
        hotpatch::not_its_fault();
    }
    xxt_core::notification::set_local_handler(None);
    event::uninstall();
    *ANSWERS.lock() = None;
    xxt_core::log::close_file();
    code
}

/// Ask a running run to stop (it winds down at the next check). A question that waits for an answer
/// is let go: nobody will answer it any more.
pub fn stop() {
    xxt_core::stop::request();
    *ANSWERS.lock() = None;
}

/// 屏幕读题 on the phone: the accessibility service (ScreenReadService.kt) is the screen.
/// Every call happens on the thread that called `screen_run`.
pub trait PhoneScreen {
    /// The window as `screenread::Snapshot` JSON; an error message when it cannot be read.
    fn snapshot(&self) -> Result<String, String>;
    /// Do one `screenread::Action` (JSON); "" when done, otherwise why not.
    fn act(&self, action_json: &str) -> String;
    /// A `data:image/png;base64,` picture of the window, "" when there is none.
    fn screenshot(&self) -> String;
    /// Where a node is now, scrolled to when it was outside: `[x, y, w, h]`, "" when not known.
    fn place(&self, node: &str) -> String;
    /// The colours of areas of the screen: `[[x, y, w, h], …]` to `[[r, g, b, …], …]`, "" when no
    /// picture can be taken.
    fn tint(&self, areas_json: &str) -> String;
    /// The user pressed 停止.
    fn stopped(&self) -> bool;
    /// 自动读题 began this reading.
    fn by_itself(&self) -> bool {
        false
    }
    /// A panel update (`{"phase", "message", "items", …}`).
    fn report(&self, json: &str);
}

struct Phone<'a>(&'a dyn PhoneScreen);

impl xxt_core::screenread::Screen for Phone<'_> {
    fn snapshot(&mut self) -> Result<xxt_core::screenread::Snapshot, String> {
        xxt_core::screenread::Snapshot::from_json(&self.0.snapshot()?)
    }
    fn act(&mut self, action: &xxt_core::screenread::Action) -> Result<(), String> {
        let json = serde_json::to_string(action).map_err(|e| e.to_string())?;
        match self.0.act(&json) {
            e if e.is_empty() => Ok(()),
            e => Err(e),
        }
    }
    /// A web page's view gives its first elements a second or two after it was first asked.
    fn patience(&self) -> u64 {
        4000
    }
    fn screenshot(&mut self) -> Option<String> {
        Some(self.0.screenshot()).filter(|s| s.starts_with("data:image/"))
    }
    fn place(&mut self, node: &str) -> Option<[f64; 4]> {
        serde_json::from_str(&self.0.place(node)).ok()
    }
    fn tint(&mut self, areas: &[[f64; 4]]) -> Option<Vec<Vec<u8>>> {
        serde_json::from_str(&self.0.tint(&json!(areas).to_string())).ok()
    }
}

/// 自动读题: does the screen show questions that were not read yet?
pub fn screen_new_exam(screen: &dyn PhoneScreen) -> bool {
    use xxt_core::screenread::{new_exam, Screen};
    Phone(screen).snapshot().is_ok_and(|s| new_exam(&s))
}

/// Read, answer, fill and (when the settings allow) submit what the screen shows. Returns the
/// summary JSON, or `{"error": …}`.
pub fn screen_run(config: &str, screen: &dyn PhoneScreen) -> String {
    let ini = xxt_core::run::load_config(Path::new(config));
    if !xxt_core::screenread::enabled(&ini) {
        return json!({"error": "请先在 设置 → 屏幕读题 里打开屏幕读题"}).to_string();
    }
    let tiku = xxt_core::answer::Tiku::for_screen(&ini);
    let opts = xxt_core::screenread::Options {
        by_itself: screen.by_itself(),
        ..xxt_core::screenread::Options::from_ini(&ini)
    };
    let mut report = |v: Value| screen.report(&v.to_string());
    match xxt_core::screenread::run(&mut Phone(screen), &tiku, opts, &|| screen.stopped(), &mut report) {
        Ok(sum) => serde_json::to_string(&sum).unwrap_or_default(),
        Err(e) => {
            screen.report(&json!({"phase": "error", "message": e}).to_string());
            json!({"error": e}).to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// setup() points the process at one data folder: tests that use it take turns.
    static SERIAL: Mutex<()> = Mutex::new(());

    fn dirs() -> (tempfile::TempDir, String, String) {
        let d = tempfile::tempdir().unwrap();
        let template = d.path().join("config_template.ini");
        std::fs::write(&template, include_str!("../../../../config_template.ini")).unwrap();
        setup(
            &d.path().join("data").display().to_string(),
            &"ab".repeat(32),
            "",
            "1.0.0",
            "Android 15",
        );
        let config = d.path().join("config.ini").display().to_string();
        (d, config, template.display().to_string())
    }

    #[test]
    fn schema_is_the_desktops_with_phone_changes() {
        let s: Value = serde_json::from_str(&settings_schema()).unwrap();
        let fields: Vec<&Value> = s["groups"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|g| g["fields"].as_array().unwrap())
            .collect();
        assert!(
            fields.iter().any(|f| f["id"] == "tiku.endpoint"),
            "endpoint is offered on the phone now"
        );
        assert!(fields.iter().any(|f| f["id"] == "tiku.http_proxy"));
        assert!(fields.iter().any(|f| f["type"] == "model"), "模型 is one row");
        assert!(!fields.iter().any(|f| f["type"] == "localmodels" || f["type"] == "hidden"));
        assert!(fields.iter().any(|f| f["id"] == "screen.enabled"));
        assert!(!fields.iter().any(|f| f["id"] == "screen.hotkey"), "no hotkey on the phone");
        let order = fields.iter().find(|f| f["id"] == "screen.order").unwrap();
        assert_eq!(
            order["options"].as_array().unwrap().len(),
            2,
            "no recognising of words on the phone"
        );
        let screen = fields.iter().find(|f| f["id"] == "screen.enabled").unwrap();
        assert!(screen["confirm"].as_str().unwrap().contains("考试"), "asks before it turns on");
        // nothing on a phone speaks of the computer the app does not run on, or of its keys
        for f in &fields {
            let hint = f["hint"].as_str().unwrap_or("");
            assert!(!["电脑", "快捷键", "本机运行", "按下"].iter().any(|w| hint.contains(w)), "{hint}");
        }
        let push = fields.iter().find(|f| f["id"] == "notification.provider").unwrap();
        assert_eq!(push["options"][0]["value"], "Local");
        assert!(s["basic"].as_array().unwrap().len() >= 7 && !s["aiProviders"].as_array().unwrap().is_empty());
    }

    #[test]
    fn settings_round_trip_encrypts_the_account() {
        let _g = SERIAL.lock();
        let (_d, config, template) = dirs();
        let v: Map<String, Value> = serde_json::from_str(&load_settings(&config, &template)).unwrap();
        assert_eq!(v["common.username"], "", "template placeholders are cleared");
        assert_eq!(v["notification.provider"], "Local", "system notification is the phone's default");
        let mut v = v;
        v.insert("common.username".into(), json!("13800000000"));
        v.insert("common.password".into(), json!("pw%1"));
        v.insert("common.jobs".into(), json!(3));
        save_settings(&config, &template, &Value::Object(v).to_string()).unwrap();
        let raw = std::fs::read_to_string(&config).unwrap();
        assert!(!raw.contains("13800000000") && raw.contains("enc:v1:"), "account stored encrypted");
        let back: Map<String, Value> = serde_json::from_str(&load_settings(&config, &template)).unwrap();
        assert_eq!(back["common.username"], "13800000000");
        assert_eq!(back["common.password"], "pw%1");
        assert_eq!(back["common.jobs"], "3");
        reset_config(&config, &template).unwrap();
        let reset: Map<String, Value> = serde_json::from_str(&load_settings(&config, &template)).unwrap();
        assert_eq!(reset["common.username"], "13800000000", "reset keeps the account");
    }

    #[test]
    fn custom_providers_allow_the_home_network() {
        let r: Value = serde_json::from_str(&add_custom_provider("", "台式机", "http://192.168.1.10:8080/v1")).unwrap();
        assert_eq!(r["ok"], true, "{r}");
        let r: Value = serde_json::from_str(&add_custom_provider("", "x", "http://example.com/v1")).unwrap();
        assert_eq!(r["ok"], false);
        let r: Value = serde_json::from_str(&add_custom_provider("", "x", "http://127.0.0.1:8080/v1")).unwrap();
        assert_eq!(r["ok"], false);
        let r: Value = serde_json::from_str(&detect_lan_models("example.com")).unwrap();
        assert_eq!(r["ok"], false);
    }

    #[test]
    fn lan_detection_finds_a_model_server() {
        // another test switches the network off for a moment (debugtools)
        let _g = SERIAL.lock();
        // a tiny OpenAI-style server on this machine stands in for the computer on the LAN: the
        // probe itself is the same; only the address check is skipped by passing the port.
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = l.accept() {
                use std::io::{Read, Write};
                let mut buf = [0u8; 2048];
                let _ = s.read(&mut buf);
                let body = r#"{"data":[{"id":"qwen2.5-7b"}]}"#;
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        let models = cloudmodels::list_models(&format!("http://127.0.0.1:{port}/v1"), "", "", 2.5).unwrap();
        assert_eq!(models, vec!["qwen2.5-7b".to_string()]);
    }

    // ---- the bridge

    fn values(config: &str, template: &str) -> Map<String, Value> {
        serde_json::from_str(&load_settings(config, template)).unwrap()
    }

    #[test]
    fn system_notification_is_the_default_once() {
        let _g = SERIAL.lock();
        let (_d, config, template) = dirs();
        assert_eq!(
            values(&config, &template)["notification.provider"],
            "Local",
            "the template: ServerChan without an address"
        );
        for (name, url) in [("", ""), ("Bark", "")] {
            let mut ini = Ini::load(Path::new(&template)).unwrap();
            ini.set("notification", "provider", name);
            ini.set("notification", "url", url);
            ini.save(Path::new(&config)).unwrap();
            assert_eq!(values(&config, &template)["notification.provider"], "Local", "{name}");
        }
        // the user turns pushes off and saves: kept from now on
        let mut v = values(&config, &template);
        v.insert("notification.provider".into(), json!(""));
        save_settings(&config, &template, &Value::Object(v).to_string()).unwrap();
        assert_eq!(values(&config, &template)["notification.provider"], "");
    }

    #[test]
    fn save_keeps_the_key_out_of_the_file() {
        let _g = SERIAL.lock();
        let (_d, config, template) = dirs();
        assert_eq!(values(&config, &template)["tiku.cover_rate"], "0.75");
        assert_eq!(values(&config, &template)["common.course_list"], "");
        let mut v = values(&config, &template);
        for (k, x) in [
            ("common.username", "13800000000"),
            ("common.password", "pw"),
            ("tiku.provider", "AI"),
            ("tiku.endpoint", "https://api.deepseek.com/v1"),
            ("tiku.key", "sk-test-123"),
            ("tiku.model", "deepseek-chat"),
            ("tiku.http_proxy", "http://192.168.1.2:7890"),
        ] {
            v.insert(k.into(), json!(x));
        }
        save_settings(&config, &template, &Value::Object(v).to_string()).unwrap();
        let raw = std::fs::read_to_string(&config).unwrap();
        assert!(!raw.contains("sk-test-123") && !raw.contains("13800000000"));
        let ini = Ini::parse(&raw);
        // on purpose: the phone may use a proxy and its own address
        assert_eq!(ini.get("tiku", "http_proxy"), Some("http://192.168.1.2:7890"));
        let back = values(&config, &template);
        assert_eq!(
            (back["tiku.model"].as_str(), back["tiku.key"].as_str()),
            (Some("deepseek-chat"), Some("sk-test-123"))
        );
    }

    #[test]
    fn feedback_is_an_issue_with_the_description_and_settings_but_no_secrets() {
        let _g = SERIAL.lock();
        let _d = dirs();
        let values = json!({"tiku.provider": "AI", "tiku.key": "sk-bridge-secret", "common.username": "13900000000"});
        let r: Value = serde_json::from_str(&feedback(&values.to_string(), "登录失败", "0")).unwrap();
        let url = r["url"].as_str().unwrap();
        let body: String = url::form_urlencoded::parse(url.split_once('?').unwrap().1.as_bytes())
            .find(|(k, _)| k == "body")
            .map(|(_, v)| v.into_owned())
            .unwrap();
        assert!(url.contains("title=%E7%99%BB%E5%BD%95%E5%A4%B1%E8%B4%A5"), "{url}");
        assert!(body.contains("登录失败") && body.contains("答题方式：AI 大模型"), "{body}");
        assert!(!body.contains("最近一次运行"), "no log asked for");
        assert!(!body.contains("sk-bridge-secret") && !body.contains("13900000000"));
    }

    #[test]
    fn debug_switches_exist_only_in_debug_builds() {
        let _g = SERIAL.lock();
        let _d = dirs();
        debug_set("offline", "1");
        debug_set("nonsense", "1");
        let s: Value = serde_json::from_str(&debug_state()).unwrap();
        assert_eq!(s["available"], cfg!(debug_assertions));
        assert_eq!(s["offline"], cfg!(debug_assertions));
        assert_eq!(s["fakeClass"], false);
        debug_set("offline", "0");
        let s: Value = serde_json::from_str(&debug_state()).unwrap();
        assert_eq!(s["offline"], false);
    }

    #[test]
    fn setup_problem_wants_an_account_and_a_service_the_phone_can_reach() {
        let _g = SERIAL.lock();
        let _d = dirs();
        let base = json!({"common.username": "1", "common.password": "2", "tiku.provider": "AI", "tiku.model": "m", "tiku.key": "k"});
        let with = |pairs: &[(&str, &str)]| {
            let mut v = base.as_object().unwrap().clone();
            for (k, x) in pairs {
                v.insert(k.to_string(), json!(x));
            }
            setup_problem(&Value::Object(v).to_string())
        };
        let cloud = ("tiku.endpoint", "https://api.deepseek.com/v1");
        assert_eq!(with(&[cloud]), "");
        assert!(with(&[cloud, ("tiku.key", "")]).contains("API Key"));
        assert!(with(&[cloud, ("common.username", "")]).contains("账号"));
        let local = with(&[("tiku.endpoint", "http://127.0.0.1:8080/v1")]);
        assert!(!local.is_empty(), "a model on the phone itself is not reachable: {local}");
        let saved = r#"[{"name": "中转", "endpoint": "https://example.com/v1"}]"#;
        assert_eq!(
            with(&[("tiku.endpoint", "https://example.com/v1"), ("tiku.custom_providers", saved)]),
            "",
            "a saved custom service"
        );
    }

    #[test]
    fn custom_provider_add_refuse_remove() {
        let added: Value = serde_json::from_str(&add_custom_provider("", "我的中转", "https://relay.example.com/v1/")).unwrap();
        assert_eq!(added["ok"], true, "{added}");
        assert_eq!(added["endpoint"], "https://relay.example.com/v1");
        let saved = added["value"].as_str().unwrap();
        for (name, url) in [
            ("本机", "http://127.0.0.1:8080/v1"),
            ("明文", "http://relay2.example.com/v1"),
            ("重复", "https://relay.example.com/v1"),
            ("", "https://x.example.com/v1"),
        ] {
            let r: Value = serde_json::from_str(&add_custom_provider(saved, name, url)).unwrap();
            assert_eq!(r["ok"], false, "{name}");
        }
        assert_eq!(remove_custom_provider(saved, "https://relay.example.com/v1"), "");
        let s: Value = serde_json::from_str(&settings_schema()).unwrap();
        let regions: std::collections::BTreeSet<&str> =
            s["aiRegions"].as_array().unwrap().iter().filter_map(|r| r["id"].as_str()).collect();
        let used: std::collections::BTreeSet<&str> = s["aiProviders"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|p| p["region"].as_str())
            .collect();
        assert_eq!(regions, used);
    }

    #[test]
    fn shared_logs_are_the_newest_three_and_old_zips_go() {
        let _g = SERIAL.lock();
        let (d, _, _) = dirs();
        let logs = data_dir();
        for i in 0..5 {
            let f = logs.join(format!("chaoxing_2026-12-0{}.log", i + 1));
            std::fs::write(&f, format!("log {i}")).unwrap();
            let t = std::time::SystemTime::now() - std::time::Duration::from_secs(100 * (5 - i));
            std::fs::File::options().write(true).open(&f).unwrap().set_modified(t).unwrap();
        }
        let out = d.path().join("share");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("old.zip"), b"x").unwrap();
        let zip_path = export_logs(&out.display().to_string());
        assert!(!zip_path.is_empty(), "{:?}", account::log_files(&logs));
        assert!(!out.join("old.zip").exists());
        let z = zip::ZipArchive::new(std::fs::File::open(&zip_path).unwrap()).unwrap();
        let mut names: Vec<String> = z.file_names().map(|n| n.unwrap().to_string()).collect();
        names.sort();
        assert_eq!(
            names,
            ["chaoxing_2026-12-03.log", "chaoxing_2026-12-04.log", "chaoxing_2026-12-05.log"]
        );
    }

    /// The course question waits for the picker's answer without a Y/n prompt; other questions
    /// still show one (Kerxs/Lumi#1).
    #[test]
    fn the_course_question_is_not_a_yes_no_prompt() {
        struct Seen(Mutex<Vec<String>>);
        impl JsonSink for Seen {
            fn emit(&self, json: &str) {
                self.0.lock().push(json.to_string());
            }
        }
        let seen = Arc::new(Seen(Mutex::new(Vec::new())));
        let (tx, rx) = std::sync::mpsc::channel();
        let answers = Answers {
            sink: seen.clone(),
            rx: Mutex::new(rx),
        };
        tx.send("2151141".to_string()).unwrap();
        assert_eq!(answers.read_line(xxt_core::run::COURSE_PROMPT), "2151141");
        assert!(seen.0.lock().is_empty(), "{:?}", seen.0.lock());
        tx.send("y".to_string()).unwrap();
        assert_eq!(answers.read_line("继续吗？[Y/n]"), "y");
        assert_eq!(seen.0.lock().len(), 1);
        assert!(seen.0.lock()[0].contains("\"prompt\""));
    }

    /// A phone screen with one judgement question; clicks are recorded, nothing else changes.
    struct FakePhone {
        acts: Mutex<Vec<String>>,
        reports: Mutex<Vec<String>>,
    }
    impl PhoneScreen for FakePhone {
        fn snapshot(&self) -> Result<String, String> {
            let n = |id: &str, role: &str, text: &str| json!({"id": id, "role": role, "text": text, "rect": [0, 0, 10, 10]});
            let mut t = n("t", "radio", "对");
            t["checked"] = json!(false);
            let mut f = n("f", "radio", "错");
            f["checked"] = json!(false);
            Ok(json!({"nodes": [n("h", "text", "1. 【判断题】月球是恒星。"), t, f], "area": [0, 0, 400, 800]}).to_string())
        }
        fn act(&self, action_json: &str) -> String {
            self.acts.lock().push(action_json.to_string());
            String::new()
        }
        fn screenshot(&self) -> String {
            String::new()
        }
        fn place(&self, _node: &str) -> String {
            String::new()
        }
        fn tint(&self, _areas_json: &str) -> String {
            String::new()
        }
        fn stopped(&self) -> bool {
            false
        }
        fn report(&self, json: &str) {
            self.reports.lock().push(json.to_string());
        }
    }

    #[test]
    fn screen_reading_goes_through_the_phone_screen() {
        let _g = SERIAL.lock();
        let (_d, config, template) = dirs();
        let fake = FakePhone {
            acts: Mutex::new(vec![]),
            reports: Mutex::new(vec![]),
        };
        // off by default
        std::fs::copy(&template, &config).unwrap();
        let r: Value = serde_json::from_str(&screen_run(&config, &fake)).unwrap();
        assert!(r["error"].as_str().unwrap().contains("屏幕读题"), "{r}");
        // on, with no answer source that knows it: read and shown, nothing clicked or submitted
        let mut ini = Ini::load(Path::new(&template)).unwrap();
        ini.set("screen", "enabled", "true");
        ini.set("tiku", "provider", "");
        ini.save(Path::new(&config)).unwrap();
        let r: Value = serde_json::from_str(&screen_run(&config, &fake)).unwrap();
        assert_eq!(r["total"], 1, "{r}");
        assert_eq!(r["submitted"], false);
        assert!(fake.acts.lock().is_empty(), "{:?}", fake.acts.lock());
        let reports = fake.reports.lock();
        assert!(reports.iter().any(|j| j.contains("\"answering\"")), "{reports:?}");
    }
}
