//! 联网更新: the latest GitHub Release → its setup exe → SHA-256 from GitHub's
//! `digest` → start it and quit. Only this project's release downloads are accepted; without a
//! digest nothing is installed. Linux: the `Lumi-Linux-x86_64-*.tar.xz` instead, unpacked and
//! handed to its own `install.sh --update` (replaces the installed files once this app has quit,
//! then starts the new one).

use crate::app::{ui, App, APP_VERSION};
use crate::Ctl;
use serde_json::Value;
use sha2::{Digest, Sha256};
use slint::{ComponentHandle, SharedString};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::Duration;
pub use xxt_core::release::{is_newer, REPO};

const TIMEOUT: u64 = 15;

pub fn trusted_download(url: &str) -> bool {
    url.starts_with(&format!("https://github.com/{REPO}/releases/download/"))
}

/// The release file this system installs from.
#[cfg(windows)]
const ASSET_RULE: &str = r"(?i)^[\w.\-]*setup[\w.\-]*\.exe$";
#[cfg(target_os = "macos")]
const ASSET_RULE: &str = r"(?i)^Lumi-macOS-universal-[\w.\-]*\.dmg$";
#[cfg(not(any(windows, target_os = "macos")))]
const ASSET_RULE: &str = r"(?i)^Lumi-Linux-x86_64-[\w.\-]*\.tar\.xz$";

fn asset_ok(name: &str) -> bool {
    let re = regex::Regex::new(ASSET_RULE).unwrap();
    re.is_match(name)
}

pub fn pick_asset(release: &Value) -> Option<Value> {
    release
        .get("assets")?
        .as_array()?
        .iter()
        .find(|a| a.get("name").and_then(Value::as_str).is_some_and(asset_ok))
        .cloned()
}

fn agent() -> ureq::Agent {
    xxt_core::http::build_agent(&xxt_core::http::ClientOptions {
        verify: true,
        timeout: Some((Duration::from_secs(TIMEOUT), Duration::from_secs(TIMEOUT))),
        ..Default::default()
    })
}

fn describe(e: impl std::fmt::Display) -> String {
    let t = e.to_string();
    if t.contains("404") {
        "还没有发布任何版本".into()
    } else if t.to_lowercase().contains("timed out") || t.contains("connect") || t.contains("dns") {
        "无法连接到 GitHub，请检查网络后重试".into()
    } else {
        t
    }
}

fn fetch_latest() -> Result<Value, String> {
    let mut resp = agent()
        .get(&format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "Lumi-Updater")
        .call()
        .map_err(describe)?;
    if resp.status().as_u16() == 404 {
        return Err("还没有发布任何版本".into());
    }
    if !resp.status().is_success() {
        return Err(format!("GitHub 返回 HTTP {}", resp.status().as_u16()));
    }
    resp.body_mut().read_json::<Value>().map_err(describe)
}

static ASSET: parking_lot::Mutex<Option<Value>> = parking_lot::Mutex::new(None);
/// 调试工具 假应用更新: the offered version is made up; 下载 pretends and installs nothing.
static FAKE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static FILE: parking_lot::Mutex<Option<PathBuf>> = parking_lot::Mutex::new(None);

fn set_state(a: &App, state: &str, text: &str) {
    let c = a.w.global::<Ctl>();
    c.set_update_state(SharedString::from(state));
    c.set_update_text(SharedString::from(text));
}

/// Check now (`by_user`: from 检查更新; otherwise silent at start-up).
pub fn check(a: &mut App, by_user: bool) {
    let state = a.w.global::<Ctl>().get_update_state();
    if state == "checking" || state == "downloading" {
        return;
    }
    FAKE.store(false, std::sync::atomic::Ordering::SeqCst);
    set_state(a, "checking", "正在检查更新…");
    std::thread::spawn(move || {
        let result = fetch_latest();
        ui(move |a| match result {
            Err(e) => set_state(a, if by_user { "error" } else { "idle" }, if by_user { &e } else { "" }),
            Ok(release) => {
                let tag = release
                    .get("tag_name")
                    .or_else(|| release.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim_start_matches(['v', 'V'])
                    .to_string();
                let notes = xxt_core::release::news(release.get("body").and_then(Value::as_str).unwrap_or(""));
                let asset = pick_asset(&release);
                if !is_newer(&tag, APP_VERSION) {
                    set_state(
                        a,
                        if by_user { "latest" } else { "idle" },
                        if by_user { "已经是最新版本" } else { "" },
                    );
                    return;
                }
                if asset.is_none() {
                    set_state(
                        a,
                        if by_user { "error" } else { "idle" },
                        &format!("新版本 {tag} 没有可下载的安装程序"),
                    );
                    return;
                }
                *ASSET.lock() = asset;
                let c = a.w.global::<Ctl>();
                c.set_update_version(SharedString::from(tag.as_str()));
                c.set_update_notes(SharedString::from(notes.as_str()));
                set_state(a, "available", &format!("发现新版本 {tag}"));
                c.set_update_open(true);
            }
        });
    });
}

/// At start-up: installed builds only (XXTPLUS_UPDATE_CHECK=1 forces it), when 自动检查更新 is on.
pub fn check_on_startup(a: &mut App) {
    let forced = std::env::var("XXTPLUS_UPDATE_CHECK").as_deref() == Ok("1");
    if (crate::installed() && a.w.global::<Ctl>().get_update_auto()) || forced {
        slint::Timer::single_shot(Duration::from_secs(4), || crate::app::with_app(|a| check(a, false)));
    }
}

/// Before anything is downloaded: our own release address, a setup file name without folders,
/// and a SHA-256 to check against. Returns the expected hex digest.
fn download_allowed<'a>(url: &str, name: &str, digest: &'a str) -> Result<&'a str, String> {
    if !trusted_download(url) || !asset_ok(name) || name.contains(['/', '\\']) {
        return Err("更新地址不是本项目的发布下载地址，已取消".into());
    }
    digest
        .strip_prefix("sha256:")
        .filter(|d| d.len() == 64)
        .ok_or_else(|| "发布信息里没有校验值，不自动安装。请到发布页手动下载".to_string())
}

/// Write `reader` to `dir/name` through a `.part` file, checking the size (when known) and the
/// SHA-256; nothing is left behind when either is wrong.
fn save_verified(
    mut reader: impl Read,
    dir: &std::path::Path,
    name: &str,
    size: u64,
    want: &str,
    progress: impl Fn(f32),
) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(describe)?;
    let target = dir.join(name);
    let partial = target.with_extension("part");
    let mut run = || -> Result<(), String> {
        let mut out = std::fs::File::create(&partial).map_err(describe)?;
        let mut sha = Sha256::new();
        let mut got = 0u64;
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = reader.read(&mut buf).map_err(describe)?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).map_err(describe)?;
            sha.update(&buf[..n]);
            got += n as u64;
            if size > 0 {
                progress((got as f32 / size as f32).min(1.0));
            }
        }
        if size > 0 && got != size {
            return Err(format!("下载不完整（{got} / {size} 字节）"));
        }
        if hex::encode(sha.finalize()) != want.to_lowercase() {
            return Err("文件校验失败（SHA-256 不一致），已丢弃下载".into());
        }
        drop(out);
        std::fs::rename(&partial, &target).map_err(describe)
    };
    match run() {
        Ok(()) => Ok(target),
        Err(e) => {
            let _ = std::fs::remove_file(&partial);
            Err(e)
        }
    }
}

fn download(url: &str, name: &str, size: u64, digest: &str, progress: impl Fn(f32)) -> Result<PathBuf, String> {
    let want = download_allowed(url, name, digest)?;
    let resp = agent()
        .get(url)
        .header("Accept", "application/octet-stream")
        .header("User-Agent", "Lumi-Updater")
        .config()
        .timeout_recv_body(Some(Duration::from_secs(600)))
        .build()
        .call()
        .map_err(describe)?;
    if !resp.status().is_success() {
        return Err(format!("下载失败（HTTP {}）", resp.status().as_u16()));
    }
    let total = if size > 0 {
        size
    } else {
        resp.headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    };
    let mut body = resp.into_body();
    let dir = std::env::temp_dir().join("xxtplus-update");
    save_verified(body.as_reader(), &dir, name, total, want, progress)
}

/// Hand the downloaded file over and quit: Windows runs the setup program; Linux unpacks the
/// archive next to it and starts its install.sh, which waits for this process to end; macOS opens the
/// disk image, the user drags Lumi over the old one.
fn launch(file: &std::path::Path) -> Result<(), String> {
    #[cfg(any(windows, target_os = "macos"))]
    {
        crate::winsys::open_path(file);
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        let script = unpack(file)?;
        std::process::Command::new("sh") // Linux: PATH only
            .arg(&script)
            .args(["--update", "--wait-pid", &std::process::id().to_string()])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("无法启动更新: {e}"))
    }
}

/// Unpack the archive into a fresh folder beside it; returns the install.sh inside.
#[cfg(target_os = "linux")]
fn unpack(file: &std::path::Path) -> Result<PathBuf, String> {
    let dir = file.with_extension("").with_extension("unpacked");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(describe)?;
    let ok = std::process::Command::new("tar") // Linux: PATH only
        .arg("-xJf")
        .arg(file)
        .arg("-C")
        .arg(&dir)
        .arg("--no-same-owner")
        .status()
        .is_ok_and(|s| s.success());
    if !ok {
        return Err("更新包解压失败".into());
    }
    find_install_script(&dir).ok_or_else(|| "更新包里没有 install.sh".into())
}

/// `install.sh` at the top of the archive or in its single top folder.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn find_install_script(dir: &std::path::Path) -> Option<PathBuf> {
    let direct = dir.join("install.sh");
    if direct.is_file() {
        return Some(direct);
    }
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path().join("install.sh"))
        .find(|p| p.is_file())
}

/// 下载并安装: download (if not yet), then start the setup program and quit.
/// 调试工具: offer a made-up 9.9.9 (debug builds only).
pub fn fake(a: &mut App) {
    if !xxt_core::debugtools::available() {
        return;
    }
    FAKE.store(true, std::sync::atomic::Ordering::SeqCst);
    *FILE.lock() = None;
    let c = a.w.global::<Ctl>();
    c.set_update_version(SharedString::from("9.9.9"));
    c.set_update_notes(SharedString::from(
        "调试工具的假更新：点下载只会假装下载，不会安装任何东西。\n\n- 新增：一项很长很长的新功能说明，用来看换行和滚动\n- 改进：另一项\n- 修复：解决了一些已知问题。",
    ));
    set_state(a, "available", "发现新版本 9.9.9（调试）");
    c.set_update_open(true);
}

fn fake_download(a: &mut App) {
    if a.w.global::<Ctl>().get_update_state() == "downloading" {
        return;
    }
    a.w.global::<Ctl>().set_update_progress(0.0);
    set_state(a, "downloading", "正在下载…");
    std::thread::spawn(|| {
        for i in 1..=40 {
            std::thread::sleep(Duration::from_millis(75));
            let p = i as f32 / 40.0;
            ui(move |a| a.w.global::<Ctl>().set_update_progress(p));
        }
        ui(|a| set_state(a, "ready", "调试：假更新下载完成，不会安装"));
    });
}

pub fn install(a: &mut App) {
    if FAKE.load(std::sync::atomic::Ordering::SeqCst) {
        fake_download(a);
        return;
    }
    if let Some(file) = FILE.lock().clone().filter(|f| f.exists()) {
        match launch(&file) {
            Ok(()) => crate::quit(a),
            Err(e) => set_state(a, "error", &e),
        }
        return;
    }
    let Some(asset) = ASSET.lock().clone() else { return };
    if a.w.global::<Ctl>().get_update_state() == "downloading" {
        return;
    }
    let s = |k: &str| asset.get(k).map(xxt_core::util::py_str).unwrap_or_default();
    let (url, name, digest) = (s("browser_download_url"), s("name"), s("digest"));
    let size = asset.get("size").and_then(Value::as_u64).unwrap_or(0);
    a.w.global::<Ctl>().set_update_progress(0.0);
    set_state(a, "downloading", "正在下载…");
    std::thread::spawn(move || {
        let last = std::sync::atomic::AtomicU32::new(0);
        let result = download(&url, &name, size, &digest, |p| {
            let pct = (p * 100.0) as u32;
            if last.swap(pct, std::sync::atomic::Ordering::Relaxed) != pct {
                ui(move |a| a.w.global::<Ctl>().set_update_progress(p));
            }
        });
        ui(move |a| match result {
            Ok(path) => {
                *FILE.lock() = Some(path.clone());
                set_state(a, "ready", "下载完成，正在启动安装程序…");
                match launch(&path) {
                    Ok(()) => crate::quit(a),
                    Err(e) => set_state(a, "error", &e),
                }
            }
            Err(e) => set_state(a, "error", &e),
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Linux: the archive of this architecture, never the Windows or Android files.
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_picks_its_disk_image() {
        let r = json!({"assets": [
            {"name": "Lumi-iOS-1.3.0-unsigned.ipa"},
            {"name": "Lumi-Linux-x86_64-1.3.0.tar.xz"},
            {"name": "Lumi-macOS-universal-1.3.0.dmg"}
        ]});
        assert_eq!(pick_asset(&r).unwrap()["name"], "Lumi-macOS-universal-1.3.0.dmg");
        assert!(pick_asset(&json!({"assets": [{"name": "Lumi-Setup-1.3.0.exe"}]})).is_none());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_picks_its_archive() {
        let r = json!({"assets": [
            {"name": "Lumi-Android-1.0.1.apk"},
            {"name": "Lumi-Setup-1.0.1.exe"},
            {"name": "Lumi-Linux-x86_64-1.0.1.tar.xz"}
        ]});
        assert_eq!(pick_asset(&r).unwrap()["name"], "Lumi-Linux-x86_64-1.0.1.tar.xz");
        assert!(pick_asset(&json!({"assets": [{"name": "Lumi-Setup-1.0.1.exe"}]})).is_none());
        let url = "https://github.com/Kerxs/Lumi/releases/download/v1.0.1/Lumi-Linux-x86_64-1.0.1.tar.xz";
        let sha = format!("sha256:{}", "ab".repeat(32));
        assert!(download_allowed(url, "Lumi-Linux-x86_64-1.0.1.tar.xz", &sha).is_ok());
        assert!(download_allowed(url, "../Lumi-Linux-x86_64-1.0.1.tar.xz", &sha).is_err());
        assert!(download_allowed(url, "Lumi-Linux-aarch64-1.0.1.tar.xz", &sha).is_err());
    }

    #[test]
    fn the_install_script_is_found_in_the_archive_folder() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(find_install_script(dir.path()), None);
        let top = dir.path().join("Lumi-Linux-x86_64-1.0.1");
        std::fs::create_dir_all(&top).unwrap();
        std::fs::write(top.join("install.sh"), "#!/bin/sh").unwrap();
        assert_eq!(find_install_script(dir.path()), Some(top.join("install.sh")));
    }

    /// Refused before any download.
    #[cfg(windows)]
    #[test]
    fn untrusted_or_unchecked_downloads_are_refused() {
        let url = "https://github.com/Kerxs/Lumi/releases/download/v1.0.0/Lumi-Setup-1.0.0.exe";
        let sha = format!("sha256:{}", "ab".repeat(32));
        assert_eq!(download_allowed(url, "Lumi-Setup-1.0.0.exe", &sha).unwrap(), "ab".repeat(32));
        let bad = |u: &str, n: &str, d: &str| download_allowed(u, n, d).is_err();
        assert!(bad(
            "https://evil.example/Kerxs/Lumi/releases/download/a/Setup.exe",
            "Setup.exe",
            &sha
        ));
        assert!(bad("http://github.com/Kerxs/Lumi/releases/download/a/Setup.exe", "Setup.exe", &sha));
        assert!(bad(url, "..\\Lumi-Setup.exe", &sha), "a file name with folders");
        assert!(bad(url, "sub/Lumi-Setup.exe", &sha));
        assert!(bad(url, "Lumi-Windows-1.0.0.zip", &sha), "not the setup program");
        assert!(bad(url, "Lumi-Setup-1.0.0.exe", ""), "no checksum: no automatic install");
        assert!(bad(url, "Lumi-Setup-1.0.0.exe", "md5:abc"));
        assert!(bad(url, "Lumi-Setup-1.0.0.exe", "sha256:abc"), "a truncated checksum");
    }

    /// The download is kept only when size and SHA-256 match (never in the real %TEMP% folder).
    #[test]
    fn saved_only_when_size_and_sha256_match() {
        let dir = tempfile::tempdir().unwrap();
        let data = b"MZ fake setup program".to_vec();
        let good = hex::encode(Sha256::digest(&data));
        let seen = std::cell::Cell::new(0.0f32);
        let p = save_verified(&data[..], dir.path(), "Setup.exe", data.len() as u64, &good.to_uppercase(), |f| {
            seen.set(f)
        })
        .unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), data);
        assert_eq!(seen.get(), 1.0);
        assert!(!dir.path().join("Setup.part").exists());

        let wrong = "00".repeat(32);
        let e = save_verified(&data[..], dir.path(), "Other.exe", 0, &wrong, |_| {}).unwrap_err();
        assert!(e.contains("SHA-256"), "{e}");
        assert!(!dir.path().join("Other.exe").exists() && !dir.path().join("Other.part").exists());

        let e = save_verified(&data[..5], dir.path(), "Short.exe", data.len() as u64, &good, |_| {}).unwrap_err();
        assert!(e.contains("下载不完整"), "{e}");
        assert!(!dir.path().join("Short.exe").exists() && !dir.path().join("Short.part").exists());
    }

    #[cfg(windows)]
    #[test]
    fn versions_and_assets() {
        assert!(is_newer("v1.0.1", "1.0.0"));
        assert!(!is_newer("1.0.1", "1.0.1"));
        assert!(is_newer("1.1", "1.0.9"));
        // test builds: older than the release of the same number, newer than the one before
        assert!(is_newer("v1.1.0", "1.1.0-Beta1"));
        assert!(is_newer("1.1.0-Beta2", "1.1.0-Beta1"));
        assert!(!is_newer("1.1.0-Beta1", "1.1.0"));
        assert!(!is_newer("1.0.2", "1.1.0-Beta1"));
        assert!(is_newer("1.1.0-Beta1", "1.0.2"));
        let r = json!({"assets": [{"name": "Lumi-Windows-1.0.1.zip"}, {"name": "Lumi-Setup-1.0.1.exe"}]});
        assert_eq!(pick_asset(&r).unwrap()["name"], "Lumi-Setup-1.0.1.exe");
        assert!(trusted_download("https://github.com/Kerxs/Lumi/releases/download/v1.0.1/a.exe"));
        assert!(!trusted_download("https://example.com/Kerxs/Lumi/releases/download/a.exe"));
    }

    /// Old installs update themselves with the same rule (a setup exe among the assets) but only
    /// from their own repository and only to a higher tag: the release there (tag v1.3.8, above
    /// their versions) carries this app's files. This version reads `REPO`.
    #[cfg(windows)]
    #[test]
    fn renamed_release_files_are_still_picked_by_old_versions() {
        let r = json!({"assets": [
            {"name": "Lumi-Android-1.0.0.apk"},
            {"name": "Lumi-Windows-1.0.0.zip"},
            {"name": "Lumi-Setup-1.0.0.exe"}
        ]});
        assert_eq!(pick_asset(&r).unwrap()["name"], "Lumi-Setup-1.0.0.exe");
        let old_rule = regex::Regex::new(r"(?i)^[\w.\-]*setup[\w.\-]*\.exe$").unwrap();
        assert!(old_rule.is_match("Lumi-Setup-1.0.0.exe"));
        assert!(!old_rule.is_match("Lumi-Windows-1.0.0.zip"));
        // an old install compares that tag with its own version: it has to be newer
        assert!(is_newer("v1.3.8", "1.3.7"));
        // an old install's trust rule, with its repository
        let old_prefix = "https://github.com/Kerxs/XueXiTong-Plus/releases/download/";
        assert!(format!("{old_prefix}v1.3.8/Lumi-Setup-1.0.0.exe").starts_with(old_prefix));
        assert_eq!(REPO, "Kerxs/Lumi");
        assert!(
            !is_newer("v1.0.0", APP_VERSION),
            "the new repository's first release is this version or older"
        );
    }
}
