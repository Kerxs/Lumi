//! Hot fixes end to end (xxt_core::hotpatch): a local channel (127.0.0.1, signed with a test key
//! that debug builds accept from XXTPLUS_HOTFIX_TEST_KEY) offers this very program as the hot fix
//! of this version. `--cli run` downloads it, shows the notice once and runs the command in it;
//! the run log says `Version x-Hotfix 0.0.1`. Without a hot fix, or with a changed copy on disk,
//! the installed program runs and nothing says Hotfix. The runs stop at "no account" (exit 2): no
//! request goes to 超星.

use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

const VERSION: &str = env!("CARGO_PKG_VERSION");

type Files = Arc<Mutex<HashMap<String, Vec<u8>>>>;

/// A tiny file server: GET /<name> answers the file or 404.
fn channel() -> (String, Files) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let files: Files = Arc::new(Mutex::new(HashMap::new()));
    let f = files.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut r = BufReader::new(stream);
            let mut first = String::new();
            let _ = r.read_line(&mut first);
            loop {
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
            }
            let name = first
                .split_whitespace()
                .nth(1)
                .unwrap_or("")
                .rsplit('/')
                .next()
                .unwrap_or("")
                .to_string();
            let body = f.lock().unwrap().get(&name).cloned();
            let mut s = r.into_inner();
            let (status, body) = match body {
                Some(b) => ("200 OK", b),
                None => ("404 Not Found", b"missing".to_vec()),
            };
            let _ = write!(
                s,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = s.write_all(&body);
        }
    });
    (origin, files)
}

fn publish(files: &Files, key: &SigningKey, program: &[u8]) {
    let platform = if cfg!(windows) { "windows-x86_64" } else { "linux-x86_64" };
    let name = format!("lumi-hotfix-{VERSION}-1-{platform}");
    let manifest = serde_json::json!({"format": 1, "seq": 1, "revoked": [], "hotfixes": [{
        "app": VERSION, "n": 1, "note": "修复测试",
        "files": {platform: {"file": name, "size": program.len(), "sha256": hex::encode(Sha256::digest(program))}}
    }]});
    let payload = manifest.to_string();
    let signed = serde_json::json!({"payload": payload, "signature": hex::encode(key.sign(payload.as_bytes()).to_bytes())});
    let mut f = files.lock().unwrap();
    f.insert(name, program.to_vec());
    f.insert("patch-manifest.json".into(), signed.to_string().into_bytes());
}

/// `--cli --data <dir> run --yes`: (exit code, stdout + stderr).
fn cli_run(dir: &Path, origin: &str, key: &SigningKey) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_chaoxing-worker"))
        .args(["--cli", "--data"])
        .arg(dir)
        .args(["run", "--yes"])
        .env("XXTPLUS_HOTFIX_URL", origin)
        .env("XXTPLUS_HOTFIX_TEST_KEY", hex::encode(key.verifying_key().to_bytes()))
        .env_remove("XXTPLUS_HOTFIX")
        .env_remove("XXTPLUS_HOTFIX_N")
        .env("XXTPLUS_TELEMETRY_URL", "off")
        .env("XXTPLUS_NO_KEYRING", "1")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    (out.status.code().unwrap_or(-1), text)
}

#[test]
fn cli_runs_the_hot_fix_with_a_notice_once() {
    let data = tempfile::tempdir().unwrap();
    let dir = data.path();
    std::fs::write(
        dir.join("config.ini"),
        "[common]\nuse_cookies = false\nusername =\npassword =\ntelemetry = false\n",
    )
    .unwrap();
    let (origin, files) = channel();
    let key = SigningKey::from_bytes(&[21u8; 32]);
    let shown = VERSION.replacen('-', " ", 1); // a test build 1.1.0-Beta1 reads "1.1.0 Beta1"

    // nothing on the channel: the installed program, no Hotfix anywhere
    let (code, text) = cli_run(dir, &origin, &key);
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains(&format!("任务核心：Version {shown}\n")) || text.contains(&format!("任务核心：Version {shown}\r\n")),
        "{text}"
    );
    assert!(!text.contains("Hotfix") && !text.contains("热更新"), "{text}");

    // this program offered as hot fix 1: downloaded, the notice, and the run happens in it
    let program = std::fs::read(env!("CARGO_BIN_EXE_chaoxing-worker")).unwrap();
    publish(&files, &key, &program);
    let (code, text) = cli_run(dir, &origin, &key);
    assert_eq!(code, 2, "{text}");
    assert!(
        text.contains(&format!("热更新\nVersion {shown}-Hotfix 0.0.1\n修复测试")),
        "program {} bytes (hot fixes up to {}): {text}",
        program.len(),
        xxt_core::hotpatch::MAX_FILE
    );
    assert!(text.contains(&format!("任务核心：Version {shown}-Hotfix 0.0.1")), "{text}");
    let saved = dir
        .join("hotpatch")
        .join(VERSION)
        .join(if cfg!(windows) { "chaoxing-worker.exe" } else { "chaoxing-worker" });
    assert_eq!(std::fs::read(&saved).unwrap().len(), program.len());

    // the notice only the first time
    let (_, text) = cli_run(dir, &origin, &key);
    assert!(!text.contains("热更新\n"), "{text}");
    assert!(text.contains("-Hotfix 0.0.1"), "{text}");

    // offline with a changed copy on disk: not run, the installed program instead
    files.lock().unwrap().clear();
    let mut changed = program.clone();
    let last = changed.len() - 1;
    changed[last] ^= 1;
    // Windows lets go of a program's file a moment after the program has ended
    let written = (0..50).any(|i| {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        std::fs::write(&saved, &changed).is_ok()
    });
    assert!(written, "the program's file stayed in use");
    let (code, text) = cli_run(dir, &origin, &key);
    assert_eq!(code, 2, "{text}");
    assert!(!text.contains("Hotfix"), "{text}");
}
