//! The names the app had up to 1.3.7 (学习通 PLUS), kept only to find an old install and move it
//! over: install folder `学习通PLUS`, `学习通PLUS.exe` / `卸载学习通PLUS.exe`, marker
//! `.xxtplus-install`, Apps & features entry `XueXiTongPlus`, shortcuts `学习通PLUS.lnk`. The
//! data folder (%APPDATA%\ChaoxingDesktop) is moved by `xxt_core::paths`, the interface
//! preferences by the desktop app's `prefs`.
//!
//! An old version's in-app update downloads and runs the new setup program, which finds the old
//! install ([`find`]), installs next to it (a folder named `学习通PLUS` becomes `Lumi` in the same
//! place, [`migrated_dir`]) and removes the old one ([`cleanup`]). What is still in use then is
//! removed by the new app on its next start (`remove_leftovers` calls [`cleanup`] again).

use super::{env_dir, same_path, uninstall_key_named};
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const APP_NAME: &str = "学习通PLUS";
pub const APP_EXE: &str = "学习通PLUS.exe";
pub const UNINSTALL_EXE: &str = "卸载学习通PLUS.exe";
pub const MARKER: &str = ".xxtplus-install";
const UNINSTALL_KEY_NAME: &str = "XueXiTongPlus";

/// `Software\...\Uninstall\XueXiTongPlus`; XXTPLUS_LEGACY_UNINSTALL_KEY for tests.
pub fn uninstall_key() -> String {
    uninstall_key_named("XXTPLUS_LEGACY_UNINSTALL_KEY", UNINSTALL_KEY_NAME)
}

pub fn default_install_dir() -> PathBuf {
    env_dir("LOCALAPPDATA", &["AppData", "Local"]).join("Programs").join(APP_NAME)
}

pub fn shortcuts() -> [PathBuf; 2] {
    [
        super::desktop_folder().join(format!("{APP_NAME}.lnk")),
        super::start_menu_folder().join(format!("{APP_NAME}.lnk")),
    ]
}

/// A folder an old version installed (or a copy of its files): its marker or its exe.
pub fn is_install(dir: &Path) -> bool {
    dir.join(MARKER).is_file() || dir.join(APP_EXE).is_file()
}

/// The old install, if there is one: where its Apps & features entry points, else the old
/// default folder.
pub fn find() -> Option<PathBuf> {
    let registered = super::reg::get_str(super::reg::Root::User, &uninstall_key(), "InstallLocation")
        .filter(|l| !l.trim().is_empty())
        .map(PathBuf::from);
    registered.into_iter().chain([default_install_dir()]).find(|d| is_install(d))
}

/// The old install's version (its Apps & features entry or its marker).
pub fn installed_version(dir: &Path) -> Option<String> {
    super::reg::get_str(super::reg::Root::User, &uninstall_key(), "DisplayVersion")
        .or_else(|| std::fs::read_to_string(dir.join(MARKER)).ok())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Where the new version goes for an old install in `old`: a folder with the old app name gets
/// the new name in the same place (the default %LOCALAPPDATA%\Programs\学习通PLUS → …\Lumi);
/// any other folder the user picked is kept.
pub fn migrated_dir(old: &Path) -> PathBuf {
    match (old.file_name(), old.parent()) {
        (Some(n), Some(parent)) if n.to_string_lossy().eq_ignore_ascii_case(APP_NAME) => parent.join(super::APP_NAME),
        _ => old.to_path_buf(),
    }
}

/// The old exes and marker left in a folder the new version was installed into. Returns false when
/// one is still in use.
pub fn remove_old_names(dir: &Path, deadline: Instant) -> bool {
    let mut clean = true;
    for name in [APP_EXE, UNINSTALL_EXE, MARKER] {
        let p = dir.join(name);
        if p.exists() && super::remove_file_patiently(&p, deadline).is_err() {
            clean = false;
        }
    }
    clean
}

/// Remove the old install now that the new one is in `new_dir`: the old folder (only one an old
/// version installed, never `new_dir` itself or a folder holding it, never while an old copy runs
/// from it), its shortcuts and its Apps & features entry. Errors are left for the next start.
/// Returns false when something is left.
///
/// Only the setup program and the installed app call this (never tests: it acts on the real
/// old entry and %LOCALAPPDATA% unless XXTPLUS_LEGACY_UNINSTALL_KEY / LOCALAPPDATA point elsewhere).
pub fn cleanup(new_dir: &Path, deadline: Instant) -> bool {
    let key = uninstall_key();
    let registered = super::reg::get_str(super::reg::Root::User, &key, "InstallLocation").filter(|l| !l.trim().is_empty());
    let old = Old {
        registered,
        default_dir: default_install_dir(),
        shortcuts: shortcuts().to_vec(),
    };
    let (clean, drop_entry) = cleanup_in(new_dir, &old, deadline, &|d| super::running_app_processes(d).is_empty());
    if drop_entry {
        super::reg::delete_tree(&key);
    }
    clean
}

/// What is known about the old install (from the registry and the environment).
pub struct Old {
    pub registered: Option<String>,
    pub default_dir: PathBuf,
    pub shortcuts: Vec<PathBuf>,
}

/// [`cleanup`] on given places. Returns (nothing left, the old entry can be deleted).
pub fn cleanup_in(new_dir: &Path, old: &Old, deadline: Instant, idle: &dyn Fn(&Path) -> bool) -> (bool, bool) {
    let mut clean = true;
    let mut found_any = false;
    let candidates = old.registered.iter().map(PathBuf::from).chain([old.default_dir.clone()]);
    for dir in candidates {
        if same_path(&dir.to_string_lossy(), new_dir) {
            found_any |= new_dir.join(APP_EXE).exists() || new_dir.join(MARKER).exists();
            clean &= remove_old_names(new_dir, deadline);
            continue;
        }
        if !is_install(&dir) {
            continue;
        }
        found_any = true;
        if new_dir.starts_with(&dir) || !idle(&dir) {
            clean = false;
            continue;
        }
        if super::remove_folder_patiently(&dir, deadline).is_err() {
            clean = false;
        }
    }
    // the entry goes once it points at nothing of the old version any more
    let drop_entry = old
        .registered
        .as_deref()
        .is_some_and(|l| same_path(l, new_dir) || !is_install(Path::new(l)));
    if old.registered.is_some() && !drop_entry {
        clean = false;
    }
    if found_any || old.registered.is_some() {
        for link in &old.shortcuts {
            if link.exists() && super::remove_file_patiently(link, deadline).is_err() {
                clean = false;
            }
        }
    }
    (clean, drop_entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_folder_name_becomes_the_new_one_in_the_same_place() {
        assert_eq!(
            migrated_dir(Path::new(r"C:\Users\a\AppData\Local\Programs\学习通PLUS")),
            PathBuf::from(r"C:\Users\a\AppData\Local\Programs\Lumi")
        );
        assert_eq!(migrated_dir(Path::new(r"D:\Apps\学习通PLUS")), PathBuf::from(r"D:\Apps\Lumi"));
        assert_eq!(
            migrated_dir(Path::new(r"D:\网课工具")),
            PathBuf::from(r"D:\网课工具"),
            "a folder the user named is kept"
        );
    }

    #[test]
    fn old_exes_and_marker_go_the_new_ones_stay() {
        let d = tempfile::tempdir().unwrap();
        for n in [APP_EXE, UNINSTALL_EXE, MARKER, super::super::APP_EXE, super::super::MARKER] {
            std::fs::write(d.path().join(n), b"x").unwrap();
        }
        assert!(remove_old_names(d.path(), Instant::now()));
        let left: Vec<String> = std::fs::read_dir(d.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left.len(), 2, "{left:?}");
        assert!(d.path().join(super::super::APP_EXE).exists() && d.path().join(super::super::MARKER).exists());
    }

    fn old_install(dir: &Path) {
        std::fs::create_dir_all(dir.join("_internal")).unwrap();
        std::fs::write(dir.join(APP_EXE), b"old").unwrap();
        std::fs::write(dir.join(UNINSTALL_EXE), b"old").unwrap();
        std::fs::write(dir.join(MARKER), b"1.3.7").unwrap();
    }

    /// Updated from the default place: the new version is in …\Lumi, the old folder, its
    /// shortcuts and its entry go.
    #[test]
    fn old_install_next_to_the_new_one_is_removed() {
        let root = tempfile::tempdir().unwrap();
        let old_dir = root.path().join(APP_NAME);
        let new_dir = migrated_dir(&old_dir);
        old_install(&old_dir);
        std::fs::create_dir_all(&new_dir).unwrap();
        std::fs::write(new_dir.join(super::super::APP_EXE), b"new").unwrap();
        let link = root.path().join("学习通PLUS.lnk");
        std::fs::write(&link, b"lnk").unwrap();
        let unrelated = root.path().join("别的.lnk");
        std::fs::write(&unrelated, b"lnk").unwrap();
        let old = Old {
            registered: Some(old_dir.display().to_string()),
            default_dir: old_dir.clone(),
            shortcuts: vec![link.clone()],
        };
        let (clean, drop_entry) = cleanup_in(&new_dir, &old, Instant::now(), &|_| true);
        assert!(clean && drop_entry);
        assert!(!old_dir.exists() && !link.exists());
        assert!(new_dir.join(super::super::APP_EXE).exists() && unrelated.exists());
    }

    /// Installed into the same folder the user picked: only the old exes and marker go.
    #[test]
    fn same_folder_keeps_the_new_files() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("网课工具");
        old_install(&dir);
        std::fs::write(dir.join(super::super::APP_EXE), b"new").unwrap();
        std::fs::write(dir.join(super::super::MARKER), b"1.3.8").unwrap();
        let old = Old {
            registered: Some(dir.display().to_string()),
            default_dir: root.path().join(APP_NAME),
            shortcuts: vec![],
        };
        let (clean, drop_entry) = cleanup_in(&dir, &old, Instant::now(), &|_| true);
        assert!(clean && drop_entry);
        assert!(dir.join(super::super::APP_EXE).exists() && dir.join("_internal").exists() && dir.join(super::super::MARKER).exists());
        assert!(!dir.join(APP_EXE).exists() && !dir.join(UNINSTALL_EXE).exists() && !dir.join(MARKER).exists());
    }

    /// Never deleted: a folder without the old app's files, the folder holding the new install,
    /// and one an old copy still runs from (its entry stays until it can go).
    #[test]
    fn refuses_what_is_not_an_idle_old_install() {
        let root = tempfile::tempdir().unwrap();
        let new_dir = root.path().join("Lumi");
        std::fs::create_dir_all(&new_dir).unwrap();
        let plain = root.path().join("学习通PLUS");
        std::fs::create_dir_all(&plain).unwrap();
        std::fs::write(plain.join("笔记.txt"), b"mine").unwrap();
        let old = Old {
            registered: Some(plain.display().to_string()),
            default_dir: plain.clone(),
            shortcuts: vec![],
        };
        let (_, drop_entry) = cleanup_in(&new_dir, &old, Instant::now(), &|_| true);
        assert!(plain.join("笔记.txt").exists(), "not an install: kept");
        assert!(drop_entry, "an entry pointing at no install is stale");

        let busy = root.path().join("busy");
        old_install(&busy);
        let old = Old {
            registered: Some(busy.display().to_string()),
            default_dir: plain.clone(),
            shortcuts: vec![],
        };
        let (clean, drop_entry) = cleanup_in(&new_dir, &old, Instant::now(), &|_| false);
        assert!(
            !clean && !drop_entry && busy.join(APP_EXE).exists(),
            "an old copy is running: later"
        );

        let outer = root.path().join("outer");
        old_install(&outer);
        let inner = outer.join("Lumi");
        std::fs::create_dir_all(&inner).unwrap();
        let old = Old {
            registered: Some(outer.display().to_string()),
            default_dir: plain,
            shortcuts: vec![],
        };
        let (clean, _) = cleanup_in(&inner, &old, Instant::now(), &|_| true);
        assert!(!clean && outer.join(APP_EXE).exists(), "the new install is inside it");
    }
}
