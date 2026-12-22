//! Linux and macOS desktop: where the data key of `secret.rs` comes from. Every process that reads or writes
//! account data (the window, each task process, `lumi --cli`) calls [`load`] once at start.
//!
//! 1. `XXTPLUS_DATA_KEY` (tests) wins.
//! 2. `data.key` in the data folder, when it exists (0600, folder 0700).
//! 3. Otherwise the Secret Service of the desktop (GNOME Keyring, KWallet): the key stored there,
//!    or a new one stored there.
//! 4. No Secret Service (a server, an AI agent's virtual machine, SSH without a session bus): a
//!    new `data.key`.
//!
//! macOS always uses `data.key`: Lumi is signed ad hoc there, and the login keychain would ask the
//! user again after every update and hot fix (each has another signature).
//!
//! Once `data.key` exists it is always used, so a start without the keyring later never forks the
//! key. A value that was encrypted with the keyring's key and cannot be read now reads as empty
//! (the account is entered again), never as plain text: on Linux nothing is saved unencrypted.

use std::path::Path;
use std::time::Duration;

pub const KEY_FILE: &str = "data.key";
/// Skip the Secret Service (tests, or a user who wants the key file).
pub const NO_KEYRING_ENV: &str = "XXTPLUS_NO_KEYRING";
const LABEL: &str = "Lumi 课光 数据密钥";
const ATTRIBUTES: [(&str, &str); 2] = [("application", "lumi"), ("purpose", "data-key")];
/// A Secret Service that never answers (activation hanging) must not hold the start up.
const KEYRING_PATIENCE: Duration = Duration::from_secs(8);

/// Load this process's key; returns where it came from: "env", "file" or "keyring".
pub fn load(data_dir: &Path) -> Result<&'static str, String> {
    if std::env::var(crate::secret::KEY_ENV).is_ok_and(|v| !v.trim().is_empty()) {
        return Ok("env");
    }
    let file = data_dir.join(KEY_FILE);
    if let Some(key) = read_file(&file)? {
        crate::secret::set_data_key(&hex::encode(key));
        return Ok("file");
    }
    if std::env::var_os(NO_KEYRING_ENV).is_none() {
        if let Some(key) = keyring_with_patience() {
            crate::secret::set_data_key(&hex::encode(key));
            return Ok("keyring");
        }
    }
    let key = create_file(data_dir, &file)?;
    crate::secret::set_data_key(&hex::encode(key));
    Ok("file")
}

/// The key in `data.key`; None when there is no such file. A damaged file is an error (it is
/// never replaced: the values it encrypted would be lost for good).
pub fn read_file(file: &Path) -> Result<Option<[u8; 32]>, String> {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    let key: [u8; 32] = hex::decode(text.trim())
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| format!("{} is damaged", file.display()))?;
    restrict(file, 0o600);
    Ok(Some(key))
}

/// A new random key in `data.key`, readable by this user only.
pub fn create_file(data_dir: &Path, file: &Path) -> Result<[u8; 32], String> {
    use std::io::Write;
    let err = |e: std::io::Error| format!("{}: {e}", file.display());
    std::fs::create_dir_all(data_dir).map_err(err)?;
    restrict(data_dir, 0o700);
    let key: [u8; 32] = rand::random();
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.open(file) {
        Ok(mut f) => {
            f.write_all(hex::encode(key).as_bytes()).map_err(err)?;
            f.sync_all().map_err(err)?;
            Ok(key)
        }
        // another process (a task started at the same moment) made it first: use that one
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => read_file(file)?.ok_or_else(|| format!("{} vanished", file.display())),
        Err(e) => Err(err(e)),
    }
}

fn restrict(path: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            if meta.permissions().mode() & 0o777 != mode {
                let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode));
            }
        }
    }
    #[cfg(not(unix))]
    let _ = (path, mode);
}

fn keyring_with_patience() -> Option<[u8; 32]> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(keyring());
    });
    rx.recv_timeout(KEYRING_PATIENCE).ok().flatten()
}

/// The key stored in the default collection, or a new one stored there. None when there is no
/// Secret Service or it refused (locked and the user cancelled the unlock).
#[cfg(all(target_os = "linux", not(target_env = "ohos")))]
fn keyring() -> Option<[u8; 32]> {
    use secret_service::blocking::SecretService;
    use secret_service::EncryptionType;
    use std::collections::HashMap;
    let ss = SecretService::connect(EncryptionType::Dh).ok()?;
    let collection = ss.get_default_collection().ok()?;
    collection.ensure_unlocked().ok()?;
    let attributes: HashMap<&str, &str> = ATTRIBUTES.into_iter().collect();
    if let Some(item) = collection.search_items(attributes.clone()).ok()?.first() {
        let secret = item.get_secret().ok()?;
        return hex::decode(String::from_utf8_lossy(&secret).trim())
            .ok()
            .and_then(|b| b.try_into().ok());
    }
    let key: [u8; 32] = rand::random();
    collection
        .create_item(LABEL, attributes, hex::encode(key).as_bytes(), true, "text/plain")
        .ok()?;
    Some(key)
}

#[cfg(not(all(target_os = "linux", not(target_env = "ohos"))))]
fn keyring() -> Option<[u8; 32]> {
    let _ = (LABEL, ATTRIBUTES);
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_file_is_made_once_and_kept() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("Lumi");
        let file = data.join(KEY_FILE);
        assert_eq!(read_file(&file).unwrap(), None);
        let key = create_file(&data, &file).unwrap();
        assert_eq!(read_file(&file).unwrap(), Some(key));
        // a second creation (two processes at once) gives the same key
        assert_eq!(create_file(&data, &file).unwrap(), key);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
            assert_eq!(std::fs::metadata(&data).unwrap().permissions().mode() & 0o777, 0o700);
            // loosened by hand: tightened again when read
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
            read_file(&file).unwrap();
            assert_eq!(std::fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }

    #[test]
    fn a_damaged_key_file_is_an_error_and_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(KEY_FILE);
        std::fs::write(&file, "not a key").unwrap();
        assert!(read_file(&file).is_err());
        assert!(create_file(dir.path(), &file).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "not a key");
    }
}
