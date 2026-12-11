//! The Linux side of `winsys.rs`: single instance (a Unix socket), keep-awake (logind), opening
//! links and folders (xdg-open), the clipboard, desktop notifications, the dark-mode setting.
//! Everything here is optional: without D-Bus / a desktop it quietly does nothing.

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};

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

thread_local! {
    /// logind's inhibitor: sleep is blocked while this file descriptor is open
    static INHIBIT: std::cell::RefCell<Option<zbus::zvariant::OwnedFd>> = const { std::cell::RefCell::new(None) };
}

/// Keep the computer from going to sleep during a run (logind `Inhibit("sleep")`). False when
/// there is no logind (WSL, containers).
pub fn keep_awake(on: bool) -> bool {
    if !on {
        INHIBIT.with(|i| i.borrow_mut().take());
        return true;
    }
    if INHIBIT.with(|i| i.borrow().is_some()) {
        return true;
    }
    let fd = (|| -> zbus::Result<zbus::zvariant::OwnedFd> {
        let conn = zbus::blocking::Connection::system()?;
        let reply = conn.call_method(
            Some("org.freedesktop.login1"),
            "/org/freedesktop/login1",
            Some("org.freedesktop.login1.Manager"),
            "Inhibit",
            &("sleep", "Lumi 课光", "任务正在运行", "block"),
        )?;
        reply.body().deserialize::<zbus::zvariant::OwnedFd>()
    })();
    match fd {
        Ok(fd) => {
            INHIBIT.with(|i| *i.borrow_mut() = Some(fd));
            true
        }
        Err(_) => false,
    }
}

/// Open a folder, a file or a link with the desktop's default program.
pub fn open(target: &str) {
    let _ = Command::new("xdg-open") // Linux: PATH only
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|mut child| {
            // reap it so it does not stay a zombie
            std::thread::spawn(move || child.wait());
        });
}

/// The clipboard through the usual helper programs (Wayland, then X11). False when none is there.
pub fn set_clipboard(text: &str) -> bool {
    let tools: [(&str, &[&str]); 3] = [
        ("wl-copy", &[]),
        ("xclip", &["-selection", "clipboard"]),
        ("xsel", &["--clipboard", "--input"]),
    ];
    for (exe, args) in tools {
        if exe == "wl-copy" && std::env::var_os("WAYLAND_DISPLAY").is_none() {
            continue;
        }
        let Ok(mut child) = Command::new(exe)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            continue;
        };
        let written = child.stdin.take().is_some_and(|mut s| s.write_all(text.as_bytes()).is_ok());
        // xclip / xsel stay running to serve the selection: do not wait for them
        std::thread::spawn(move || child.wait());
        if written {
            return true;
        }
    }
    false
}

/// A desktop notification (org.freedesktop.Notifications), sent from a helper thread.
pub fn notify(title: &str, message: &str) {
    let (title, message) = (title.to_string(), message.to_string());
    std::thread::spawn(move || {
        let _ = (|| -> zbus::Result<()> {
            let conn = zbus::blocking::Connection::session()?;
            let hints: std::collections::HashMap<&str, zbus::zvariant::Value> = std::collections::HashMap::new();
            conn.call_method(
                Some("org.freedesktop.Notifications"),
                "/org/freedesktop/Notifications",
                Some("org.freedesktop.Notifications"),
                "Notify",
                &(
                    "Lumi 课光",
                    0u32,
                    "lumi",
                    title.as_str(),
                    message.as_str(),
                    Vec::<&str>::new(),
                    hints,
                    -1i32,
                ),
            )?;
            Ok(())
        })();
    });
}

/// The desktop prefers dark (GNOME / GTK `color-scheme`, KDE through the same portal setting).
pub fn system_dark() -> bool {
    Command::new("gsettings") // Linux: PATH only
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .stderr(Stdio::null())
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("dark"))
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
