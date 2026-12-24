//! The macOS side of `winsys.rs`: keep-awake (caffeinate), opening links and folders, the
//! clipboard, notifications, the dark-mode setting, and the window: corners, hiding the app.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSColor, NSScreen, NSView};
use std::cell::RefCell;
use std::io::Write;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// macOS' own programs, by full path (a bare name would be looked up in PATH).
fn system(path: &str) -> Command {
    let mut cmd = Command::new(path);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    cmd
}

fn run_detached(mut cmd: Command) {
    if let Ok(mut child) = cmd.spawn() {
        // reap it so it does not stay a zombie
        std::thread::spawn(move || child.wait());
    }
}

thread_local! {
    /// caffeinate, running while sleep is blocked
    static AWAKE: RefCell<Option<Child>> = const { RefCell::new(None) };
}

/// Keep the computer from going to sleep by itself during a run (the screen may turn off).
/// caffeinate ends with this process (`-w`), also when it crashed.
pub fn keep_awake(on: bool) -> bool {
    AWAKE.with(|c| {
        let mut c = c.borrow_mut();
        if !on {
            if let Some(mut child) = c.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            return true;
        }
        if c.is_none() {
            *c = system("/usr/bin/caffeinate")
                .args(["-i", "-w", &std::process::id().to_string()])
                .spawn()
                .ok();
        }
        c.is_some()
    })
}

/// Open a folder, a file or a link with its default program.
pub fn open(target: &str) {
    let mut cmd = system("/usr/bin/open");
    cmd.arg(target);
    run_detached(cmd);
}

pub fn set_clipboard(text: &str) -> bool {
    // without a locale (started from the Dock) pbcopy would not take the text as UTF-8
    let child = system("/usr/bin/pbcopy").env("LC_CTYPE", "UTF-8").stdin(Stdio::piped()).spawn();
    let Ok(mut child) = child else { return false };
    let written = child.stdin.take().is_some_and(|mut s| s.write_all(text.as_bytes()).is_ok());
    child.wait().is_ok_and(|s| s.success()) && written
}

/// A notification; the texts are arguments of the script, never part of it.
pub fn notify(title: &str, message: &str) {
    let mut cmd = system("/usr/bin/osascript");
    cmd.args([
        "-e",
        "on run argv",
        "-e",
        "display notification (item 2 of argv) with title (item 1 of argv)",
        "-e",
        "end run",
        "--",
        title,
        message,
    ]);
    run_detached(cmd);
}

pub fn system_dark() -> bool {
    system("/usr/bin/defaults")
        .args(["read", "-g", "AppleInterfaceStyle"])
        .stdout(Stdio::piped())
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "Dark")
}

/// The screen in use without the menu bar and the Dock, in points from the top left of the first screen:
/// (x, y, width, height, scale).
pub fn work_area() -> Option<(f32, f32, f32, f32, f32)> {
    let mtm = MainThreadMarker::new()?;
    let screen = NSScreen::mainScreen(mtm)?;
    let area = screen.visibleFrame();
    // AppKit counts rows from the bottom of the first screen
    let height = NSScreen::screens(mtm).firstObject()?.frame().size.height;
    let y = height - area.origin.y - area.size.height;
    let (w, h) = (area.size.width as f32, area.size.height as f32);
    (w > 0.0 && h > 0.0).then_some((area.origin.x as f32, y as f32, w, h, screen.backingScaleFactor() as f32))
}

/// Round the corners of the frameless window (square while it fills the screen).
pub fn round_corners(ns_view: isize, rounded: bool) -> f32 {
    if ns_view == 0 || MainThreadMarker::new().is_none() {
        return 0.0;
    }
    let radius = if rounded { 10.0 } else { 0.0 };
    // SAFETY: the NSView of the main window, asked for just now on the UI thread
    let view: &NSView = unsafe { &*(ns_view as *const NSView) };
    let Some(window) = view.window() else { return 0.0 };
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setHasShadow(true);
    view.setWantsLayer(true);
    if let Some(layer) = view.layer() {
        layer.setCornerRadius(radius);
        layer.setMasksToBounds(true);
    }
    radius as f32
}

thread_local! {
    static REOPEN: RefCell<Option<slint::Timer>> = const { RefCell::new(None) };
}

/// The window went to the menu bar: hide the app too. A click on its Dock icon makes it active
/// again without telling the window library, so that is watched for while it is hidden.
pub fn hide_app() {
    let Some(mtm) = MainThreadMarker::new() else { return };
    NSApplication::sharedApplication(mtm).hide(None);
    let timer = slint::Timer::default();
    let mut was_hidden = false;
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(300), move || {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let app = NSApplication::sharedApplication(mtm);
        was_hidden |= app.isHidden();
        crate::app::with_app(move |a| {
            use slint::ComponentHandle;
            if a.w.window().is_visible() {
                stop_watching();
            } else if was_hidden && !NSApplication::sharedApplication(mtm).isHidden() {
                stop_watching();
                crate::show_window(a);
            }
        });
    });
    REOPEN.with(|r| *r.borrow_mut() = Some(timer));
}

/// Dropped after this timer event: a timer must not be dropped inside its own callback.
fn stop_watching() {
    slint::Timer::single_shot(Duration::ZERO, || REOPEN.with(|r| drop(r.borrow_mut().take())));
}

/// Is this program in an app bundle that the user copied somewhere (not the one still on the
/// disk image, nor the copy macOS runs a downloaded app from)?
pub fn installed_bundle(exe: &Path) -> bool {
    let p = exe.to_string_lossy();
    p.contains(".app/Contents/MacOS/") && !p.starts_with("/Volumes/") && !p.contains("/AppTranslocation/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_copied_app_counts_as_installed() {
        assert!(installed_bundle(Path::new("/Applications/Lumi.app/Contents/MacOS/lumi")));
        assert!(!installed_bundle(Path::new("/Volumes/Lumi/Lumi.app/Contents/MacOS/lumi")));
        assert!(!installed_bundle(Path::new(
            "/private/var/folders/x/T/AppTranslocation/1/d/Lumi.app/Contents/MacOS/lumi"
        )));
        assert!(!installed_bundle(Path::new("/src/target/debug/xxt-desktop")));
    }

    /// A font that this macOS does not have would show the interface in a mix of others, without bold.
    #[test]
    fn the_font_of_the_interface_comes_with_macos() {
        let font = "Hiragino Sans GB";
        assert!(include_str!("../ui/theme.slint").contains(&format!("OperatingSystemType.macos ? \"{font}\"")));
        assert!(Path::new("/System/Library/Fonts").join(format!("{font}.ttc")).is_file());
    }

    #[test]
    fn keep_awake_starts_and_ends() {
        assert!(keep_awake(true));
        assert!(AWAKE.with(|c| c.borrow().is_some()));
        assert!(keep_awake(false));
        assert!(AWAKE.with(|c| c.borrow().is_none()));
    }
}
