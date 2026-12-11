//! Ported from tests/test_v134_fixes.py (worker._QuietStream): when the window is gone (its end of
//! the stdout pipe closed) writing events must not end the task process. Here the run stops at
//! "no account" (exit 2); a write that panicked would end it with 101 instead.

use std::process::{Command, Stdio};

#[test]
fn a_closed_stdout_does_not_end_the_run() {
    let dir = std::env::temp_dir().join(format!("xxt-worker-closed-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let config = dir.join("config.ini");
    std::fs::write(
        &config,
        "[common]\nuse_cookies = false\nusername =\npassword =\ntelemetry = false\n",
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_chaoxing-worker"))
        .arg("--worker")
        .arg(&config)
        .arg(&dir)
        .env("XXTPLUS_TELEMETRY_URL", "off")
        .env("XXTPLUS_HOTFIX", "off")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    drop(child.stdout.take()); // the window went away before the first line
    let status = child.wait().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(status.code(), Some(2), "{status:?}");
}
