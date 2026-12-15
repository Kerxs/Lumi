//! A run's anonymous statistics reach the collector: `--cli run` (stopping at "no account",
//! exit 2, no request to 超星) sends its report to a local collector that, like
//! server/telemetry/worker.js, only accepts the kinds run / app / crash. 1.0.0–1.0.2 sent kind
//! "worker", which the collector refused, so no run of theirs was ever counted.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

type Reports = Arc<Mutex<Vec<serde_json::Value>>>;

/// POST /v1/report: 200 for the known kinds, 400 for anything else; every body is kept.
fn collector() -> (String, Reports) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1/report", listener.local_addr().unwrap());
    let reports: Reports = Arc::new(Mutex::new(Vec::new()));
    let kept = reports.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut r = BufReader::new(stream);
            let mut length = 0usize;
            loop {
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some((k, v)) = line.split_once(':') {
                    if k.eq_ignore_ascii_case("content-length") {
                        length = v.trim().parse().unwrap_or(0);
                    }
                }
            }
            let mut body = vec![0u8; length];
            let _ = r.read_exact(&mut body);
            let report: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
            let ok = ["run", "app", "crash"].contains(&report["kind"].as_str().unwrap_or(""));
            kept.lock().unwrap().push(report);
            let (status, text) = if ok {
                ("200 OK", "{}")
            } else {
                ("400 Bad Request", "invalid report")
            };
            let mut s = r.into_inner();
            let _ = write!(
                s,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
                text.len()
            );
        }
    });
    (url, reports)
}

#[test]
fn a_run_reports_as_kind_run_and_the_queue_empties() {
    let data = tempfile::tempdir().unwrap();
    let dir = data.path();
    std::fs::write(
        dir.join("config.ini"),
        "[common]\nuse_cookies = false\nusername =\npassword =\ntelemetry = true\n",
    )
    .unwrap();
    let (url, reports) = collector();
    let out = Command::new(env!("CARGO_BIN_EXE_chaoxing-worker"))
        .args(["--cli", "--data"])
        .arg(dir)
        .args(["run", "--yes"])
        .env("XXTPLUS_TELEMETRY_URL", &url)
        .env("XXTPLUS_HOTFIX", "off")
        .env_remove("XXTPLUS_HOTFIX_N")
        .env("XXTPLUS_NO_KEYRING", "1")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert_eq!(out.status.code(), Some(2), "{text}");

    let got = reports.lock().unwrap().clone();
    let run = got.iter().find(|r| r["kind"] == "run");
    assert!(run.is_some(), "no run report reached the collector: {got:?}\n{text}");
    let run = run.unwrap();
    assert_eq!(run["counts"]["runs"], 1, "{run}");
    assert_eq!(run["proc"], "worker", "{run}");
    // the run is also counted in the user's own statistics (设置 → 匿名统计)
    let stats: serde_json::Value = serde_json::from_slice(&std::fs::read(xxt_core::telemetry::path(Some(dir))).unwrap()).unwrap();
    assert_eq!(stats["counts"]["runs"], 1, "{stats}");
    assert!(
        got.iter()
            .all(|r| ["run", "app", "crash"].contains(&r["kind"].as_str().unwrap_or(""))),
        "{got:?}"
    );
    // nothing left waiting
    let queued = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().contains("queue"))
        .map(|e| std::fs::read_to_string(e.path()).unwrap_or_default())
        .filter(|s| s.trim() != "[]")
        .count();
    assert_eq!(queued, 0, "reports still queued");
}
