//! Where the task keeps its files (config.ini, cookies.txt, cache.json, chaoxing.log …): an
//! explicit data directory (set by the worker / the phone bridge, default: current dir).

use once_cell::sync::Lazy;
use parking_lot::RwLock;
use std::path::PathBuf;

static DATA_DIR: Lazy<RwLock<PathBuf>> = Lazy::new(|| RwLock::new(PathBuf::from(".")));

pub fn set_data_dir(dir: impl Into<PathBuf>) {
    *DATA_DIR.write() = dir.into();
}

pub fn data_dir() -> PathBuf {
    DATA_DIR.read().clone()
}

pub fn file(name: &str) -> PathBuf {
    data_dir().join(name)
}

pub fn config_path() -> PathBuf {
    file("config.ini")
}

pub fn cookies_path() -> PathBuf {
    file("cookies.txt")
}

/// The desktop app's data folder (the window, its task processes and `lumi --cli`):
/// %APPDATA%\Lumi on Windows, `~/Library/Application Support/Lumi` on macOS,
/// `$XDG_DATA_HOME/Lumi` (normally ~/.local/share/Lumi) elsewhere.
pub fn default_desktop_data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        default_windows_data_dir()
    }
    #[cfg(target_os = "macos")]
    {
        mac_library("Application Support").join(WINDOWS_DATA_NAME)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        xdg_home("XDG_DATA_HOME", ".local/share").join(WINDOWS_DATA_NAME)
    }
}

/// `~/Library/<name>` (macOS).
pub fn mac_library(name: &str) -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Library")
        .join(name)
}

/// An XDG base folder: the variable when it holds an absolute path (the spec ignores relative
/// ones), else `$HOME/<fallback>`.
pub fn xdg_home(var: &str, fallback: &str) -> PathBuf {
    xdg_base(std::env::var_os(var), std::env::var_os("HOME"), fallback)
}

fn xdg_base(value: Option<std::ffi::OsString>, home: Option<std::ffi::OsString>, fallback: &str) -> PathBuf {
    match value.map(PathBuf::from).filter(|p| p.is_absolute()) {
        Some(p) => p,
        None => home.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join(fallback),
    }
}

/// The data folder's name under %APPDATA% (Windows) and the XDG folders (Linux).
pub const WINDOWS_DATA_NAME: &str = "Lumi";
/// The data folder of old installs; moved over by [`default_windows_data_dir`].
pub const LEGACY_WINDOWS_DATA_NAME: &str = "ChaoxingDesktop";

/// %APPDATA%\Lumi on Windows (what the desktop app and its task processes use). Decided once
/// per process, see [`windows_data_dir_in`].
pub fn default_windows_data_dir() -> PathBuf {
    static DIR: Lazy<PathBuf> = Lazy::new(|| {
        let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        windows_data_dir_in(&base)
    });
    DIR.clone()
}

/// The data folder under `base`. The first start after an old install moves the old folder
/// (`ChaoxingDesktop`: account, settings, logs) to the new name; it is one rename on the same
/// drive, so it happens whole or not at all. When it cannot be moved yet (a file in it is open,
/// say an old task process still running) the old folder is used as it is and the move is tried
/// again on the next start. Once the new folder exists the old one is left alone. Encrypted
/// values stay readable: the DPAPI entropy does not depend on the folder (`secret.rs`).
pub fn windows_data_dir_in(base: &std::path::Path) -> PathBuf {
    let new = base.join(WINDOWS_DATA_NAME);
    if new.exists() {
        return new;
    }
    let old = base.join(LEGACY_WINDOWS_DATA_NAME);
    if old.is_dir() && std::fs::rename(&old, &new).is_err() {
        return old;
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_data_folder_is_moved_once() {
        let base = tempfile::tempdir().unwrap();
        let old = base.path().join(LEGACY_WINDOWS_DATA_NAME);
        std::fs::create_dir_all(old.join("logs")).unwrap();
        std::fs::write(old.join("config.ini"), "[common]\nusername = enc:v1:abc\n").unwrap();
        std::fs::write(old.join("logs").join("chaoxing.log"), "x").unwrap();

        let dir = windows_data_dir_in(base.path());
        assert_eq!(dir, base.path().join(WINDOWS_DATA_NAME));
        assert!(!old.exists(), "moved, not copied");
        assert_eq!(
            std::fs::read_to_string(dir.join("config.ini")).unwrap(),
            "[common]\nusername = enc:v1:abc\n"
        );
        assert!(dir.join("logs").join("chaoxing.log").exists());

        // an old folder appearing again later (an old copy was run) is not touched
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("config.ini"), "old").unwrap();
        assert_eq!(windows_data_dir_in(base.path()), dir);
        assert!(old.join("config.ini").exists());
    }

    // "/data" is not an absolute path on Windows
    #[cfg(unix)]
    #[test]
    fn xdg_folders_follow_the_spec() {
        let some = |s: &str| Some(std::ffi::OsString::from(s));
        assert_eq!(xdg_base(some("/data"), some("/home/u"), ".local/share"), PathBuf::from("/data"));
        // unset, empty or relative: $HOME/<fallback>
        for v in [None, some(""), some("rel/dir")] {
            assert_eq!(
                xdg_base(v, some("/home/u"), ".local/share"),
                PathBuf::from("/home/u").join(".local/share")
            );
        }
    }

    #[test]
    fn nothing_to_move_gives_the_new_folder() {
        let base = tempfile::tempdir().unwrap();
        assert_eq!(windows_data_dir_in(base.path()), base.path().join(WINDOWS_DATA_NAME));
        assert!(!base.path().join(WINDOWS_DATA_NAME).exists(), "created when something is written");
    }

    /// A file held open (an old task process): this start uses the old folder, a later one moves it.
    #[cfg(windows)]
    #[test]
    fn busy_old_folder_is_used_until_it_can_move() {
        use std::os::windows::fs::OpenOptionsExt;
        let base = tempfile::tempdir().unwrap();
        let old = base.path().join(LEGACY_WINDOWS_DATA_NAME);
        std::fs::create_dir_all(&old).unwrap();
        let log = old.join("chaoxing.log");
        std::fs::write(&log, "x").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&log).unwrap();
        assert_eq!(windows_data_dir_in(base.path()), old);
        drop(held);
        assert_eq!(windows_data_dir_in(base.path()), base.path().join(WINDOWS_DATA_NAME));
        assert!(base.path().join(WINDOWS_DATA_NAME).join("chaoxing.log").exists());
    }
}
