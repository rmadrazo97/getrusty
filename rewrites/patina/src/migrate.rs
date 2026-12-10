//! One-time move of user data from the app's earlier data folder.
//!
//! Before version 0.2.0 the app kept its data under the application name
//! [`OLD_APP_ID`]. On first start, if the current data folder has no `history.json` and the
//! old folder does, `settings.json` and `history.json` are copied across:
//!
//! - A file that already exists in the new folder is never overwritten.
//! - The old folder and its files are left as they are.
//! - On Unix the new folder is created with mode 0700 and the copies get mode 0600.
//! - `settings.json` is copied before `history.json`, so a copy cut short is finished on the
//!   next start (the new folder still has no history).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::store::{create_private_dir, HISTORY_FILE, SETTINGS_FILE};

/// The application name of the earlier data folder (same qualifier and organisation).
pub const OLD_APP_ID: &str = "maccy-alternative";

/// The earlier data folder, or `None` when the system gives no home folder.
pub fn old_data_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from(crate::QUALIFIER, crate::ORGANIZATION, OLD_APP_ID)
        .map(|dirs| dirs.data_dir().to_path_buf())
}

/// What [`migrate`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Migration {
    /// The new folder already has a history; nothing was done.
    NotNeeded,
    /// The old folder has no history; nothing was done.
    NoOldData,
    /// These files were copied into the new folder (possibly none).
    Copied(Vec<&'static str>),
}

/// Copy history and settings from `old` into `new` when `new` has no history and `old` has.
pub fn migrate(old: &Path, new: &Path) -> io::Result<Migration> {
    if exists(&new.join(HISTORY_FILE)) {
        return Ok(Migration::NotNeeded);
    }
    if !exists(&old.join(HISTORY_FILE)) {
        return Ok(Migration::NoOldData);
    }
    create_private_dir(new)?;
    let mut copied = Vec::new();
    for name in [SETTINGS_FILE, HISTORY_FILE] {
        let from = old.join(name);
        let to = new.join(name);
        if exists(&to) || !exists(&from) {
            continue;
        }
        copy_new_private(&from, &to)?;
        copied.push(name);
    }
    Ok(Migration::Copied(copied))
}

/// Copy history and settings from the earlier data folder into `new`, if needed.
pub fn migrate_from_old_folder(new: &Path) -> io::Result<Migration> {
    match old_data_dir() {
        Some(old) if old != new => migrate(&old, new),
        _ => Ok(Migration::NoOldData),
    }
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// Copy `from` to `to`, which must not exist yet; on Unix `to` gets mode 0600. A partial copy
/// is removed.
fn copy_new_private(from: &Path, to: &Path) -> io::Result<()> {
    let mut source = fs::File::open(from)?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut dest = options.open(to)?;
    let result = io::copy(&mut source, &mut dest).and_then(|_| dest.sync_all());
    if let Err(e) = result {
        drop(dest);
        let _ = fs::remove_file(to);
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A fresh, empty folder under the system temp dir, removed on drop.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static N: AtomicUsize = AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!(
                "patina-migrate-test-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::SeqCst)
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const HISTORY: &str = r#"{"version": 1, "items": []}"#;
    const SETTINGS: &str = r#"{"history_limit": 50, "auto_paste": true}"#;

    fn old_with_both(tmp: &TempDir) -> PathBuf {
        let old = tmp.0.join(OLD_APP_ID);
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join(HISTORY_FILE), HISTORY).unwrap();
        fs::write(old.join(SETTINGS_FILE), SETTINGS).unwrap();
        old
    }

    fn read(path: &Path) -> String {
        fs::read_to_string(path).unwrap()
    }

    #[test]
    fn copies_history_and_settings_into_an_empty_new_folder() {
        let tmp = TempDir::new();
        let old = old_with_both(&tmp);
        let new = tmp.0.join("patina");
        let result = migrate(&old, &new).unwrap();
        assert_eq!(result, Migration::Copied(vec![SETTINGS_FILE, HISTORY_FILE]));
        assert_eq!(read(&new.join(HISTORY_FILE)), HISTORY);
        assert_eq!(read(&new.join(SETTINGS_FILE)), SETTINGS);
    }

    #[test]
    fn copies_into_an_existing_new_folder_without_history() {
        let tmp = TempDir::new();
        let old = old_with_both(&tmp);
        let new = tmp.0.join("patina");
        fs::create_dir_all(&new).unwrap();
        let result = migrate(&old, &new).unwrap();
        assert_eq!(result, Migration::Copied(vec![SETTINGS_FILE, HISTORY_FILE]));
        assert_eq!(read(&new.join(HISTORY_FILE)), HISTORY);
    }

    #[test]
    fn copies_history_alone_when_the_old_folder_has_no_settings() {
        let tmp = TempDir::new();
        let old = old_with_both(&tmp);
        fs::remove_file(old.join(SETTINGS_FILE)).unwrap();
        let new = tmp.0.join("patina");
        let result = migrate(&old, &new).unwrap();
        assert_eq!(result, Migration::Copied(vec![HISTORY_FILE]));
        assert!(!exists(&new.join(SETTINGS_FILE)));
    }

    #[test]
    fn leaves_the_old_folder_in_place() {
        let tmp = TempDir::new();
        let old = old_with_both(&tmp);
        let new = tmp.0.join("patina");
        migrate(&old, &new).unwrap();
        assert_eq!(read(&old.join(HISTORY_FILE)), HISTORY);
        assert_eq!(read(&old.join(SETTINGS_FILE)), SETTINGS);
    }

    #[test]
    fn does_nothing_when_the_new_folder_has_history() {
        let tmp = TempDir::new();
        let old = old_with_both(&tmp);
        let new = tmp.0.join("patina");
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join(HISTORY_FILE), "new history").unwrap();
        assert_eq!(migrate(&old, &new).unwrap(), Migration::NotNeeded);
        assert_eq!(read(&new.join(HISTORY_FILE)), "new history");
        assert!(!exists(&new.join(SETTINGS_FILE)));
    }

    #[test]
    fn never_overwrites_existing_settings_in_the_new_folder() {
        let tmp = TempDir::new();
        let old = old_with_both(&tmp);
        let new = tmp.0.join("patina");
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join(SETTINGS_FILE), "new settings").unwrap();
        let result = migrate(&old, &new).unwrap();
        assert_eq!(result, Migration::Copied(vec![HISTORY_FILE]));
        assert_eq!(read(&new.join(SETTINGS_FILE)), "new settings");
        assert_eq!(read(&new.join(HISTORY_FILE)), HISTORY);
    }

    #[test]
    fn does_nothing_when_the_old_folder_has_no_history() {
        let tmp = TempDir::new();
        let old = tmp.0.join(OLD_APP_ID);
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join(SETTINGS_FILE), SETTINGS).unwrap();
        let new = tmp.0.join("patina");
        assert_eq!(migrate(&old, &new).unwrap(), Migration::NoOldData);
        assert!(!exists(&new));
    }

    #[test]
    fn does_nothing_when_there_is_no_old_folder() {
        let tmp = TempDir::new();
        let new = tmp.0.join("patina");
        assert_eq!(
            migrate(&tmp.0.join("missing"), &new).unwrap(),
            Migration::NoOldData
        );
        assert!(!exists(&new));
    }

    #[test]
    fn copy_never_replaces_an_existing_file() {
        let tmp = TempDir::new();
        let from = tmp.0.join("from");
        let to = tmp.0.join("to");
        fs::write(&from, "old").unwrap();
        fs::write(&to, "new").unwrap();
        let err = copy_new_private(&from, &to).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(read(&to), "new");
    }

    #[test]
    fn a_failed_copy_reports_the_error_and_writes_nothing() {
        let tmp = TempDir::new();
        let to = tmp.0.join("to");
        assert!(copy_new_private(&tmp.0.join("missing"), &to).is_err());
        assert!(!exists(&to));
    }

    #[test]
    fn the_old_folder_uses_the_same_qualifier_and_organisation() {
        let old = old_data_dir().expect("an old data folder");
        let new = crate::data_dir().expect("a data folder");
        let old_text = old.to_string_lossy().to_lowercase();
        assert!(old_text.contains(OLD_APP_ID), "{old_text}");
        assert_ne!(old, new);
    }

    #[test]
    fn migrating_from_the_old_folder_into_itself_does_nothing() {
        let old = old_data_dir().expect("an old data folder");
        assert_eq!(migrate_from_old_folder(&old).unwrap(), Migration::NoOldData);
    }

    #[test]
    fn migrating_into_a_fresh_folder_never_fails() {
        let tmp = TempDir::new();
        let new = tmp.0.join("patina");
        match migrate_from_old_folder(&new).unwrap() {
            Migration::NoOldData | Migration::Copied(_) => {}
            Migration::NotNeeded => panic!("a fresh folder has no history"),
        }
    }

    #[cfg(unix)]
    #[test]
    fn copies_are_owner_only_on_unix() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = TempDir::new();
        let old = old_with_both(&tmp);
        for name in [HISTORY_FILE, SETTINGS_FILE] {
            fs::set_permissions(old.join(name), fs::Permissions::from_mode(0o644)).unwrap();
        }
        let new = tmp.0.join("nested").join("patina");
        migrate(&old, &new).unwrap();
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&new), 0o700);
        assert_eq!(mode(&new.join(HISTORY_FILE)), 0o600);
        assert_eq!(mode(&new.join(SETTINGS_FILE)), 0o600);
        // The old files keep their own permissions.
        assert_eq!(mode(&old.join(HISTORY_FILE)), 0o644);
    }
}
