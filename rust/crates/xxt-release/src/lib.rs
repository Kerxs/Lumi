//! Build, sign and revoke the rules packs (`xxt_core::rules`) and hot fixes (`xxt_core::hotpatch`).
//! Developer only, never shipped. `cargo run -p xxt-release -- <rules|hotfix> …` (see main.rs).
//!
//! Both are published on the Release `hotfix-channel` of this repository and signed with the same
//! Ed25519 key: `%USERPROFILE%\.xxtplus\hotfix.key` (override: `XXTPLUS_HOTFIX_KEY`), never in the
//! repository; the public key is `rules::PUBLIC_KEY`. Without the private key nothing can be signed
//! until an app release ships a new public key, so back it up.
//!
//! The apps remember the last `seq` they saw and refuse a lower one, so a new manifest always
//! continues from the current one: the channel's, else the last one built here (`.build/…`), else
//! (rules packs only) the older channel's, whose seq the apps of old installs carry over.
//!
//! What is signed is the manifest as JSON with sorted keys, no spaces and non-ASCII kept as is;
//! the same bytes the earlier Python tool signed (Ed25519 signatures are deterministic, so the same
//! manifest gives the same signature).

use ed25519_dalek::{Signer, SigningKey};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use xxt_core::{hotpatch, rules};

pub type Res<T> = std::result::Result<T, String>;

pub mod notes;

pub const TAG: &str = "hotfix-channel";
pub const LEGACY_REPO: &str = "Kerxs/XueXiTong-Plus";
pub const PACK_PREFIX: &str = "xxtplus-rules-";
/// The hot fix programs: the platform folders of the "Hotfix build" artifact (hotpatch::program_name).
pub const PLATFORMS: [&str; 6] = [
    "windows-x86_64",
    "linux-x86_64",
    "macos-aarch64",
    "macos-x86_64",
    "android-arm64-v8a",
    "android-x86_64",
];
/// The size limit the apps apply to a hot fix program (hotpatch::MAX_FILE in a release build).
pub const MAX_FILE: usize = 32 << 20;
/// Changes a hot fix cannot carry: what is not in the task program, or what the installed app
/// talks to. Those need a new release.
pub const MAJOR: [&str; 12] = [
    "rust/crates/xxt-desktop/",
    "rust/crates/xxt-setup/",
    "rust/crates/xxt-winsetup/",
    "rust/crates/xxt-uninstall/",
    "rust/crates/xxt-preview/",
    "rust/crates/xxt-android/src/jni_exports.rs",
    "rust/crates/xxt-core/src/protocol.rs",
    "rust/crates/xxt-core/src/hotpatch.rs",
    "rust/Cargo.toml",
    "android/",
    "config_template.ini",
    "packaging/linux/",
];

pub fn channel() -> String {
    format!("https://github.com/{}/releases/download/{TAG}/", rules::REPO)
}

pub fn legacy_channel() -> String {
    format!("https://github.com/{LEGACY_REPO}/releases/download/{TAG}/")
}

/// The repository root (this crate is rust/crates/xxt-release).
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// The checkout to work on: the one the current folder is in (a hot fix branch is made from a
/// version tag, older than this tool: run the tool built from main inside that checkout), else
/// this tool's own. Its version, built-in rules, git history and `.build/` are used.
pub fn work_root() -> PathBuf {
    let mut dir = std::env::current_dir().ok();
    while let Some(d) = dir {
        if d.join("rust/crates/xxt-core/resource/rules.json").is_file() && d.join(".git").exists() {
            return d;
        }
        dir = d.parent().map(Path::to_path_buf);
    }
    repo_root()
}

/// `[workspace.package] version` of rust/Cargo.toml.
pub fn app_version(root: &Path) -> Res<String> {
    let text = std::fs::read_to_string(root.join("rust/Cargo.toml")).map_err(|e| format!("读不到 rust/Cargo.toml：{e}"))?;
    let mut in_package = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            in_package = t == "[workspace.package]";
        } else if in_package {
            if let Some(v) = t.strip_prefix("version").map(str::trim_start).and_then(|r| r.strip_prefix('=')) {
                return Ok(v.trim().trim_matches('"').to_string());
            }
        }
    }
    Err("rust/Cargo.toml 里没有 [workspace.package] version".into())
}

// ------------------------------------------------------------------ JSON

/// `v` with every object's keys sorted (the build has serde_json's preserve_order).
fn sorted(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            Value::Object(keys.into_iter().map(|k| (k.clone(), sorted(&m[k]))).collect())
        }
        Value::Array(a) => Value::Array(a.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

/// Sorted keys, no spaces, non-ASCII as is: what is signed.
pub fn canonical(v: &Value) -> String {
    serde_json::to_string(&sorted(v)).unwrap_or_default()
}

/// Indented by one space (like the files the earlier tool wrote).
pub fn pretty(v: &Value) -> String {
    use serde::Serialize;
    let mut out = Vec::new();
    let mut ser = serde_json::Serializer::with_formatter(&mut out, serde_json::ser::PrettyFormatter::with_indent(b" "));
    let _ = v.serialize(&mut ser);
    String::from_utf8(out).unwrap_or_default()
}

// ------------------------------------------------------------------ key and signatures

pub struct Key {
    signing: SigningKey,
    /// What the apps check signatures against (`rules::PUBLIC_KEY`; another one in tests).
    pub public: [u8; 32],
}

impl Key {
    /// `secret` must belong to `public`: the apps would refuse anything else it signs.
    pub fn new(secret: [u8; 32], public: [u8; 32]) -> Res<Key> {
        let signing = SigningKey::from_bytes(&secret);
        if signing.verifying_key().to_bytes() != public {
            return Err("私钥和 PUBLIC_KEY 不匹配：应用不会接受这个私钥签的包".into());
        }
        Ok(Key { signing, public })
    }

    pub fn public_of(secret: [u8; 32]) -> [u8; 32] {
        SigningKey::from_bytes(&secret).verifying_key().to_bytes()
    }

    /// The channel file for a manifest (`rules::read_manifest` checks it).
    pub fn sign_manifest(&self, manifest: &Value) -> Value {
        let payload = canonical(manifest);
        let signature = self.signing.sign(payload.as_bytes());
        json!({"payload": payload, "signature": hex::encode(signature.to_bytes())})
    }

    pub fn read_manifest(&self, raw: &[u8]) -> Option<Value> {
        rules::read_manifest(raw, Some(&self.public)).map(Value::Object)
    }
}

pub fn key_path() -> PathBuf {
    if let Some(p) = std::env::var_os("XXTPLUS_HOTFIX_KEY").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .unwrap_or_default();
    PathBuf::from(home).join(".xxtplus").join("hotfix.key")
}

pub fn app_public_key() -> [u8; 32] {
    let mut k = [0u8; 32];
    if let Ok(v) = hex::decode(rules::PUBLIC_KEY) {
        if v.len() == 32 {
            k.copy_from_slice(&v);
        }
    }
    k
}

/// The private key, checked against the apps' public key.
pub fn load_key() -> Res<Key> {
    let path = key_path();
    if !path.is_file() {
        return Err(format!("没有私钥 {}：先运行 rules genkey", path.display()));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("读不到私钥 {}：{e}", path.display()))?;
    let bytes = hex::decode(text.trim()).map_err(|_| format!("私钥 {} 不是十六进制", path.display()))?;
    let secret: [u8; 32] = bytes.try_into().map_err(|_| format!("私钥 {} 长度不对", path.display()))?;
    Key::new(secret, app_public_key())
}

/// A new private key at `path` (never overwrites); returns the public key to put in rules.rs.
pub fn genkey(path: &Path) -> Res<String> {
    if path.exists() {
        return Err(format!("{} 已存在，不覆盖", path.display()));
    }
    let secret: [u8; 32] = rand::random();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(path, hex::encode(secret)).map_err(|e| e.to_string())?;
    Ok(hex::encode(Key::public_of(secret)))
}

// ------------------------------------------------------------------ the channel

/// Why a channel file could not be read.
#[derive(Debug)]
pub struct FetchError {
    pub status: Option<u16>,
    pub message: String,
}

impl FetchError {
    pub fn not_found(&self) -> bool {
        self.status == Some(404)
    }
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

pub trait Fetch {
    fn get(&self, url: &str, limit: usize) -> std::result::Result<Vec<u8>, FetchError>;
}

/// The network (xxt_core's client: Mozilla and system root certificates).
pub struct Net;

impl Fetch for Net {
    fn get(&self, url: &str, limit: usize) -> std::result::Result<Vec<u8>, FetchError> {
        let client = xxt_core::http::Client::plain(None, true);
        let req = xxt_core::http::Request::get(url)
            .header("User-Agent", "lumi-rules")
            .timeout_all(15.0)
            .no_retry();
        let r = client.send(req).map_err(|e| FetchError {
            status: None,
            message: format!("{e:?}"),
        })?;
        if r.status != 200 {
            return Err(FetchError {
                status: Some(r.status),
                message: format!("HTTP {}", r.status),
            });
        }
        if r.body.len() > limit {
            return Err(FetchError {
                status: None,
                message: "too large".into(),
            });
        }
        Ok(r.body)
    }
}

/// Where the manifests are written and read from.
pub struct Ctx<'a> {
    pub root: PathBuf,
    pub out: PathBuf,
    pub key: &'a Key,
    pub fetch: &'a dyn Fetch,
    /// What `build` / `revoke` print (the tests read it).
    pub log: std::cell::RefCell<Vec<String>>,
}

impl<'a> Ctx<'a> {
    pub fn new(root: PathBuf, out: PathBuf, key: &'a Key, fetch: &'a dyn Fetch) -> Self {
        Ctx {
            root,
            out,
            key,
            fetch,
            log: Default::default(),
        }
    }

    fn say(&self, line: impl Into<String>) {
        let line = line.into();
        println!("{line}");
        self.log.borrow_mut().push(line);
    }

    /// Write the signed manifest to `out/name` and read it back.
    fn write(&self, name: &str, manifest: &Value) -> Res<()> {
        std::fs::create_dir_all(&self.out).map_err(|e| e.to_string())?;
        let path = self.out.join(name);
        std::fs::write(&path, pretty(&self.key.sign_manifest(manifest))).map_err(|e| e.to_string())?;
        let back = std::fs::read(&path).ok().and_then(|raw| self.key.read_manifest(&raw));
        if back.as_ref().map(canonical) != Some(canonical(manifest)) {
            return Err(format!("写出的 {name} 验签不通过"));
        }
        Ok(())
    }

    /// The last manifest built here, if any (a bad signature is an error).
    fn local(&self, name: &str, what: &str) -> Res<Option<Value>> {
        let path = self.out.join(name);
        if !path.is_file() {
            return Ok(None);
        }
        let raw = std::fs::read(&path).map_err(|e| e.to_string())?;
        match self.key.read_manifest(&raw) {
            Some(m) => {
                self.say("改用本机上次的清单");
                Ok(Some(m))
            }
            None => Err(format!("本机上次的{what}验签失败，拒绝在它上面继续")),
        }
    }
}

fn as_list(m: &Value, key: &str) -> Vec<Value> {
    m.get(key).and_then(Value::as_array).cloned().unwrap_or_default()
}

fn seq(m: &Value) -> i64 {
    m.get("seq").and_then(Value::as_i64).unwrap_or(0)
}

fn bump(m: &mut Value) {
    let s = seq(m) + 1;
    m["seq"] = json!(s);
}

/// Keys the apps would ignore: not in the built-in rules, or another JSON type.
pub fn check_values(root: &Path, values: &Map<String, Value>) -> Res<Vec<String>> {
    let path = root.join("rust/crates/xxt-core/resource/rules.json");
    let defaults: Map<String, Value> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or_else(|| format!("读不到 {}", path.display()))?;
    fn kind(v: &Value) -> &'static str {
        match v {
            Value::Null => "null",
            Value::Bool(_) => "bool",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Array(_) => "list",
            Value::Object(_) => "dict",
        }
    }
    Ok(values
        .iter()
        .filter(|(k, v)| defaults.get(*k).is_none_or(|d| kind(d) != kind(v)))
        .map(|(k, _)| k.clone())
        .collect())
}

/// `{"values": {...}}` from a pack file, refused when the apps would ignore any key.
pub fn read_values(root: &Path, pack: &Path, required: bool) -> Res<Map<String, Value>> {
    let text = std::fs::read_to_string(pack).map_err(|e| format!("读不到 {}：{e}", pack.display()))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{} 不是 JSON：{e}", pack.display()))?;
    let values = v.get("values").and_then(Value::as_object).cloned().unwrap_or_default();
    if required && values.is_empty() {
        return Err("规则包要写成 {\"values\": {...}}".into());
    }
    let ignored = check_values(root, &values)?;
    if !ignored.is_empty() {
        return Err(format!("这些键应用不会用（内置规则里没有，或类型不同）：{}", ignored.join("、")));
    }
    Ok(values)
}

// ------------------------------------------------------------------ rules packs

pub mod rules_pack {
    use super::*;

    /// A fresh manifest that keeps counting where `old` stopped: its seq, and every old id as
    /// revoked (those packs are not for this app, and new ids never reuse them).
    pub fn carried_over(old: &Value) -> Value {
        let mut ids: Vec<i64> = as_list(old, "packages")
            .iter()
            .filter_map(|p| p.get("id").and_then(Value::as_i64))
            .chain(as_list(old, "revoked").iter().filter_map(Value::as_i64))
            .collect();
        ids.sort();
        ids.dedup();
        json!({"format": rules::FORMAT, "seq": seq(old), "packages": [], "revoked": ids})
    }

    fn fetch_signed(cx: &Ctx, url: &str) -> Res<std::result::Result<Value, FetchError>> {
        match cx.fetch.get(url, rules::MAX_PACK) {
            Ok(raw) => cx
                .key
                .read_manifest(&raw)
                .map(Ok)
                .ok_or_else(|| format!("{url} 验签失败，拒绝在它上面继续")),
            Err(e) => Ok(Err(e)),
        }
    }

    /// The channel's manifest, else the last one built here, else the older channel's carried
    /// over, else a new one.
    pub fn current(cx: &Ctx) -> Res<Value> {
        match fetch_signed(cx, &format!("{}{}", channel(), rules::MANIFEST))? {
            Ok(m) => return Ok(m),
            Err(e) => cx.say(format!("读不到渠道上的规则清单（{e}）")),
        }
        if let Some(m) = cx.local(rules::MANIFEST, "规则清单")? {
            return Ok(m);
        }
        match fetch_signed(cx, &format!("{}{}", legacy_channel(), rules::MANIFEST))? {
            Ok(old) => {
                cx.say(format!("渠道还没有清单：接着旧渠道编号（seq {}）", seq(&old)));
                return Ok(carried_over(&old));
            }
            Err(e) if !e.not_found() => {
                return Err(format!("读不到旧渠道的规则清单（{e}）：联网后再试，否则编号可能比应用记住的小"));
            }
            Err(_) => cx.say("旧渠道也没有规则清单：从头开始"),
        }
        Ok(json!({"format": rules::FORMAT, "seq": 0, "packages": [], "revoked": []}))
    }

    pub fn build(cx: &Ctx, pack: &Path, app: &str, app_min: &str, note: &str) -> Res<i64> {
        let values = read_values(&cx.root, pack, true)?;
        let data = pretty(&sorted(&json!({"values": values}))).into_bytes();
        if data.len() > rules::MAX_PACK {
            return Err("规则包超过上限".into());
        }
        let mut manifest = current(cx)?;
        let id = as_list(&manifest, "packages")
            .iter()
            .filter_map(|p| p.get("id").and_then(Value::as_i64))
            .chain(as_list(&manifest, "revoked").iter().filter_map(Value::as_i64))
            .max()
            .unwrap_or(0)
            + 1;
        let app_min = if app_min.is_empty() { app } else { app_min };
        let file = format!("{PACK_PREFIX}{id}.json");
        let pkg = json!({"id": id, "app_min": app_min, "app_max": app, "file": file, "size": data.len(),
                         "sha256": rules::sha256_hex(&data), "note": note});
        let mut packages = as_list(&manifest, "packages");
        packages.push(pkg);
        manifest["packages"] = Value::Array(packages);
        bump(&mut manifest);
        std::fs::create_dir_all(&cx.out).map_err(|e| e.to_string())?;
        std::fs::write(cx.out.join(&file), &data).map_err(|e| e.to_string())?;
        cx.write(rules::MANIFEST, &manifest)?;
        cx.say(format!(
            "规则包 #{id}：{} 项，适用 {app_min} – {app}；输出：{}",
            values.len(),
            cx.out.display()
        ));
        Ok(id)
    }

    pub fn revoke(cx: &Ctx, id: i64) -> Res<()> {
        let mut manifest = current(cx)?;
        let packages = as_list(&manifest, "packages");
        let kept: Vec<Value> = packages
            .iter()
            .filter(|p| p.get("id").and_then(Value::as_i64) != Some(id))
            .cloned()
            .collect();
        if kept.len() == packages.len() {
            return Err(format!("规则清单里没有 #{id}"));
        }
        let mut revoked: Vec<i64> = as_list(&manifest, "revoked").iter().filter_map(Value::as_i64).collect();
        revoked.push(id);
        revoked.sort();
        revoked.dedup();
        manifest["packages"] = Value::Array(kept);
        manifest["revoked"] = json!(revoked);
        bump(&mut manifest);
        cx.write(rules::MANIFEST, &manifest)?;
        cx.say(format!(
            "已撤回规则包 #{id}（seq {}）；上传新的 {} 后生效",
            seq(&manifest),
            rules::MANIFEST
        ));
        Ok(())
    }

    /// The upload commands (uploading is a separate, deliberate step).
    pub fn publish(out: &Path, key: &Key) -> Res<Vec<String>> {
        let manifest = std::fs::read(out.join(rules::MANIFEST))
            .ok()
            .and_then(|raw| key.read_manifest(&raw))
            .ok_or("没有签好的规则清单：先 build 或 revoke")?;
        let mut files = vec![out.join(rules::MANIFEST)];
        files.extend(
            as_list(&manifest, "packages")
                .iter()
                .filter_map(|p| p.get("file").and_then(Value::as_str))
                .map(|f| out.join(f))
                .filter(|p| p.is_file()),
        );
        Ok(vec![
            format!(
                "# 第一次先建渠道：gh release create {TAG} -R {} --prerelease --title \"任务规则渠道\" --notes \"应用自动下载的任务规则\"",
                rules::REPO
            ),
            "# 上传（覆盖同名文件）：".into(),
            format!("gh release upload {TAG} -R {} --clobber {}", rules::REPO, quoted(&files)),
        ])
    }
}

fn quoted(files: &[PathBuf]) -> String {
    files.iter().map(|f| format!("\"{}\"", f.display())).collect::<Vec<_>>().join(" ")
}

// ------------------------------------------------------------------ hot fixes

pub mod hotfix {
    use super::*;

    pub fn major_changes(changed: &[String]) -> Vec<String> {
        changed
            .iter()
            .filter(|p| {
                let p = p.replace('\\', "/");
                MAJOR.iter().any(|m| p.starts_with(m))
            })
            .cloned()
            .collect()
    }

    /// `name` from the directories in PATH only (never the current or the program's folder).
    fn find_in_path(name: &str) -> Res<PathBuf> {
        let exe = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
        std::env::var_os("PATH")
            .and_then(|p| {
                std::env::split_paths(&p)
                    .map(|d| d.join(&exe))
                    .find(|f| f.is_absolute() && f.is_file())
            })
            .ok_or_else(|| format!("PATH 里找不到 {exe}"))
    }

    /// Files changed on this branch since `base` (the version's tag, or `--base`).
    pub fn changed_since(root: &Path, base: &str) -> Res<Vec<String>> {
        let out = std::process::Command::new(find_in_path("git")?)
            .args(["diff", "--name-only", &format!("{base}...HEAD")])
            .current_dir(root)
            .output()
            .map_err(|e| format!("运行 git 失败：{e}"))?;
        if !out.status.success() {
            return Err(format!(
                "git diff {base}...HEAD 失败：{}（热更新要从这个版本的 tag 开出的分支构建；本地同名的 tag 不是这个版本的提交时，用 --base <提交> 指定）",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(str::to_string)
            .collect())
    }

    /// The channel's manifest, else the last one built here, else a new one.
    pub fn current(cx: &Ctx) -> Res<Value> {
        let url = format!("{}{}", channel(), hotpatch::MANIFEST);
        match cx.fetch.get(&url, 512 * 1024) {
            Ok(raw) => {
                return cx
                    .key
                    .read_manifest(&raw)
                    .ok_or_else(|| "渠道上的热更新清单验签失败，拒绝在它上面继续".to_string())
            }
            Err(e) => {
                if !e.not_found() && !cx.out.join(hotpatch::MANIFEST).is_file() {
                    return Err(format!("读不到渠道上的热更新清单（{e}）：联网后再试，否则编号可能比应用记住的小"));
                }
                cx.say(format!("读不到渠道上的热更新清单（{e}）"));
            }
        }
        if let Some(m) = cx.local(hotpatch::MANIFEST, "热更新清单")? {
            return Ok(m);
        }
        Ok(json!({"format": rules::FORMAT, "seq": 0, "hotfixes": [], "revoked": []}))
    }

    /// The next number for `app`: numbers count per version and a revoked one is never reused.
    pub fn next_number(manifest: &Value, app: &str) -> i64 {
        let used = as_list(manifest, "hotfixes")
            .iter()
            .filter(|h| h.get("app").and_then(Value::as_str) == Some(app))
            .filter_map(|h| h.get("n").and_then(Value::as_i64))
            .chain(as_list(manifest, "revoked").iter().filter_map(|r| {
                let r = r.as_array()?;
                (r.first()?.as_str()? == app).then(|| r.get(1)?.as_i64())?
            }))
            .max();
        used.unwrap_or(0) + 1
    }

    /// Copy each platform's program to `out` under its channel name; the manifest's `files`.
    pub fn collect(out: &Path, artifacts: &Path, app: &str, n: i64) -> Res<Map<String, Value>> {
        let mut files = Map::new();
        for platform in PLATFORMS {
            let program = hotpatch::program_name(platform);
            let src = artifacts.join(platform).join(program);
            if !src.is_file() {
                continue;
            }
            let built = std::fs::read_to_string(artifacts.join(platform).join("version.txt"))
                .map(|t| t.trim().to_string())
                .unwrap_or_default();
            if built != app {
                let built = if built.is_empty() { "未知版本".to_string() } else { built };
                return Err(format!("{platform} 的程序是 {built} 构建的，不是 {app}"));
            }
            let data = std::fs::read(&src).map_err(|e| e.to_string())?;
            if data.is_empty() || data.len() > MAX_FILE {
                return Err(format!("{platform} 的程序大小不对（{} 字节）", data.len()));
            }
            let suffix = Path::new(program)
                .extension()
                .map(|e| format!(".{}", e.to_string_lossy()))
                .unwrap_or_default();
            let name = format!("lumi-hotfix-{app}-{n}-{platform}{suffix}");
            std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
            std::fs::write(out.join(&name), &data).map_err(|e| e.to_string())?;
            files.insert(
                platform.to_string(),
                json!({"file": name, "size": data.len(), "sha256": rules::sha256_hex(&data)}),
            );
        }
        Ok(files)
    }

    pub struct Build<'p> {
        pub app: &'p str,
        pub artifacts: Option<&'p Path>,
        pub rules: Option<&'p Path>,
        pub note: &'p str,
        /// What the branch is compared with for MAJOR changes (default: the tag `v<app>`).
        pub base: Option<&'p str>,
    }

    /// `changed` gives the files changed since a base (git in real use).
    pub fn build(cx: &Ctx, b: &Build, changed: &dyn Fn(&str) -> Res<Vec<String>>) -> Res<i64> {
        let note = b.note.trim();
        if note.is_empty() {
            return Err("--note 要写更新内容（公告里显示）；不重要的更新写“解决了一些已知问题。”".into());
        }
        let values = match b.rules {
            Some(p) => read_values(&cx.root, p, false)?,
            None => Map::new(),
        };
        if b.artifacts.is_some() {
            let base = b.base.map(str::to_string).unwrap_or_else(|| format!("v{}", b.app));
            let major = major_changes(&changed(&base)?);
            if !major.is_empty() {
                return Err(format!("这些改动不能热更新，要发新版：\n  {}", major.join("\n  ")));
            }
        }
        let mut manifest = current(cx)?;
        let n = next_number(&manifest, b.app);
        let files = match b.artifacts {
            Some(a) => {
                let files = collect(&cx.out, a, b.app, n)?;
                if files.is_empty() {
                    return Err(format!("{} 里没有任何平台的程序", a.display()));
                }
                files
            }
            None => Map::new(),
        };
        if files.is_empty() && values.is_empty() {
            return Err("没有程序也没有规则值：没有可发的内容".into());
        }
        let mut entry = json!({"app": b.app, "n": n, "note": note});
        let platforms: Vec<String> = files.keys().cloned().collect();
        if !files.is_empty() {
            entry["files"] = Value::Object(files);
        }
        if !values.is_empty() {
            entry["rules"] = Value::Object(values);
        }
        let mut list = as_list(&manifest, "hotfixes");
        list.push(entry);
        manifest["hotfixes"] = Value::Array(list);
        bump(&mut manifest);
        cx.write(hotpatch::MANIFEST, &manifest)?;
        let what = if platforms.is_empty() {
            "只改规则值".to_string()
        } else {
            platforms.join("、")
        };
        cx.say(format!("{}：{what}；输出：{}", hotpatch::label(b.app, n), cx.out.display()));
        Ok(n)
    }

    pub fn revoke(cx: &Ctx, app: &str, n: i64) -> Res<()> {
        let mut manifest = current(cx)?;
        let list = as_list(&manifest, "hotfixes");
        let is_it = |h: &Value| h.get("app").and_then(Value::as_str) == Some(app) && h.get("n").and_then(Value::as_i64) == Some(n);
        let kept: Vec<Value> = list.iter().filter(|h| !is_it(h)).cloned().collect();
        if kept.len() == list.len() {
            return Err(format!("清单里没有 {}", hotpatch::label(app, n)));
        }
        let mut revoked: Vec<(String, i64)> = as_list(&manifest, "revoked")
            .iter()
            .filter_map(|r| {
                let r = r.as_array()?;
                Some((r.first()?.as_str()?.to_string(), r.get(1)?.as_i64()?))
            })
            .collect();
        revoked.push((app.to_string(), n));
        revoked.sort();
        revoked.dedup();
        manifest["hotfixes"] = Value::Array(kept);
        manifest["revoked"] = Value::Array(revoked.into_iter().map(|(a, n)| json!([a, n])).collect());
        bump(&mut manifest);
        cx.write(hotpatch::MANIFEST, &manifest)?;
        cx.say(format!(
            "已撤回 {}（seq {}）；上传新的 {} 后生效",
            hotpatch::label(app, n),
            seq(&manifest),
            hotpatch::MANIFEST
        ));
        Ok(())
    }

    /// The upload commands: the programs first, the manifest last (when an app reads the
    /// manifest, the programs are already there).
    pub fn publish(out: &Path, key: &Key) -> Res<Vec<String>> {
        let manifest = std::fs::read(out.join(hotpatch::MANIFEST))
            .ok()
            .and_then(|raw| key.read_manifest(&raw))
            .ok_or("没有签好的热更新清单：先 build 或 revoke")?;
        let mut files: Vec<PathBuf> = as_list(&manifest, "hotfixes")
            .iter()
            .filter_map(|h| h.get("files").and_then(Value::as_object))
            .flat_map(|f| {
                f.values()
                    .filter_map(|v| v.get("file").and_then(Value::as_str))
                    .map(|n| out.join(n))
                    .collect::<Vec<_>>()
            })
            .filter(|p| p.is_file())
            .collect();
        files.push(out.join(hotpatch::MANIFEST));
        Ok(vec![
            "# 先传程序、最后传清单（应用读到清单时程序已经在了）；覆盖同名文件：".into(),
            format!("gh release upload {TAG} -R {} --clobber {}", rules::REPO, quoted(&files)),
        ])
    }
}
