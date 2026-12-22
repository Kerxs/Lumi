//! Single instance on Linux and macOS: a Unix socket on which a second start asks the running
//! copy to show its window.

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;

/// `$XDG_RUNTIME_DIR/lumi-gui[-<test org>].sock` (per user, gone at logout); without a runtime
/// folder the data folder.
pub fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(crate::app::data_dir);
    // a test copy (own settings organisation) never reaches the user's running app
    match std::env::var("CHAOXING_DESKTOP_SETTINGS_ORG").ok().filter(|s| !s.trim().is_empty()) {
        Some(org) => dir.join(format!("lumi-gui-{}.sock", org.trim())),
        None => dir.join("lumi-gui.sock"),
    }
}

/// Another copy is running: ask it to show its window.
pub fn activate_running_instance() -> bool {
    match UnixStream::connect(socket_path()) {
        Ok(mut s) => {
            let _ = s.write_all(b"show");
            true
        }
        Err(_) => false,
    }
}

/// Every connection is a "show yourself" request. A socket file left by a crashed copy is
/// replaced (nobody answered on it: [`activate_running_instance`] ran first).
pub fn serve_instance_pipe(on_show: impl Fn() + Send + 'static) {
    let path = socket_path();
    let _ = std::fs::remove_file(&path);
    let Ok(listener) = UnixListener::bind(&path) else { return };
    std::thread::spawn(move || {
        for mut conn in listener.incoming().flatten() {
            let mut buf = [0u8; 16];
            let _ = conn.set_read_timeout(Some(std::time::Duration::from_secs(1)));
            if conn.read(&mut buf).is_ok_and(|n| buf[..n].starts_with(b"show")) {
                on_show();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_start_reaches_the_first() {
        let dir = tempfile::tempdir().unwrap();
        // the only test touching XDG_RUNTIME_DIR
        std::env::set_var("XDG_RUNTIME_DIR", dir.path());
        assert!(!activate_running_instance(), "nobody running yet");
        let (tx, rx) = std::sync::mpsc::channel();
        serve_instance_pipe(move || {
            let _ = tx.send(());
        });
        assert!(activate_running_instance());
        rx.recv_timeout(std::time::Duration::from_secs(5)).expect("asked to show");
        // a socket file left behind by a crash does not count as a running copy
        let stale = dir.path().join("stale.sock");
        drop(UnixListener::bind(&stale).unwrap());
        assert!(UnixStream::connect(&stale).is_err());
    }
}
