//! The Linux side of `winsys.rs`: keep-awake (logind), opening
//! links and folders (xdg-open), the clipboard, desktop notifications, the dark-mode setting.
//! Everything here is optional: without D-Bus / a desktop it quietly does nothing.

use std::io::Write;
use std::process::{Command, Stdio};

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
