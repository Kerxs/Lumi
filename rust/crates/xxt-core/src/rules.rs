//! Signed rules pack: values that change when 超星 changes (salts, thresholds, retry counts …).
//!
//! The defaults are built in (`resource/rules.json`). A newer set can come from the signed channel
//! (release `hotfix-channel` of [`REPO`]): `rules-manifest.json` and `xxtplus-rules-<id>.json`,
//! built with `xxt-release` (`cargo run -p xxt-release -- rules …`). Trust and safety:
//! * the manifest is signed with the developer's Ed25519 key (`PUBLIC_KEY`, same key);
//! * `seq` never goes back (an old manifest cannot bring back a revoked pack);
//! * a pack names the app versions it is for (`app_min`–`app_max`), and can be `revoked`;
//! * the pack file's size and SHA-256 are in the manifest;
//! * only keys of the built-in set with the same JSON type are taken, anything else is ignored;
//! * 3 runs in a row with a pack that never reached the course list → not used again here;
//! * no network: the saved manifest (signature checked again) and pack are used.
//!
//! Any problem: the built-in values. Only released builds look online (like telemetry);
//! `XXTPLUS_HOTFIX=off` turns it off, `XXTPLUS_HOTFIX_URL` (127.0.0.1 or this repo) for tests.

use crate::config::Ini;
use crate::http::{Client, Request};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use once_cell::sync::Lazy;
use parking_lot::RwLock;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const REPO: &str = "Kerxs/Lumi";
pub const PUBLIC_KEY: &str = "d99f076dac5857da0b606022cd4462e7125412641b8bec6abf726b24b8f2d826";
pub const FORMAT: i64 = 1;
pub const MANIFEST: &str = "rules-manifest.json";
pub const MAX_PACK: usize = 256 * 1024;
pub const MAX_UNCONFIRMED: i64 = 3;

static DEFAULTS: Lazy<Map<String, Value>> = Lazy::new(|| serde_json::from_str(include_str!("../resource/rules.json")).unwrap_or_default());

struct State {
    values: Map<String, Value>,
    id: i64,
    root: Option<PathBuf>,
    last_fallback: String,
    reason: String,
}

static STATE: Lazy<RwLock<State>> = Lazy::new(|| {
    RwLock::new(State {
        values: DEFAULTS.clone(),
        id: 0,
        root: None,
        last_fallback: String::new(),
        reason: "未启用".into(),
    })
});

pub fn trusted_prefix() -> String {
    format!("https://github.com/{REPO}/releases/download/")
}

pub fn channel_url() -> String {
    let url = std::env::var("XXTPLUS_HOTFIX_URL").unwrap_or_default();
    let url = url.trim();
    if !url.is_empty() && (url.starts_with("http://127.0.0.1:") || url.starts_with(&trusted_prefix())) {
        return format!("{}/", url.trim_end_matches('/'));
    }
    format!("{}hotfix-channel/", trusted_prefix())
}

// ------------------------------------------------------------------ values

/// Debug builds only (like `http::test_origin`): integration tests shorten the waits
/// (`captcha.cooldown`, `video.confirm_checks` …). The same rule as a pack: known keys of the same
/// type. Release builds do not have it.
#[cfg(debug_assertions)]
static TEST_OVERRIDES: Lazy<RwLock<Map<String, Value>>> = Lazy::new(|| RwLock::new(Map::new()));

#[cfg(debug_assertions)]
pub fn override_for_tests(values: Value) {
    let pack = values.as_object().cloned().unwrap_or_default();
    let merged = merge(&pack);
    *TEST_OVERRIDES.write() = merged.into_iter().filter(|(k, _)| pack.contains_key(k)).collect();
}

pub fn value(key: &str) -> Value {
    #[cfg(debug_assertions)]
    if let Some(v) = TEST_OVERRIDES.read().get(key) {
        return v.clone();
    }
    STATE
        .read()
        .values
        .get(key)
        .cloned()
        .or_else(|| DEFAULTS.get(key).cloned())
        .unwrap_or(Value::Null)
}

pub fn f64_or(key: &str, fallback: f64) -> f64 {
    value(key).as_f64().unwrap_or(fallback)
}

pub fn u32_or(key: &str, fallback: u32) -> u32 {
    value(key).as_u64().map(|v| v as u32).unwrap_or(fallback)
}

pub fn str_or(key: &str, fallback: &str) -> String {
    value(key).as_str().map(str::to_string).unwrap_or_else(|| fallback.to_string())
}

pub fn list_f64(key: &str, fallback: &[f64]) -> Vec<f64> {
    match value(key).as_array() {
        Some(a) if a.iter().all(Value::is_number) && !a.is_empty() => a.iter().filter_map(Value::as_f64).collect(),
        _ => fallback.to_vec(),
    }
}

pub fn list_str(key: &str) -> Vec<String> {
    value(key)
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

fn same_type(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(_), Value::Number(_)) | (Value::String(_), Value::String(_)) | (Value::Bool(_), Value::Bool(_)) => true,
        (Value::Array(x), Value::Array(y)) => match (x.first(), y.first()) {
            (Some(p), _) => y.iter().all(|v| same_type(p, v)),
            (None, _) => true,
        },
        (Value::Object(_), Value::Object(_)) => true,
        _ => false,
    }
}

/// The built-in values with the pack's known, same-typed keys on top.
pub fn merge(pack: &Map<String, Value>) -> Map<String, Value> {
    let mut out = DEFAULTS.clone();
    for (k, v) in pack {
        if let Some(d) = DEFAULTS.get(k) {
            if same_type(d, v) {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out
}

// ------------------------------------------------------------------ manifest

pub fn parse_version(text: &str) -> Vec<u64> {
    text.trim()
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|p| p.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0))
        .collect()
}

fn cmp_version(a: &[u64], b: &[u64]) -> std::cmp::Ordering {
    let n = a.len().max(b.len());
    for i in 0..n {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x.cmp(&y);
        }
    }
    std::cmp::Ordering::Equal
}

pub fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// The manifest inside a channel file, or None unless signed with `key` (default PUBLIC_KEY).
pub fn read_manifest(raw: &[u8], key: Option<&[u8; 32]>) -> Option<Map<String, Value>> {
    let outer: Value = serde_json::from_slice(raw).ok()?;
    let payload = outer.get("payload")?.as_str()?;
    let sig = hex::decode(outer.get("signature")?.as_str()?).ok()?;
    let key_bytes: [u8; 32] = match key {
        Some(k) => *k,
        None => hex::decode(PUBLIC_KEY).ok()?.try_into().ok()?,
    };
    let vk = VerifyingKey::from_bytes(&key_bytes).ok()?;
    let sig = Signature::from_slice(&sig).ok()?;
    vk.verify(payload.as_bytes(), &sig).ok()?;
    let m: Map<String, Value> = serde_json::from_str(payload).ok()?;
    if m.get("format")?.as_i64()? != FORMAT || !m.get("seq")?.is_i64() {
        return None;
    }
    Some(m)
}

/// The key `activate` checks with: PUBLIC_KEY, or a test key (test builds only; debug builds also
/// `XXTPLUS_HOTFIX_TEST_KEY`, for the end-to-end tests of the apps).
#[cfg(not(test))]
pub(crate) fn channel_key() -> Option<[u8; 32]> {
    #[cfg(debug_assertions)]
    if let Some(k) = std::env::var("XXTPLUS_HOTFIX_TEST_KEY")
        .ok()
        .and_then(|h| hex::decode(h.trim()).ok())
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
    {
        return Some(k);
    }
    None
}

#[cfg(test)]
static TEST_KEY: RwLock<Option<[u8; 32]>> = RwLock::new(None);

#[cfg(test)]
pub(crate) fn set_test_key(key: Option<[u8; 32]>) {
    *TEST_KEY.write() = key;
}

#[cfg(test)]
pub(crate) fn channel_key() -> Option<[u8; 32]> {
    *TEST_KEY.read()
}

fn pack_ok(p: &Value) -> bool {
    let id = p.get("id").and_then(Value::as_i64).unwrap_or(0);
    let hex64 = |s: Option<&Value>| {
        s.and_then(Value::as_str)
            .is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()))
    };
    let size = p.get("size").and_then(Value::as_u64).unwrap_or(0) as usize;
    id > 0
        && p.get("file").and_then(Value::as_str) == Some(format!("xxtplus-rules-{id}.json").as_str())
        && hex64(p.get("sha256"))
        && size > 0
        && size <= MAX_PACK
}

/// Packs for this app version, newest first, without revoked and locally failed ones.
pub fn candidates(manifest: &Map<String, Value>, version: &str, bad: &[i64]) -> Vec<Value> {
    let revoked: Vec<i64> = manifest
        .get("revoked")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default();
    let now = parse_version(version);
    let mut found: Vec<Value> = manifest
        .get("packages")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|p| pack_ok(p))
        .filter(|p| {
            let id = p["id"].as_i64().unwrap_or(0);
            if revoked.contains(&id) || bad.contains(&id) {
                return false;
            }
            let lo = parse_version(p.get("app_min").and_then(Value::as_str).unwrap_or("0"));
            let hi = parse_version(p.get("app_max").and_then(Value::as_str).unwrap_or("0"));
            cmp_version(&lo, &now).is_le() && cmp_version(&now, &hi).is_le()
        })
        .cloned()
        .collect();
    found.sort_by_key(|p| std::cmp::Reverse(p["id"].as_i64().unwrap_or(0)));
    found
}

/// The values of a pack file checked against its manifest entry.
pub fn read_pack(data: &[u8], entry: &Value) -> Option<Map<String, Value>> {
    if data.len() as u64 != entry.get("size")?.as_u64()? || sha256_hex(data) != entry.get("sha256")?.as_str()? {
        return None;
    }
    let v: Value = serde_json::from_slice(data).ok()?;
    v.get("values")?.as_object().cloned()
}

// ------------------------------------------------------------------ local state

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

pub(crate) fn get(client: &Client, url: &str, timeout: f64, limit: usize) -> Option<Vec<u8>> {
    get_with(client, url, timeout, limit, None)
}

/// [`get`], reporting the bytes read so far.
pub(crate) fn get_with(
    client: &Client,
    url: &str,
    timeout: f64,
    limit: usize,
    progress: Option<Box<dyn Fn(u64) + Send + Sync>>,
) -> Option<Vec<u8>> {
    let mut req = Request::get(url)
        .header("User-Agent", "xxtplus-rules")
        .timeout_all(timeout)
        .no_retry();
    if let Some(p) = progress {
        req = req.on_progress(p);
    }
    let r = client.send(req).ok()?;
    (r.status == 200 && r.body.len() <= limit).then_some(r.body)
}

/// The 自动热更新 switch (common.hot_update, default on) and `XXTPLUS_HOTFIX=off`.
pub fn enabled_in(ini: Option<&Ini>) -> bool {
    if std::env::var("XXTPLUS_HOTFIX")
        .unwrap_or_default()
        .trim()
        .eq_ignore_ascii_case("off")
    {
        return false;
    }
    ini.map(|i| i.get_bool("common", "hot_update", true)).unwrap_or(true)
}

/// Whether to look online: released builds, or a test channel set.
pub fn should_fetch() -> bool {
    crate::telemetry::released() || std::env::var("XXTPLUS_HOTFIX_URL").is_ok_and(|v| !v.trim().is_empty())
}

/// Use the newest good pack for this app version. `count`: a task run (it calls `mark_healthy`
/// once it has the course list). Never fails.
pub fn activate(data_dir: &Path, ini: Option<&Ini>, fetch: bool, count: bool) {
    let mut st = STATE.write();
    st.values = DEFAULTS.clone();
    st.id = 0;
    if !enabled_in(ini) {
        st.reason = "已关闭".into();
        return;
    }
    let root = data_dir.join("rules");
    let _ = std::fs::create_dir_all(&root);
    st.root = Some(root.clone());
    let mut state = load_state(&root);
    st.last_fallback = state.get("last_fallback").and_then(Value::as_str).unwrap_or("").to_string();
    let saved_seq = state.get("seq").and_then(Value::as_i64).unwrap_or(0);
    let client = Client::plain(None, true);
    let base = channel_url();

    let mut manifest = None;
    if fetch {
        if let Some(raw) = get(&client, &format!("{base}{MANIFEST}"), 5.0, 256 * 1024) {
            if let Some(m) = read_manifest(&raw, channel_key().as_ref()) {
                if m["seq"].as_i64().unwrap_or(0) >= saved_seq {
                    let _ = crate::config::write_atomic(&root.join(MANIFEST), &raw);
                    state.insert("seq".into(), m["seq"].clone());
                    manifest = Some(m);
                }
            }
        }
    }
    if manifest.is_none() {
        manifest = std::fs::read(root.join(MANIFEST))
            .ok()
            .and_then(|raw| read_manifest(&raw, channel_key().as_ref()))
            .filter(|m| m["seq"].as_i64().unwrap_or(0) >= saved_seq);
    }
    let Some(manifest) = manifest else {
        save_state(&root, &state);
        st.reason = "没有可用的规则更新".into();
        return;
    };
    let mut bad: Vec<i64> = state
        .get("bad")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_i64).collect())
        .unwrap_or_default();
    let version = crate::telemetry::app_version();
    for pack in candidates(&manifest, &version, &bad.clone()) {
        let id = pack["id"].as_i64().unwrap_or(0);
        let key = id.to_string();
        let pending = state.get("pending").and_then(|p| p.get(&key)).and_then(Value::as_i64).unwrap_or(0);
        if pending >= MAX_UNCONFIRMED {
            bad.push(id);
            let why = format!("#{id} 连续 {MAX_UNCONFIRMED} 次没有正常运行");
            state.insert("last_fallback".into(), json!(why));
            st.last_fallback = why;
            continue;
        }
        let file = root.join(format!("xxtplus-rules-{id}.json"));
        let mut values = std::fs::read(&file).ok().and_then(|d| read_pack(&d, &pack));
        if values.is_none() && fetch {
            if let Some(data) = get(&client, &format!("{base}{}", pack["file"].as_str().unwrap_or("")), 15.0, MAX_PACK) {
                values = read_pack(&data, &pack);
                if values.is_some() {
                    let _ = crate::config::write_atomic(&file, &data);
                }
            }
        }
        let Some(values) = values else { continue };
        if count {
            let p = state.entry("pending").or_insert(json!({}));
            if let Some(o) = p.as_object_mut() {
                o.insert(key, json!(pending + 1));
            }
        }
        state.insert("bad".into(), json!(bad));
        state.insert("active".into(), json!(id));
        save_state(&root, &state);
        st.values = merge(&values);
        st.id = id;
        st.reason.clear();
        return;
    }
    state.insert("bad".into(), json!(bad));
    state.insert("active".into(), json!(0));
    save_state(&root, &state);
    st.reason = "没有适用于这个版本的规则更新".into();
}

fn set_pending(f: impl Fn(i64) -> i64) {
    let st = STATE.read();
    let (Some(root), id) = (st.root.clone(), st.id) else { return };
    if id == 0 {
        return;
    }
    drop(st);
    let mut state = load_state(&root);
    let p = state.entry("pending").or_insert(json!({}));
    if let Some(o) = p.as_object_mut() {
        let n = o.get(&id.to_string()).and_then(Value::as_i64).unwrap_or(0);
        o.insert(id.to_string(), json!(f(n)));
    }
    save_state(&root, &state);
}

/// A hot fix's values (`hotpatch.rs`) on top of what is in use: known keys of the same type only.
pub fn apply_hotfix(values: &Map<String, Value>) {
    if values.is_empty() {
        return;
    }
    let mut st = STATE.write();
    for (k, v) in values {
        if DEFAULTS.get(k).is_some_and(|d| same_type(d, v)) {
            st.values.insert(k.clone(), v.clone());
        }
    }
}

/// The run reached the course list with this pack: it works.
pub fn mark_healthy() {
    set_pending(|_| 0);
    let st = STATE.read();
    if !st.last_fallback.is_empty() {
        if let Some(root) = &st.root {
            let mut state = load_state(root);
            if state.remove("last_fallback").is_some() {
                save_state(root, &state);
            }
        }
    }
}

/// The run stopped for a reason that is not the rules' (wrong password …): this start does not count.
pub fn not_its_fault() {
    set_pending(|n| (n - 1).max(0));
}

pub fn active_id() -> i64 {
    STATE.read().id
}

pub fn last_fallback() -> String {
    STATE.read().last_fallback.clone()
}

/// One line for the run log when a rules pack is in use or was given up (None otherwise: the
/// version is in `hotpatch::describe`'s line).
pub fn describe() -> Option<String> {
    let st = STATE.read();
    st.root.as_ref()?;
    if st.id == 0 && st.last_fallback.is_empty() {
        return None;
    }
    let v = crate::telemetry::app_version();
    let mut text = if st.id > 0 {
        format!("任务规则：更新 #{}（{v}）", st.id)
    } else {
        format!("任务规则：自带版本 {v}")
    };
    if !st.last_fallback.is_empty() {
        text.push_str(&format!("；更新 {}，已停用", st.last_fallback));
    }
    Some(text)
}

#[cfg(test)]
pub fn reset_for_tests() {
    let mut st = STATE.write();
    st.values = DEFAULTS.clone();
    st.id = 0;
    st.root = None;
    st.last_fallback.clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn merge_takes_known_same_typed_keys() {
        let pack: Map<String, Value> = serde_json::from_value(json!({
            "captcha.cooldown": 45, "video.enc_salt": 7, "unknown": 1, "video.rt_fallback": [0.8, "x"]
        }))
        .unwrap();
        let m = merge(&pack);
        assert_eq!(m["captcha.cooldown"], json!(45));
        assert_eq!(m["video.enc_salt"], json!("d_yHJ!$pdA~5"));
        assert!(!m.contains_key("unknown"));
        assert_eq!(m["video.rt_fallback"], json!([0.9, 1]));
    }

    #[test]
    fn manifest_signature_and_candidates() {
        let sk = SigningKey::from_bytes(&[7u8; 32]);
        let pk = sk.verifying_key().to_bytes();
        let pack = br#"{"values":{"captcha.cooldown":40}}"#;
        let payload = json!({"format": 1, "seq": 3, "revoked": [1], "packages": [
            {"id": 1, "file": "xxtplus-rules-1.json", "sha256": sha256_hex(pack), "size": pack.len(), "app_min": "1.0.0", "app_max": "1.0.9"},
            {"id": 2, "file": "xxtplus-rules-2.json", "sha256": sha256_hex(pack), "size": pack.len(), "app_min": "1.0.0", "app_max": "1.0.9"},
            {"id": 3, "file": "xxtplus-rules-3.json", "sha256": sha256_hex(pack), "size": pack.len(), "app_min": "1.1.0", "app_max": "1.1.0"},
            {"id": 4, "file": "evil.json", "sha256": sha256_hex(pack), "size": pack.len(), "app_min": "1.0.0", "app_max": "1.0.9"}
        ]})
        .to_string();
        let sig = hex::encode(sk.sign(payload.as_bytes()).to_bytes());
        let raw = json!({"payload": payload, "signature": sig}).to_string();
        let m = read_manifest(raw.as_bytes(), Some(&pk)).expect("signed");
        assert!(read_manifest(raw.as_bytes(), None).is_none(), "other key");
        let tampered = raw.replace("\\\"seq\\\":3", "\\\"seq\\\":9");
        assert!(read_manifest(tampered.as_bytes(), Some(&pk)).is_none());
        let c = candidates(&m, "1.0.6", &[]);
        assert_eq!(c.iter().map(|p| p["id"].as_i64().unwrap()).collect::<Vec<_>>(), vec![2]);
        assert!(candidates(&m, "1.0.6", &[2]).is_empty());
        let v = read_pack(pack, &c[0]).unwrap();
        assert_eq!(v["captcha.cooldown"], json!(40));
        assert!(read_pack(b"{}", &c[0]).is_none());
    }

    #[test]
    fn versions_compare() {
        assert!(cmp_version(&parse_version("1.0.6"), &parse_version("v1.0.10")).is_lt());
        assert!(cmp_version(&parse_version("1.0"), &parse_version("1.0.0")).is_eq());
    }

    // ---- the channel, on a local server (the rules are process-wide: one test)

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
                sk: SigningKey::from_bytes(&[9u8; 32]),
                files,
                srv,
            }
        }

        fn pack(&self, id: i64, relogin_every: i64) -> Value {
            let data = json!({"values": {"manual.relogin_every": relogin_every}}).to_string().into_bytes();
            let entry = json!({"id": id, "file": format!("xxtplus-rules-{id}.json"), "sha256": sha256_hex(&data),
                "size": data.len(), "app_min": "0.0.1", "app_max": "99.0.0"});
            self.files.lock().insert(format!("xxtplus-rules-{id}.json"), data);
            entry
        }

        fn publish(&self, seq: i64, packages: Vec<Value>, revoked: &[i64]) {
            let payload = json!({"format": 1, "seq": seq, "revoked": revoked, "packages": packages}).to_string();
            let sig = hex::encode(self.sk.sign(payload.as_bytes()).to_bytes());
            let raw = json!({"payload": payload, "signature": sig}).to_string().into_bytes();
            self.files.lock().insert(MANIFEST.into(), raw);
        }
    }

    struct Env(Vec<&'static str>);

    impl Drop for Env {
        fn drop(&mut self) {
            for k in &self.0 {
                std::env::remove_var(k);
            }
            *TEST_KEY.write() = None;
            reset_for_tests();
        }
    }

    fn relogin_every() -> i64 {
        value("manual.relogin_every").as_i64().unwrap_or(0)
    }

    #[test]
    fn channel_verify_cache_rollback_revoke_and_fallback() {
        let _g = crate::testsrv::lock();
        let ch = Channel::new();
        let _env = Env(vec!["XXTPLUS_HOTFIX_URL", "XXTPLUS_HOTFIX"]);
        std::env::set_var("XXTPLUS_HOTFIX_URL", &ch.srv.origin);
        *TEST_KEY.write() = Some(ch.sk.verifying_key().to_bytes());
        let data = tempfile::tempdir().unwrap();
        let dir = data.path();
        let p1 = ch.pack(1, 601);
        let p2 = ch.pack(2, 602);
        ch.publish(2, vec![p1.clone(), p2.clone()], &[]);

        // the newest pack for this version is used and kept on disk
        activate(dir, None, true, false);
        assert_eq!((active_id(), relogin_every()), (2, 602));
        assert!(dir.join("rules").join("xxtplus-rules-2.json").is_file());
        assert!(describe().unwrap().contains("更新 #2"));

        // offline: the saved manifest is checked again and still used
        ch.files.lock().clear();
        activate(dir, None, true, false);
        assert_eq!(active_id(), 2, "offline cache");

        // an older manifest (seq going back) is ignored
        ch.pack(1, 601);
        ch.publish(1, vec![p1.clone()], &[]);
        activate(dir, None, true, false);
        assert_eq!(active_id(), 2, "seq does not go back");

        // a manifest signed with another key is ignored
        let other = Channel {
            sk: SigningKey::from_bytes(&[3u8; 32]),
            files: ch.files.clone(),
            srv: crate::testsrv::Server::start(|_| crate::testsrv::Reply::new(404, "")),
        };
        other.publish(9, vec![], &[2]);
        activate(dir, None, true, false);
        assert_eq!(active_id(), 2, "unsigned revoke refused");

        // revoked: the next newest is used; a pack whose bytes do not match is skipped
        ch.pack(1, 601);
        let p2b = ch.pack(2, 602);
        ch.publish(3, vec![p1.clone(), p2b.clone()], &[2]);
        activate(dir, None, true, false);
        assert_eq!((active_id(), relogin_every()), (1, 601));
        let p3 = ch.pack(3, 603);
        ch.files.lock().insert(
            "xxtplus-rules-3.json".into(),
            b"{\"values\":{\"manual.relogin_every\":666}}".to_vec(),
        );
        ch.publish(4, vec![p1.clone(), p3], &[2]);
        activate(dir, None, true, false);
        assert_eq!((active_id(), relogin_every()), (1, 601), "hash mismatch skipped");

        // a task start counts; reaching the course list clears it; 识别课程 does not count
        ch.publish(5, vec![p1.clone()], &[]);
        activate(dir, None, true, true);
        mark_healthy();
        for _ in 0..5 {
            activate(dir, None, true, false);
        }
        assert_eq!(active_id(), 1, "list-courses runs never make a pack bad");
        activate(dir, None, true, true);
        activate(dir, None, true, true);
        not_its_fault(); // a wrong password is not the pack's fault
        activate(dir, None, true, true);
        activate(dir, None, true, true);
        assert_eq!(active_id(), 1, "three unconfirmed starts so far");
        activate(dir, None, true, true);
        assert_eq!(
            (active_id(), relogin_every()),
            (0, 600),
            "the start after 3 without the course list: bad"
        );
        assert!(last_fallback().contains("#1"), "{}", last_fallback());
        assert!(describe().unwrap().contains("已停用"));
        // the bad one stays bad even when published again; its file stays on disk
        activate(dir, None, true, true);
        assert_eq!(active_id(), 0);
        assert!(dir.join("rules").join("xxtplus-rules-1.json").is_file());

        // the switch and XXTPLUS_HOTFIX=off
        let fresh = tempfile::tempdir().unwrap();
        ch.publish(6, vec![ch.pack(7, 607)], &[]);
        activate(fresh.path(), Some(&Ini::parse("[common]\nhot_update = false\n")), true, true);
        assert_eq!(active_id(), 0);
        std::env::set_var("XXTPLUS_HOTFIX", "off");
        activate(fresh.path(), None, true, true);
        assert_eq!(active_id(), 0);
        std::env::remove_var("XXTPLUS_HOTFIX");
        activate(fresh.path(), None, true, true);
        assert_eq!((active_id(), relogin_every()), (7, 607));
    }

    #[test]
    fn channel_address_only_local_or_this_repository() {
        let _g = crate::testsrv::lock();
        let _env = Env(vec!["XXTPLUS_HOTFIX_URL"]);
        let default = format!("{}hotfix-channel/", trusted_prefix());
        for (set, want) in [
            ("http://127.0.0.1:9000/ch", "http://127.0.0.1:9000/ch/".to_string()),
            ("https://evil.example/ch", default.clone()),
            ("http://localhost:9000", default.clone()),
            (
                &*format!("{}other-tag", trusted_prefix()),
                format!("{}other-tag/", trusted_prefix()),
            ),
        ] {
            std::env::set_var("XXTPLUS_HOTFIX_URL", set);
            assert_eq!(channel_url(), want, "{set}");
        }
    }
}
