//! The one runtime component the app needs from the system: the Microsoft Edge WebView2 Runtime
//! (video preview). Windows 11 has it; Windows 10 may not. If it is missing the setup program
//! downloads Microsoft's Evergreen bootstrapper, checks it carries a valid Microsoft Authenticode
//! signature and runs it silently (per-user when not elevated). (ui/runtime_deps.py)

use crate::reg::{self, Root};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const NAME: &str = "Microsoft Edge WebView2 运行时";
/// Evergreen bootstrapper (~2 MB; it downloads the matching runtime itself).
pub const URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";
pub const PAGE: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";
const CLIENT: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";

/// Installed WebView2 Runtime version, or "" when it is not installed.
pub fn version() -> String {
    let keys = [
        (
            Root::Machine,
            format!(r"SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{CLIENT}"),
        ),
        (Root::Machine, format!(r"SOFTWARE\Microsoft\EdgeUpdate\Clients\{CLIENT}")),
        (Root::User, format!(r"Software\Microsoft\EdgeUpdate\Clients\{CLIENT}")),
    ];
    for (root, path) in keys {
        if let Some(v) = reg::get_str(root, &path, "pv") {
            // Microsoft documents "" and 0.0.0.0 as "not installed" (left over after removal)
            let v = v.trim();
            if !v.is_empty() && v != "0.0.0.0" {
                return v.to_string();
            }
        }
    }
    String::new()
}

fn download(url: &str, dest: &Path, progress: &mut dyn FnMut(f32)) -> Result<(), String> {
    let agent = xxt_core::http::build_agent(&xxt_core::http::ClientOptions {
        verify: true,
        timeout: Some((std::time::Duration::from_secs(15), std::time::Duration::from_secs(60))),
        ..Default::default()
    });
    let resp = agent
        .get(url)
        .header("User-Agent", "Lumi-Setup")
        .call()
        .map_err(|e| e.to_string())?;
    let total: u64 = resp
        .headers()
        .get("Content-Length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let part = dest.with_extension("exe.part");
    let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut body = resp.into_body();
    let mut reader = body.as_reader();
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        if total > 0 {
            progress(done as f32 / total as f32);
        }
    }
    drop(out);
    std::fs::rename(&part, dest).map_err(|e| e.to_string())
}

/// True when the file has a valid Authenticode signature issued to Microsoft Corporation.
pub fn is_microsoft_signed(path: &Path) -> bool {
    let script = "$s = Get-AuthenticodeSignature -LiteralPath $env:XXT_SIG_FILE; if ($s.Status -eq 'Valid' -and $s.SignerCertificate.Subject -match 'O=Microsoft Corporation') { 'ok' } else { 'bad' }";
    let mut cmd = Command::new(crate::system_exe("powershell"));
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("XXT_SIG_FILE", path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(crate::CREATE_NO_WINDOW);
    }
    cmd.output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "ok")
}

/// What [`install`] does to the outside world (replaced in tests).
pub struct Deps<'a> {
    pub download: &'a mut dyn FnMut(&Path, &mut dyn FnMut(f32)) -> Result<(), String>,
    pub signed: &'a dyn Fn(&Path) -> bool,
    /// Run the bootstrapper silently: its exit code.
    pub run: &'a dyn Fn(&Path) -> Result<i32, String>,
    pub version: &'a dyn Fn() -> String,
}

fn run_bootstrapper(target: &Path) -> Result<i32, String> {
    let mut cmd = Command::new(target);
    cmd.args(["/silent", "/install"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(crate::CREATE_NO_WINDOW);
    }
    Ok(cmd.status().map_err(|e| e.to_string())?.code().unwrap_or(-1))
}

/// Download, verify and install the WebView2 Runtime. Ok(()) or a message for the finish page.
pub fn install(work: &Path, progress: &mut dyn FnMut(&str, f32)) -> Result<(), String> {
    let mut dl = |p: &Path, f: &mut dyn FnMut(f32)| download(URL, p, f);
    let deps = Deps {
        download: &mut dl,
        signed: &is_microsoft_signed,
        run: &run_bootstrapper,
        version: &version,
    };
    install_with(work, progress, deps)
}

pub fn install_with(work: &Path, progress: &mut dyn FnMut(&str, f32), deps: Deps) -> Result<(), String> {
    let target: PathBuf = work.join("MicrosoftEdgeWebview2Setup.exe");
    let label = format!("从微软官网下载 {NAME}");
    progress(&label, 0.0);
    if let Err(e) = (deps.download)(&target, &mut |f| progress(&label, 0.3 * f)) {
        return Err(format!("下载 {NAME} 失败（{e}）。可以稍后从微软官网手动安装。"));
    }
    let result = (|| {
        progress("校验安装程序签名", 0.32);
        if !(deps.signed)(&target) {
            return Err(format!("下载的 {NAME} 安装程序签名无效，已放弃安装。可以稍后从微软官网手动安装。"));
        }
        progress(&format!("正在安装 {NAME}（可能需要几分钟）"), 0.35);
        let code = (deps.run)(&target).map_err(|e| format!("{NAME} 安装失败（{e}）。可以稍后从微软官网手动安装。"))?;
        if (deps.version)().is_empty() {
            return Err(format!("{NAME} 安装没有完成（返回码 {code}）。可以稍后从微软官网手动安装。"));
        }
        progress(&format!("{NAME} 已安装"), 1.0);
        Ok(())
    })();
    let _ = std::fs::remove_file(&target);
    result
}

#[cfg(test)]
mod tests {
    //! tests/test_runtime_deps.py: download → signature → run → check, the bootstrapper removed.
    use super::*;
    use std::cell::RefCell;

    fn attempt(dl_ok: bool, signed: bool, installed: bool) -> (Result<(), String>, bool, bool) {
        let work = tempfile::tempdir().unwrap();
        let ran = RefCell::new(false);
        let mut dl = |p: &Path, f: &mut dyn FnMut(f32)| {
            if !dl_ok {
                return Err("timed out".to_string());
            }
            f(1.0);
            std::fs::write(p, b"MZ").map_err(|e| e.to_string())
        };
        let run = |_: &Path| {
            *ran.borrow_mut() = true;
            Ok(0)
        };
        let ver = || if installed { "120.0".to_string() } else { String::new() };
        let r = install_with(
            work.path(),
            &mut |_, _| {},
            Deps {
                download: &mut dl,
                signed: &|_| signed,
                run: &run,
                version: &ver,
            },
        );
        let left = work.path().join("MicrosoftEdgeWebview2Setup.exe").exists();
        let ran = *ran.borrow();
        (r, ran, left)
    }

    #[test]
    fn success_removes_the_bootstrapper() {
        assert_eq!(attempt(true, true, true), (Ok(()), true, false));
    }

    #[test]
    fn download_failure_does_not_run_anything() {
        let (r, ran, _) = attempt(false, true, true);
        assert!(r.unwrap_err().contains("下载"));
        assert!(!ran);
    }

    #[test]
    fn bad_signature_deletes_the_file_and_does_not_run_it() {
        let (r, ran, left) = attempt(true, false, true);
        assert!(r.unwrap_err().contains("签名无效"));
        assert!(!ran && !left);
    }

    #[test]
    fn still_missing_after_running_reports_the_code() {
        let (r, ran, left) = attempt(true, true, false);
        assert!(r.unwrap_err().contains("返回码 0"));
        assert!(ran && !left);
    }

    #[cfg(windows)]
    #[test]
    fn an_unsigned_file_is_not_microsoft_signed() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("MicrosoftEdgeWebview2Setup.exe");
        std::fs::write(&f, b"MZ not really a program").unwrap();
        assert!(!is_microsoft_signed(&f));
    }
}
