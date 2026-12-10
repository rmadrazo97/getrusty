//! One-time move of user data from the app's earlier data folder.
//!
//! Before version 0.2.0 the app kept its data under the application name
//! [`OLD_APP_ID`]. On first start, if the current data folder has no `history.json` and the
//! old folder does, `settings.json` and `history.json` are copied across:
//!
//! - A file that already exists in the new folder is never overwritten.
//! - The old folder and its files are left as they are.
//! - On Unix the new folder is created with mode 0700 and the copies get mode 0600.
//! - An error copying one file does not stop the other copy; the first error is reported.
//! - Each copy is written to a temporary file in the new folder (the target name plus
//!   [`TEMP_SUFFIX`]), flushed to disk and then moved into place without overwriting: the move
//!   fails if the target already exists, and an existing target is left as it is. Stale
//!   temporary files left by a run that was killed are deleted on start, so a copy cut short
//!   never leaves a half-written file and is retried.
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
/// Stale temporary files in `new` from an earlier run are deleted first, whatever else happens.
/// An error copying one file does not stop the other copy; the first error is returned.
pub fn migrate(old: &Path, new: &Path) -> io::Result<Migration> {
    remove_stale_temp_files(new)?;
    if exists(&new.join(HISTORY_FILE)) {
        return Ok(Migration::NotNeeded);
    }
    if !exists(&old.join(HISTORY_FILE)) {
        return Ok(Migration::NoOldData);
    }
    create_private_dir(new)?;
    let mut copied = Vec::new();
    let mut first_error = None;
    for name in [SETTINGS_FILE, HISTORY_FILE] {
        let from = old.join(name);
        let to = new.join(name);
        if exists(&to) || !exists(&from) {
            continue;
        }
        match copy_new_private(&from, &to) {
            Ok(true) => copied.push(name),
            Ok(false) => {}
            Err(e) => {
                first_error.get_or_insert_with(|| {
                    io::Error::new(e.kind(), format!("{}: {e}", from.display()))
                });
            }
        }
    }
    match first_error {
        Some(e) => Err(e),
        None => Ok(Migration::Copied(copied)),
    }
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

/// Suffix of the temporary file a copy is written to before it is moved into place.
pub const TEMP_SUFFIX: &str = ".migrate-tmp";

/// The temporary file for a copy to `to`, in the same folder.
fn temp_path(to: &Path) -> PathBuf {
    let mut name = to.file_name().unwrap_or_default().to_os_string();
    name.push(TEMP_SUFFIX);
    to.with_file_name(name)
}

/// Delete the temporary files an earlier, interrupted migration may have left in `new`.
fn remove_stale_temp_files(new: &Path) -> io::Result<()> {
    for name in [SETTINGS_FILE, HISTORY_FILE] {
        match fs::remove_file(temp_path(&new.join(name))) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// Copy `from` to `to` without ever overwriting `to`; on Unix the copy gets mode 0600.
///
/// The bytes go to a temporary file next to `to`, which is flushed to disk and then linked
/// into place; the link fails if `to` exists. Returns `Ok(false)`, leaving `to` as it is, when
/// `to` already exists. The temporary file is removed in every case.
fn copy_new_private(from: &Path, to: &Path) -> io::Result<bool> {
    let mut source = fs::File::open(from)?;
    let tmp = temp_path(to);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut dest = options.open(&tmp)?;
    let written = io::copy(&mut source, &mut dest).and_then(|_| dest.sync_all());
    drop(dest);
    let moved = written.and_then(|()| fs::hard_link(&tmp, to));
    let _ = fs::remove_file(&tmp);
    match moved {
        Ok(()) => {
            sync_parent(to);
            Ok(true)
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e),
    }
}

/// Flush the folder entry of `path` to disk where the system allows it (Unix).
fn sync_parent(path: &Path) {
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        let _ = fs::File::open(dir).and_then(|d| d.sync_all());
    }
    #[cfg(not(unix))]
    let _ = path;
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
        assert!(!copy_new_private(&from, &to).unwrap());
        assert_eq!(read(&to), "new");
        assert!(!exists(&temp_path(&to)));
    }

    #[test]
    fn a_copy_lands_in_full_and_leaves_no_temporary_file() {
        let tmp = TempDir::new();
        let from = tmp.0.join("from");
        let to = tmp.0.join("to");
        fs::write(&from, HISTORY).unwrap();
        assert!(copy_new_private(&from, &to).unwrap());
        assert_eq!(read(&to), HISTORY);
        assert!(!exists(&temp_path(&to)));
    }

    #[test]
    fn the_temporary_file_sits_next_to_the_target() {
        let to = Path::new("dir").join(HISTORY_FILE);
        assert_eq!(
            temp_path(&to),
            Path::new("dir").join(format!("{HISTORY_FILE}{TEMP_SUFFIX}"))
        );
    }

    #[test]
    fn a_settings_error_does_not_stop_the_history_copy() {
        let tmp = TempDir::new();
        let old = old_with_both(&tmp);
        // A folder where the settings file should be cannot be read as a file.
        fs::remove_file(old.join(SETTINGS_FILE)).unwrap();
        fs::create_dir(old.join(SETTINGS_FILE)).unwrap();
        let new = tmp.0.join("patina");
        let err = migrate(&old, &new).unwrap_err();
        let settings_path = old.join(SETTINGS_FILE).display().to_string();
        assert!(err.to_string().contains(&settings_path), "{err}");
        assert_eq!(read(&new.join(HISTORY_FILE)), HISTORY);
        assert!(!exists(&new.join(SETTINGS_FILE)));
        assert!(!exists(&temp_path(&new.join(SETTINGS_FILE))));
        assert!(!exists(&temp_path(&new.join(HISTORY_FILE))));
    }

    #[test]
    fn stale_temporary_files_are_removed_and_the_copy_is_redone_in_full() {
        let tmp = TempDir::new();
        let old = old_with_both(&tmp);
        let new = tmp.0.join("patina");
        fs::create_dir_all(&new).unwrap();
        // A run killed partway left half-written temporary files.
        fs::write(temp_path(&new.join(HISTORY_FILE)), &HISTORY[..5]).unwrap();
        fs::write(temp_path(&new.join(SETTINGS_FILE)), &SETTINGS[..5]).unwrap();
        let result = migrate(&old, &new).unwrap();
        assert_eq!(result, Migration::Copied(vec![SETTINGS_FILE, HISTORY_FILE]));
        assert_eq!(read(&new.join(HISTORY_FILE)), HISTORY);
        assert_eq!(read(&new.join(SETTINGS_FILE)), SETTINGS);
        assert!(!exists(&temp_path(&new.join(HISTORY_FILE))));
        assert!(!exists(&temp_path(&new.join(SETTINGS_FILE))));
    }

    #[test]
    fn stale_temporary_files_are_removed_even_when_no_copy_is_needed() {
        let tmp = TempDir::new();
        let old = old_with_both(&tmp);
        let new = tmp.0.join("patina");
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join(HISTORY_FILE), "new history").unwrap();
        fs::write(temp_path(&new.join(SETTINGS_FILE)), "half").unwrap();
        assert_eq!(migrate(&old, &new).unwrap(), Migration::NotNeeded);
        assert!(!exists(&temp_path(&new.join(SETTINGS_FILE))));
        assert_eq!(read(&new.join(HISTORY_FILE)), "new history");
    }

    #[test]
    fn a_stale_temporary_path_that_cannot_be_removed_is_reported() {
        let tmp = TempDir::new();
        let old = old_with_both(&tmp);
        let new = tmp.0.join("patina");
        // A folder in the temporary file's place cannot be removed as a file.
        fs::create_dir_all(temp_path(&new.join(HISTORY_FILE))).unwrap();
        assert!(migrate(&old, &new).is_err());
        assert!(!exists(&new.join(HISTORY_FILE)));
    }

    #[test]
    fn a_failed_copy_reports_the_error_and_writes_nothing() {
        let tmp = TempDir::new();
        let to = tmp.0.join("to");
        assert!(copy_new_private(&tmp.0.join("missing"), &to).is_err());
        assert!(!exists(&to));
        assert!(!exists(&temp_path(&to)));
    }

    #[test]
    fn a_failed_read_removes_the_temporary_file() {
        let tmp = TempDir::new();
        // A folder opens on Unix but cannot be read as a file.
        let from = tmp.0.join("folder");
        fs::create_dir(&from).unwrap();
        let to = tmp.0.join("to");
        assert!(copy_new_private(&from, &to).is_err());
        assert!(!exists(&to));
        assert!(!exists(&temp_path(&to)));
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
        let before = snapshot(&old);
        let new = tmp.0.join("nested").join("patina");
        migrate(&old, &new).unwrap();
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&new), 0o700);
        assert_eq!(mode(&new.join(HISTORY_FILE)), 0o600);
        assert_eq!(mode(&new.join(SETTINGS_FILE)), 0o600);
        // The old folder is byte-for-byte unchanged, permissions included.
        assert_eq!(snapshot(&old), before);
        assert_eq!(mode(&old.join(HISTORY_FILE)), 0o644);
    }

    /// Every entry under `dir` with its mode and, for files, its bytes, in name order.
    #[cfg(unix)]
    fn snapshot(dir: &Path) -> Vec<(PathBuf, u32, Option<Vec<u8>>)> {
        use std::os::unix::fs::PermissionsExt;
        let mut out = vec![(
            dir.to_path_buf(),
            fs::metadata(dir).unwrap().permissions().mode(),
            None,
        )];
        let mut entries: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                out.extend(snapshot(&path));
            } else {
                let mode = fs::metadata(&path).unwrap().permissions().mode();
                out.push((path.clone(), mode, Some(fs::read(&path).unwrap())));
            }
        }
        out
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_migration_leaves_the_old_folder_unchanged_on_unix() {
        let tmp = TempDir::new();
        let old = old_with_both(&tmp);
        fs::remove_file(old.join(SETTINGS_FILE)).unwrap();
        fs::create_dir(old.join(SETTINGS_FILE)).unwrap();
        let before = snapshot(&old);
        let new = tmp.0.join("patina");
        assert!(migrate(&old, &new).is_err());
        assert_eq!(snapshot(&old), before);
    }
}
