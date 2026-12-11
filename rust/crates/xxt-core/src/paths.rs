//! Where the task keeps its files. The Python worker chdir'ed into the data directory and used
//! relative names (config.ini, cookies.txt, cache.json, chaoxing.log …); the Rust core keeps an
//! explicit data directory instead (set by the worker / the phone bridge, default: current dir).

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

/// The data folder's name under %APPDATA% (Windows).
pub const WINDOWS_DATA_NAME: &str = "Lumi";
/// Its name up to 1.3.7 (before the rename); moved over by [`default_windows_data_dir`].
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

/// The data folder under `base`. The first start after the rename moves the old folder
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
