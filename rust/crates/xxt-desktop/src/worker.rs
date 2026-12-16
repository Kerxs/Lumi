//! The task process (Lumi.exe itself with `--worker`, see xxt_worker): its output is handed to the UI thread as text, its exit code when it ends.

use parking_lot::Mutex;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::Arc;

/// This exe (it is the task process too). `CHAOXING_DESKTOP_FAKE_WORKER` (debug builds only)
/// runs another program instead.
pub fn worker_program() -> Option<PathBuf> {
    if cfg!(debug_assertions) {
        if let Some(p) = std::env::var_os("CHAOXING_DESKTOP_FAKE_WORKER")
            .map(PathBuf::from)
            .filter(|p| p.exists())
        {
            return Some(p);
        }
    }
    std::env::current_exe().ok().filter(|p| p.exists())
}

/// The program for a task process, the environment it needs, and the hot fix it runs: the hot
/// fix's program when one is ready for this version (`xxt_core::hotpatch`, checked again here),
/// else this exe. `run`: a task run, counted until it reaches the course list.
pub fn task_program(run: bool) -> Option<(PathBuf, Vec<(String, String)>, Option<xxt_core::hotpatch::Active>)> {
    let own = worker_program()?;
    if cfg!(debug_assertions) && std::env::var_os("CHAOXING_DESKTOP_FAKE_WORKER").is_some() {
        return Some((own, Vec::new(), None));
    }
    let dir = crate::app::data_dir();
    let ini = xxt_core::run::load_config(&crate::app::config_path());
    let Some(active) = xxt_core::hotpatch::resolve(&dir, Some(&ini), false) else {
        return Some((own, Vec::new(), None));
    };
    if run {
        xxt_core::hotpatch::begin(&dir, active.hotfix.n);
    }
    let env = xxt_core::hotpatch::child_env(active.hotfix.n);
    Some((active.program.clone().unwrap_or(own), env, Some(active)))
}

/// Download a hot fix for this version in the background (released builds; the 自动热更新
/// switch). Used from the next task start; `done` gets the label of what is ready and, when its
/// notice has not been shown yet, the notice (label, notes), now marked shown: the title bar shows
/// it as soon as it is ready (hotfixbadge.rs).
pub fn refresh_hotfix(done: impl FnOnce(String, Option<(String, String)>) + Send + 'static) {
    std::thread::spawn(move || {
        let dir = crate::app::data_dir();
        let ini = xxt_core::run::load_config(&crate::app::config_path());
        let active = xxt_core::hotpatch::resolve(&dir, Some(&ini), xxt_core::rules::should_fetch());
        let n = active.as_ref().map(|a| a.hotfix.n).unwrap_or(0);
        let notice = active
            .as_ref()
            .and_then(|a| xxt_core::hotpatch::take_notice(&dir, a))
            .map(|(_, text)| {
                let (label, notes) = text.split_once('\n').unwrap_or((&text, ""));
                (label.to_string(), notes.to_string())
            });
        done(xxt_core::hotpatch::label(&xxt_core::telemetry::app_version(), n), notice);
    });
}

pub struct Worker {
    child: Arc<Mutex<Child>>,
    stdin: Option<ChildStdin>,
}

/// Incremental UTF-8: a character split between two reads waits for the rest.
struct Utf8 {
    pending: Vec<u8>,
}

impl Utf8 {
    fn decode(&mut self, bytes: &[u8]) -> String {
        self.pending.extend_from_slice(bytes);
        let valid = match std::str::from_utf8(&self.pending) {
            Ok(_) => self.pending.len(),
            Err(e) if e.error_len().is_none() => e.valid_up_to(),
            Err(_) => {
                let text = String::from_utf8_lossy(&self.pending).into_owned();
                self.pending.clear();
                return text;
            }
        };
        let text = String::from_utf8_lossy(&self.pending[..valid]).into_owned();
        self.pending.drain(..valid);
        text
    }
}

fn pump(mut r: impl Read + Send + 'static, on_text: Arc<dyn Fn(String) + Send + Sync>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut dec = Utf8 { pending: Vec::new() };
        let mut buf = [0u8; 8192];
        loop {
            match r.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let text = dec.decode(&buf[..n]);
                    if !text.is_empty() {
                        on_text(text);
                    }
                }
            }
        }
        if !dec.pending.is_empty() {
            on_text(String::from_utf8_lossy(&dec.pending).into_owned());
        }
    })
}

impl Worker {
    /// `on_text` and `on_exit` run on reader threads: hand them to the UI thread yourself.
    pub fn start(
        program: &Path,
        args: &[String],
        envs: &[(String, String)],
        cwd: &Path,
        on_text: impl Fn(String) + Send + Sync + 'static,
        on_exit: impl FnOnce(i32) + Send + 'static,
    ) -> std::io::Result<Worker> {
        let mut cmd = Command::new(program);
        cmd.args(args)
            .current_dir(cwd)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (k, v) in envs {
            cmd.env(k, v);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = cmd.spawn()?;
        let stdin = child.stdin.take();
        let out = child.stdout.take().unwrap();
        let err = child.stderr.take().unwrap();
        let on_text: Arc<dyn Fn(String) + Send + Sync> = Arc::new(on_text);
        let a = pump(out, on_text.clone());
        let b = pump(err, on_text);
        let child = Arc::new(Mutex::new(child));
        let waiter = child.clone();
        std::thread::spawn(move || {
            // the readers end when the process closed its pipes; then collect the exit code
            let _ = a.join();
            let _ = b.join();
            let code = loop {
                if let Ok(Some(status)) = waiter.lock().try_wait() {
                    break status.code().unwrap_or(1);
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            };
            on_exit(code);
        });
        Ok(Worker { child, stdin })
    }

    pub fn write_line(&mut self, text: &str) {
        if let Some(s) = self.stdin.as_mut() {
            let _ = s.write_all(format!("{text}\n").as_bytes());
            let _ = s.flush();
        }
    }

    pub fn kill(&self) {
        let _ = self.child.lock().kill();
    }

    /// Ask it to stop: closes its input first (a run waiting for an answer ends), then kills
    /// after `grace` if still running. The Rust worker has no signal handler, so 停止 = end it.
    pub fn stop(&mut self, grace: std::time::Duration) {
        self.stdin = None;
        let child = self.child.clone();
        std::thread::spawn(move || {
            let until = std::time::Instant::now() + grace;
            while std::time::Instant::now() < until {
                if matches!(child.lock().try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            let _ = child.lock().kill();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::Utf8;

    #[test]
    fn split_characters_wait() {
        let mut d = Utf8 { pending: Vec::new() };
        let bytes = "学习".as_bytes();
        assert_eq!(d.decode(&bytes[..2]), "");
        assert_eq!(d.decode(&bytes[2..4]), "学");
        assert_eq!(d.decode(&bytes[4..]), "习");
    }

    /// The task process always writes UTF-8; bytes that are not UTF-8 (a foreign program, a damaged pipe)
    /// must not stop the decoder or swallow the lines after them.
    #[test]
    fn bytes_that_are_not_utf8_do_not_lose_later_lines() {
        let mut d = Utf8 { pending: Vec::new() };
        let gbk_kaishi = [0xbf, 0xaa, 0xca, 0xbc, b'\n']; // "开始\n" in GBK
        let first = d.decode(&gbk_kaishi);
        assert!(first.ends_with('\n') && first.contains('\u{fffd}'), "{first:?}");
        assert_eq!(d.decode("当前章节: 1.1\n".as_bytes()), "当前章节: 1.1\n");
        // one byte at a time across a 3-byte character
        let mut d = Utf8 { pending: Vec::new() };
        let text: String = "登录成功\n".as_bytes().iter().map(|b| d.decode(&[*b])).collect();
        assert_eq!(text, "登录成功\n");
    }
}
