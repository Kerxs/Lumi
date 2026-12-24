//! Hot fixes: a newer task core for this exact app version, without a new release.
//!
//! The channel is the rules channel (`rules::channel_url`, release `hotfix-channel`), file
//! [`MANIFEST`], signed with the same Ed25519 key (`rules::read_manifest`). Built and signed with
//! `cargo run -p xxt-release -- hotfix …`. The manifest:
//! `{format, seq, hotfixes: [...], revoked: [[app, n], ...]}`, each hot fix
//!
//! ```text
//! {"app": "1.0.2", "n": 1, "note": "…",
//!  "files": {"windows-x86_64": {"file", "size", "sha256"}, "linux-x86_64": …,
//!            "android-arm64-v8a": …, "android-x86_64": …},
//!  "rules": {…}}
//! ```
//!
//! * `app` is the one app version it is for (exactly); `n` counts from 1 for each app version and
//!   is shown as `Version 1.0.2-Hotfix 0.0.1` ([`label`]);
//! * a hot fix holds every earlier one of its app version: the newest one for this platform is used;
//! * `files`: the task program of each platform (desktop: `chaoxing-worker`, the phone:
//!   `libxxtplus.so`); a platform not listed does not take it. No `files` at all: values only
//!   (`rules`, the same keys as the rules pack), every platform;
//! * `seq` never goes back, revoked ones are not used, size and SHA-256 are checked every start;
//! * [`MAX_TRIES`] runs in a row that never reached the course list: not used again here, the
//!   built-in core runs (`begin` / `healthy` / `not_its_fault`);
//! * the files are in `<data>/hotpatch/<app version>/`; other versions' folders are removed.
//!
//! Only released builds look online (`rules::should_fetch`); the 自动热更新 switch
//! (`common.hot_update`) and `XXTPLUS_HOTFIX=off` turn it off. The process running a hot fix gets
//! its number in [`ENV_N`] (desktop) or from the app (`enter`, the phone).

use crate::config::Ini;
use crate::http::Client;
use crate::rules;
use once_cell::sync::Lazy;
use parking_lot::RwLock;
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub const MANIFEST: &str = "patch-manifest.json";
/// Released task programs are about 10 MB. Debug builds on Linux keep their debug info inside the
/// program (well over 32 MiB), and `xxt-worker/tests/hotfix.rs` offers that very program.
pub const MAX_FILE: usize = if cfg!(debug_assertions) { 512 << 20 } else { 32 << 20 };
pub const MAX_TRIES: i64 = 3;
/// The hot fix a task process runs (set by the program that starts it).
pub const ENV_N: &str = "XXTPLUS_HOTFIX_N";

/// This build's platform name in `files`.
pub fn platform() -> &'static str {
    if cfg!(target_os = "android") {
        if cfg!(target_arch = "aarch64") {
            "android-arm64-v8a"
        } else {
            "android-x86_64"
        }
    } else if cfg!(windows) {
        "windows-x86_64"
    } else if cfg!(target_env = "ohos") {
        // HarmonyOS counts as target_os "linux". Neither it nor iOS runs downloaded programs: they
        // take the values of a hot fix only.
        "harmony"
    } else if cfg!(target_os = "ios") {
        "ios"
    } else if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            "macos-aarch64"
        } else {
            "macos-x86_64"
        }
    } else if cfg!(target_os = "linux") {
        "linux-x86_64"
    } else {
        "other"
    }
}

/// The file name a platform's task program is saved as.
pub fn program_name(platform: &str) -> &'static str {
    match platform {
        "windows-x86_64" => "chaoxing-worker.exe",
        p if p.starts_with("android-") => "libxxtplus.so",
        _ => "chaoxing-worker",
    }
}

// ------------------------------------------------------------------ names

/// `n` with decimal places: 1 → 0.0.1, 10 → 0.1.0, 123 → 1.2.3, 1234 → 12.3.4.
pub fn number(n: i64) -> String {
    let n = n.max(0);
    format!("{}.{}.{}", n / 100, n / 10 % 10, n % 10)
}

/// `Version 1.0.2`, with a hot fix `Version 1.0.2-Hotfix 0.0.1`.
pub fn label(app: &str, n: i64) -> String {
    let app = crate::display_version(app);
    if n > 0 {
        format!("Version {app}-Hotfix {}", number(n))
    } else {
        format!("Version {app}")
    }
}

// ------------------------------------------------------------------ manifest

#[derive(Debug, Clone, PartialEq)]
pub struct FileRef {
    pub file: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hotfix {
    pub app: String,
    pub n: i64,
    pub note: String,
    /// This platform's program; None: values only.
    pub file: Option<FileRef>,
    pub rules: Map<String, Value>,
}

fn file_ref(v: &Value) -> Option<FileRef> {
    let file = v.get("file")?.as_str()?.to_string();
    let size = v.get("size")?.as_u64()?;
    let sha256 = v.get("sha256")?.as_str()?.to_string();
    let plain = !file.is_empty()
        && file.len() <= 80
        && file.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
        && !file.starts_with('.');
    let hex = sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase());
    (plain && hex && size > 0 && size as usize <= MAX_FILE).then_some(FileRef { file, size, sha256 })
}

/// The hot fix to use for `app` on `platform`: the newest one of that version that this platform
/// takes, not revoked and not in `bad`.
pub fn select(manifest: &Map<String, Value>, app: &str, platform: &str, bad: &[i64]) -> Option<Hotfix> {
    let revoked: Vec<(String, i64)> = manifest
        .get("revoked")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|r| Some((r.get(0)?.as_str()?.to_string(), r.get(1)?.as_i64()?)))
        .collect();
    let mut found: Vec<Hotfix> = manifest
        .get("hotfixes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|h| {
            let happ = h.get("app")?.as_str()?;
            let n = h.get("n")?.as_i64().filter(|n| *n > 0)?;
            if happ != app || bad.contains(&n) || revoked.contains(&(happ.to_string(), n)) {
                return None;
            }
            let rules = h.get("rules").and_then(Value::as_object).cloned().unwrap_or_default();
            let file = match h.get("files").and_then(Value::as_object).filter(|f| !f.is_empty()) {
                // values only: every platform; nothing at all: nothing to use
                None if rules.is_empty() => return None,
                None => None,
                Some(files) => Some(file_ref(files.get(platform)?)?),
            };
            Some(Hotfix {
                app: happ.to_string(),
                n,
                note: h.get("note").and_then(Value::as_str).unwrap_or("").trim().to_string(),
                file,
                rules,
            })
        })
        .collect();
    found.sort_by_key(|h| std::cmp::Reverse(h.n));
    found.into_iter().next()
}

// ------------------------------------------------------------------ local state

pub fn root(data_dir: &Path) -> PathBuf {
    data_dir.join("hotpatch")
}

fn load_state(root: &Path) -> Map<String, Value> {
    std::fs::read(root.join("state.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_state(root: &Path, state: &Map<String, Value>) {
    let _ = std::fs::create_dir_all(root);
    let _ = crate::config::write_atomic(
        &root.join("state.json"),
        serde_json::to_string(state).unwrap_or_default().as_bytes(),
    );
}

/// The state of this app version: other versions' tries, bad and seen lists are dropped.
fn state_for(root: &Path, app: &str) -> Map<String, Value> {
    let mut state = load_state(root);
    if state.get("app").and_then(Value::as_str) != Some(app) {
        let seq = state.get("seq").cloned().unwrap_or(json!(0));
        state = Map::new();
        state.insert("seq".into(), seq);
        state.insert("app".into(), json!(app));
    }
    state
}

fn ints(state: &Map<String, Value>, key: &str) -> Vec<i64> {
    state
        .get(key)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default()
}

fn tries(state: &Map<String, Value>, n: i64) -> i64 {
    state
        .get("tries")
        .and_then(|t| t.get(n.to_string()))
        .and_then(Value::as_i64)
        .unwrap_or(0)
}

fn set_tries(state: &mut Map<String, Value>, n: i64, value: i64) {
    let t = state.entry("tries").or_insert(json!({}));
    if let Some(o) = t.as_object_mut() {
        o.insert(n.to_string(), json!(value.max(0)));
    }
}

/// Folders of other app versions (and their programs) are not needed any more.
fn remove_other_versions(root: &Path, app: &str) {
    let Ok(dir) = std::fs::read_dir(root) else { return };
    for e in dir.flatten() {
        if e.path().is_dir() && e.file_name().to_string_lossy() != app {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

fn file_ok(path: &Path, f: &FileRef) -> bool {
    std::fs::read(path).is_ok_and(|d| d.len() as u64 == f.size && rules::sha256_hex(&d) == f.sha256)
}

#[cfg(unix)]
fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o700));
}

#[cfg(not(unix))]
fn make_executable(_: &Path) {}

// ------------------------------------------------------------------ choosing

/// The hot fix in use and where its program is (None: values only).
#[derive(Debug, Clone, PartialEq)]
pub struct Active {
    pub hotfix: Hotfix,
    pub program: Option<PathBuf>,
}

/// Whether to use hot fixes at all (same switch as the rules pack).
pub fn enabled_in(ini: Option<&Ini>) -> bool {
    rules::enabled_in(ini)
}

/// The hot fix to run for this app version, its program checked again. `fetch`: read the channel
/// first and download what is missing (network, up to a few minutes); else only what is saved.
/// Never fails: None means the built-in core.
pub fn resolve(data_dir: &Path, ini: Option<&Ini>, fetch: bool) -> Option<Active> {
    resolve_for(data_dir, ini, fetch, &crate::telemetry::app_version(), platform())
}

/// Downloading a program: per mille (0..=1000), -1 when nothing is downloading.
static PROGRESS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);

/// How far the hot fix program download is (0.0..=1.0), None when nothing is downloading.
/// The desktop title bar and the phone's brand icon show it as a ring.
pub fn download_progress() -> Option<f32> {
    let p = PROGRESS.load(std::sync::atomic::Ordering::Relaxed);
    (p >= 0).then_some(p as f32 / 1000.0)
}

/// Clears the progress however the download ends.
struct Downloading;
impl Downloading {
    fn start() -> Self {
        PROGRESS.store(0, std::sync::atomic::Ordering::Relaxed);
        Downloading
    }
}
impl Drop for Downloading {
    fn drop(&mut self) {
        PROGRESS.store(-1, std::sync::atomic::Ordering::Relaxed);
    }
}

pub fn resolve_for(data_dir: &Path, ini: Option<&Ini>, fetch: bool, app: &str, platform: &str) -> Option<Active> {
    if !enabled_in(ini) {
        return None;
    }
    let root = root(data_dir);
    let _ = std::fs::create_dir_all(&root);
    remove_other_versions(&root, app);
    let mut state = state_for(&root, app);
    let saved_seq = state.get("seq").and_then(Value::as_i64).unwrap_or(0);
    let client = Client::plain(None, true);
    let base = rules::channel_url();
    let key = rules::channel_key();

    let mut manifest = None;
    if fetch {
        if let Some(raw) = rules::get(&client, &format!("{base}{MANIFEST}"), 10.0, 512 * 1024) {
            if let Some(m) = rules::read_manifest(&raw, key.as_ref()) {
                if m["seq"].as_i64().unwrap_or(0) >= saved_seq {
                    let _ = crate::config::write_atomic(&root.join(MANIFEST), &raw);
                    state.insert("seq".into(), m["seq"].clone());
                    manifest = Some(m);
                }
            }
        }
    }
    let manifest = manifest.or_else(|| {
        std::fs::read(root.join(MANIFEST))
            .ok()
            .and_then(|raw| rules::read_manifest(&raw, key.as_ref()))
            .filter(|m| m["seq"].as_i64().unwrap_or(0) >= saved_seq)
    });
    let Some(manifest) = manifest else {
        save_state(&root, &state);
        return None;
    };
    let mut bad = ints(&state, "bad");
    let dir = root.join(app);
    let mut chosen = None;
    while let Some(h) = select(&manifest, app, platform, &bad) {
        if tries(&state, h.n) >= MAX_TRIES {
            bad.push(h.n);
            let why = format!("Hotfix {} 连续 {MAX_TRIES} 次没有正常运行，已改用自带版本", number(h.n));
            state.insert("fallback".into(), json!(why));
            continue;
        }
        let Some(f) = h.file.clone() else {
            chosen = Some(Active { hotfix: h, program: None });
            break;
        };
        let path = dir.join(program_name(platform));
        let mut ok = file_ok(&path, &f);
        if !ok && fetch {
            let _bar = Downloading::start();
            let size = f.size.max(1);
            let report = Box::new(move |got: u64| {
                let p = (got.min(size) * 1000 / size) as i32;
                PROGRESS.store(p, std::sync::atomic::Ordering::Relaxed);
            });
            if let Some(data) = rules::get_with(&client, &format!("{base}{}", f.file), 300.0, MAX_FILE, Some(report)) {
                if data.len() as u64 == f.size && rules::sha256_hex(&data) == f.sha256 {
                    let _ = std::fs::create_dir_all(&dir);
                    ok = crate::config::write_atomic(&path, &data).is_ok();
                }
            }
        }
        if ok {
            make_executable(&path);
            chosen = Some(Active {
                hotfix: h,
                program: Some(path),
            });
        }
        // not here (offline, download failed, changed on disk): the built-in core this time; only
        // the newest program is kept, so an older hot fix would need a download as well
        break;
    }
    bad.sort_unstable();
    bad.dedup();
    state.insert("bad".into(), json!(bad));
    save_state(&root, &state);
    chosen
}

/// A run of hot fix `n` is starting (counted until it reaches the course list).
pub fn begin(data_dir: &Path, n: i64) {
    if n <= 0 {
        return;
    }
    let root = root(data_dir);
    let mut state = state_for(&root, &crate::telemetry::app_version());
    let t = tries(&state, n);
    set_tries(&mut state, n, t + 1);
    save_state(&root, &state);
}

// ------------------------------------------------------------------ the running process

struct Running {
    n: i64,
    data_dir: Option<PathBuf>,
}

static RUNNING: Lazy<RwLock<Running>> = Lazy::new(|| RwLock::new(Running { n: 0, data_dir: None }));

/// This process runs hot fix `n` (0: none): its values are applied (call after
/// `rules::activate`). The desktop's task process reads `n` from [`ENV_N`] ([`enter_from_env`]).
pub fn enter(data_dir: &Path, n: i64) {
    let values = saved_hotfix(data_dir, n).map(|h| h.rules).unwrap_or_default();
    rules::apply_hotfix(&values);
    if n > 0 {
        // the statistics: which hot fix runs (a number, like the other gauges)
        crate::telemetry::gauge("app.hotfix", n as f64);
    }
    *RUNNING.write() = Running {
        n: n.max(0),
        data_dir: Some(data_dir.to_path_buf()),
    };
}

/// What a hot fix's task program needs from the program starting it: its number, and the captcha
/// model (it is next to the installed program, not next to the hot fix).
pub fn child_env(n: i64) -> Vec<(String, String)> {
    let mut env = vec![(ENV_N.to_string(), n.max(0).to_string())];
    if let Some(model) = crate::ocr::model_path() {
        env.push(("XXTPLUS_OCR_MODEL".into(), model.to_string_lossy().into_owned()));
    }
    env
}

/// Hot fix `n` of this app version in the saved manifest (signature checked), whatever platform.
fn saved_hotfix(data_dir: &Path, n: i64) -> Option<Hotfix> {
    if n <= 0 {
        return None;
    }
    let app = crate::telemetry::app_version();
    let raw = std::fs::read(root(data_dir).join(MANIFEST)).ok()?;
    let m = rules::read_manifest(&raw, rules::channel_key().as_ref())?;
    let h = m
        .get("hotfixes")?
        .as_array()?
        .iter()
        .find(|h| h.get("app").and_then(Value::as_str) == Some(app.as_str()) && h.get("n").and_then(Value::as_i64) == Some(n))?;
    Some(Hotfix {
        app,
        n,
        note: h.get("note").and_then(Value::as_str).unwrap_or("").trim().to_string(),
        file: None,
        rules: h.get("rules").and_then(Value::as_object).cloned().unwrap_or_default(),
    })
}

/// Hot fix `n` crashed the app while loading (the phone): not used again here.
pub fn give_up(data_dir: &Path, n: i64) {
    if n <= 0 {
        return;
    }
    let root = root(data_dir);
    let mut state = state_for(&root, &crate::telemetry::app_version());
    set_tries(&mut state, n, MAX_TRIES);
    save_state(&root, &state);
}

/// The notice of the hot fix this process runs ([`enter`]), the first time.
pub fn running_notice(data_dir: &Path) -> Option<(String, String)> {
    let hotfix = saved_hotfix(data_dir, running())?;
    take_notice(data_dir, &Active { hotfix, program: None })
}

pub fn env_n() -> i64 {
    std::env::var(ENV_N).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0)
}

pub fn enter_from_env(data_dir: &Path) {
    enter(data_dir, env_n());
}

pub fn running() -> i64 {
    RUNNING.read().n
}

fn set_running_tries(f: impl Fn(i64) -> i64) {
    let r = RUNNING.read();
    let (Some(dir), n) = (r.data_dir.clone(), r.n) else { return };
    drop(r);
    if n <= 0 {
        return;
    }
    let root = root(&dir);
    let mut state = state_for(&root, &crate::telemetry::app_version());
    let t = tries(&state, n);
    set_tries(&mut state, n, f(t));
    save_state(&root, &state);
}

/// The run reached the course list: the hot fix works.
pub fn healthy() {
    set_running_tries(|_| 0);
}

/// The run stopped for a reason that is not the core's (wrong password …): not counted.
pub fn not_its_fault() {
    set_running_tries(|t| t - 1);
}

/// One line for the run log: `任务核心：Version 1.0.2-Hotfix 0.0.1`, and a hot fix given up.
pub fn describe(data_dir: Option<&Path>) -> String {
    let mut text = format!("任务核心：{}", label(&crate::telemetry::app_version(), running()));
    let dir = data_dir.map(Path::to_path_buf).or_else(|| RUNNING.read().data_dir.clone());
    if let Some(dir) = dir {
        let state = load_state(&root(&dir));
        if let Some(why) = state.get("fallback").and_then(Value::as_str) {
            text.push_str(&format!("（{why}）"));
        }
    }
    text
}

// ------------------------------------------------------------------ the notice

/// Whether the hot fix's notice has not been shown yet (1.1.0: shown as soon as it is downloaded,
/// with the title bar animation; [`take_notice`] then marks it shown).
pub fn notice_pending(data_dir: &Path, active: &Active) -> bool {
    let h = &active.hotfix;
    h.n > 0 && !ints(&state_for(&root(data_dir), &h.app), "seen").contains(&h.n)
}

/// The notice of hot fix `n` the first time it is used: (title, text); after that None. None for
/// `n` 0: no hot fix, no notice.
pub fn take_notice(data_dir: &Path, active: &Active) -> Option<(String, String)> {
    let h = &active.hotfix;
    if h.n <= 0 {
        return None;
    }
    let root = root(data_dir);
    let mut state = state_for(&root, &h.app);
    let mut seen = ints(&state, "seen");
    if seen.contains(&h.n) {
        return None;
    }
    seen.push(h.n);
    state.insert("seen".into(), json!(seen));
    // a hot fix that runs again is a fresh start: what fell back before is no longer news
    state.remove("fallback");
    save_state(&root, &state);
    let note = if h.note.is_empty() {
        "解决了一些已知问题。".to_string()
    } else {
        h.note.clone()
    };
    Some(("热更新".into(), format!("{}\n{note}", label(&h.app, h.n))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn numbers_and_labels() {
        assert_eq!(number(1), "0.0.1");
        assert_eq!(number(9), "0.0.9");
        assert_eq!(number(10), "0.1.0");
        assert_eq!(number(123), "1.2.3");
        assert_eq!(number(1234), "12.3.4");
        assert_eq!(label("1.0.2", 0), "Version 1.0.2", "no hot fix: no Hotfix");
        assert_eq!(label("1.0.2", 1), "Version 1.0.2-Hotfix 0.0.1");
        assert_eq!(label("1.0.2", 10), "Version 1.0.2-Hotfix 0.1.0");
        assert_eq!(label("1.1.0-Beta1", 0), "Version 1.1.0 Beta1", "a test build reads with a space");
    }

    fn file(name: &str) -> Value {
        json!({"file": name, "size": 3, "sha256": rules::sha256_hex(b"abc")})
    }

    fn manifest(hotfixes: Value, revoked: Value) -> Map<String, Value> {
        json!({"format": 1, "seq": 1, "hotfixes": hotfixes, "revoked": revoked})
            .as_object()
            .cloned()
            .unwrap()
    }

    #[test]
    fn select_exact_version_platform_newest() {
        let m = manifest(
            json!([
                {"app": "1.0.2", "n": 1, "note": "一", "files": {"windows-x86_64": file("w1"), "linux-x86_64": file("l1")}},
                {"app": "1.0.2", "n": 2, "note": "二", "files": {"android-arm64-v8a": file("a2")}},
                {"app": "1.0.2", "n": 3, "note": "三", "rules": {"chapter.max_tries": 7}},
                {"app": "1.0.3", "n": 4, "files": {"windows-x86_64": file("w4")}},
                {"app": "1.0.2", "n": 5, "files": {"windows-x86_64": {"file": "../evil", "size": 3, "sha256": rules::sha256_hex(b"abc")}}},
                {"app": "1.0.2", "n": 6}
            ]),
            json!([]),
        );
        // values only reach every platform; newest first
        let w = select(&m, "1.0.2", "windows-x86_64", &[]).unwrap();
        assert_eq!((w.n, w.file.is_none()), (3, true));
        // bad / not this platform: the next older one this platform takes
        assert_eq!(select(&m, "1.0.2", "windows-x86_64", &[3]).unwrap().n, 1);
        assert_eq!(select(&m, "1.0.2", "linux-x86_64", &[3]).unwrap().file.unwrap().file, "l1");
        assert_eq!(select(&m, "1.0.2", "android-arm64-v8a", &[3]).unwrap().n, 2);
        assert!(select(&m, "1.0.2", "android-x86_64", &[3]).is_none());
        // exactly this version: 1.0.3's is not for 1.0.2, and nothing for 1.0.1
        assert!(select(&m, "1.0.1", "windows-x86_64", &[]).is_none());
        assert_eq!(select(&m, "1.0.3", "windows-x86_64", &[]).unwrap().n, 4);
        // revoked
        let r = manifest(m["hotfixes"].clone(), json!([["1.0.2", 3], ["1.0.2", 1]]));
        assert!(select(&r, "1.0.2", "windows-x86_64", &[]).is_none());
    }

    // ---- the channel on a local server (rules' channel address and test key are process-wide)

    fn app() -> String {
        crate::telemetry::app_version()
    }

    struct Channel {
        sk: SigningKey,
        files: std::sync::Arc<parking_lot::Mutex<std::collections::HashMap<String, Vec<u8>>>>,
        srv: crate::testsrv::Server,
    }

    impl Channel {
        fn new() -> Self {
            let files = std::sync::Arc::new(parking_lot::Mutex::new(std::collections::HashMap::<String, Vec<u8>>::new()));
            let f = files.clone();
            let srv = crate::testsrv::Server::start(move |h| {
                let name = h.path.rsplit('/').next().unwrap_or("").to_string();
                match f.lock().get(&name) {
                    Some(b) => crate::testsrv::Reply::ok(b.clone()),
                    None => crate::testsrv::Reply::new(404, "missing"),
                }
            });
            Channel {
                sk: SigningKey::from_bytes(&[11u8; 32]),
                files,
                srv,
            }
        }

        fn program(&self, n: i64, body: &[u8]) -> Value {
            let name = format!("lumi-hotfix-{}-{n}-linux-x86_64", app());
            self.files.lock().insert(name.clone(), body.to_vec());
            json!({"app": app(), "n": n, "note": format!("修复 {n}"),
                   "files": {"linux-x86_64": {"file": name, "size": body.len(), "sha256": rules::sha256_hex(body)}}})
        }

        fn publish(&self, seq: i64, hotfixes: Vec<Value>, revoked: Value) {
            let payload = json!({"format": 1, "seq": seq, "hotfixes": hotfixes, "revoked": revoked}).to_string();
            let sig = hex::encode(self.sk.sign(payload.as_bytes()).to_bytes());
            let raw = json!({"payload": payload, "signature": sig}).to_string().into_bytes();
            self.files.lock().insert(MANIFEST.into(), raw);
        }
    }

    struct Env;

    impl Drop for Env {
        fn drop(&mut self) {
            std::env::remove_var("XXTPLUS_HOTFIX_URL");
            std::env::remove_var("XXTPLUS_HOTFIX");
            rules::set_test_key(None);
            rules::reset_for_tests();
            *RUNNING.write() = Running { n: 0, data_dir: None };
        }
    }

    fn n_of(a: &Option<Active>) -> i64 {
        a.as_ref().map(|a| a.hotfix.n).unwrap_or(0)
    }

    /// The download bar: the program's bytes are reported as they arrive, ending at its size.
    #[test]
    fn program_download_reports_progress() {
        let body = vec![7u8; 900 * 1024];
        let served = body.clone();
        let srv = crate::testsrv::Server::start(move |_| crate::testsrv::Reply::ok(served.clone()));
        let seen = std::sync::Arc::new(parking_lot::Mutex::new(Vec::<u64>::new()));
        let log = seen.clone();
        let got = rules::get_with(
            &Client::plain(None, true),
            &format!("{}/p", srv.origin),
            30.0,
            MAX_FILE,
            Some(Box::new(move |n| log.lock().push(n))),
        )
        .unwrap();
        assert_eq!(got, body);
        let seen = seen.lock();
        assert!(seen.len() > 1, "reported along the way: {seen:?}");
        assert!(seen.windows(2).all(|w| w[0] < w[1]), "only grows");
        assert_eq!(*seen.last().unwrap(), body.len() as u64);
    }

    #[test]
    fn channel_download_verify_fallback_notice() {
        let _g = crate::testsrv::lock();
        let ch = Channel::new();
        let _env = Env;
        std::env::remove_var("XXTPLUS_HOTFIX");
        std::env::set_var("XXTPLUS_HOTFIX_URL", &ch.srv.origin);
        rules::set_test_key(Some(ch.sk.verifying_key().to_bytes()));
        let data = tempfile::tempdir().unwrap();
        let dir = data.path();
        let go = |fetch| resolve_for(dir, None, fetch, &app(), "linux-x86_64");

        // nothing published: the built-in core, no notice, no Hotfix in the log line
        assert_eq!(go(true), None);
        assert_eq!(label(&app(), running()), format!("Version {}", crate::display_version(&app())));

        // published: downloaded, checked, kept; an old version's folder is cleaned up
        std::fs::create_dir_all(root(dir).join("0.0.9")).unwrap();
        let h1 = ch.program(1, b"program one");
        ch.publish(1, vec![h1.clone()], json!([]));
        let a = go(true).unwrap();
        assert_eq!(a.hotfix.n, 1);
        let program = a.program.clone().unwrap();
        assert_eq!(std::fs::read(&program).unwrap(), b"program one");
        assert!(!root(dir).join("0.0.9").exists());

        assert_eq!(download_progress(), None, "the bar is cleared when the download ends");

        // the notice once, then never again
        assert!(notice_pending(dir, &a), "downloaded, not shown yet");
        let (title, text) = take_notice(dir, &a).unwrap();
        assert_eq!(title, "热更新");
        assert_eq!(text, format!("Version {}-Hotfix 0.0.1\n修复 1", crate::display_version(&app())));
        assert_eq!(take_notice(dir, &a), None);
        assert!(!notice_pending(dir, &a));

        // offline: the saved copy, checked again; a changed file is not run
        ch.files.lock().clear();
        assert_eq!(n_of(&go(false)), 1);
        std::fs::write(&program, b"program 0ne").unwrap();
        assert_eq!(go(false), None, "a changed program is not run");
        // back online: downloaded again
        ch.program(1, b"program one");
        ch.publish(1, vec![h1.clone()], json!([]));
        assert_eq!(n_of(&go(true)), 1);

        // the seq never goes back
        let h2 = ch.program(2, b"program two");
        ch.publish(3, vec![h1.clone(), h2.clone()], json!([]));
        assert_eq!(n_of(&go(true)), 2);
        ch.publish(2, vec![h1.clone()], json!([]));
        assert_eq!(n_of(&go(true)), 2, "an older manifest is ignored");

        // runs that never reach the course list: given up after MAX_TRIES, the older one is used
        for _ in 0..MAX_TRIES {
            begin(dir, 2);
        }
        ch.publish(4, vec![h1.clone(), h2.clone()], json!([]));
        assert_eq!(n_of(&go(true)), 1, "hot fix 2 given up");
        enter(dir, 1);
        assert!(
            describe(Some(dir)).contains("Hotfix 0.0.2 连续 3 次没有正常运行"),
            "{}",
            describe(Some(dir))
        );
        // a run that works resets the count; one that stopped for another reason is not counted
        begin(dir, 1);
        begin(dir, 1);
        healthy();
        begin(dir, 1);
        begin(dir, 1);
        not_its_fault();
        begin(dir, 1);
        assert_eq!(n_of(&go(false)), 1, "two failed starts after a good one: still used");
        assert_eq!(
            describe(None),
            format!(
                "任务核心：Version {}-Hotfix 0.0.1（Hotfix 0.0.2 连续 3 次没有正常运行，已改用自带版本）",
                crate::display_version(&app())
            )
        );

        // revoked: the built-in core
        ch.publish(5, vec![h1.clone(), h2.clone()], json!([[app(), 1]]));
        assert_eq!(go(true), None);

        // another key's manifest is not taken
        let other = SigningKey::from_bytes(&[12u8; 32]);
        let payload = json!({"format": 1, "seq": 9, "hotfixes": [h1], "revoked": []}).to_string();
        let raw = json!({"payload": payload, "signature": hex::encode(other.sign(payload.as_bytes()).to_bytes())});
        ch.files.lock().insert(MANIFEST.into(), raw.to_string().into_bytes());
        assert_eq!(go(true), None);

        // switched off: nothing
        std::env::set_var("XXTPLUS_HOTFIX", "off");
        assert_eq!(go(true), None);
    }

    #[test]
    fn values_only_hotfix_applies_its_rules() {
        let _g = crate::testsrv::lock();
        let ch = Channel::new();
        let _env = Env;
        std::env::remove_var("XXTPLUS_HOTFIX");
        std::env::set_var("XXTPLUS_HOTFIX_URL", &ch.srv.origin);
        rules::set_test_key(Some(ch.sk.verifying_key().to_bytes()));
        let data = tempfile::tempdir().unwrap();
        let dir = data.path();
        ch.publish(
            1,
            vec![json!({"app": crate::telemetry::app_version(), "n": 1, "note": "",
                        "rules": {"chapter.max_tries": 9, "unknown.key": 1, "captcha.cooldown": "x"}})],
            json!([]),
        );
        let a = resolve(dir, None, true).unwrap();
        assert_eq!(a.program, None);
        let before = rules::value("captcha.cooldown");
        enter(dir, a.hotfix.n);
        assert_eq!(rules::value("chapter.max_tries"), json!(9));
        assert_eq!(rules::value("captcha.cooldown"), before, "a value of another type is not taken");
        // no note written: the usual words
        assert!(take_notice(dir, &a).unwrap().1.ends_with("\n解决了一些已知问题。"));
    }
}
