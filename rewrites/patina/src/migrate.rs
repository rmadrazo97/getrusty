//! One-time move of user data from the app's earlier data folder (application id
//! `maccy-alternative`, same qualifier and organisation) into Patina's own folder.
//!
//! - It runs only when the new folder has no `history.json` and the old folder has one.
//! - `settings.json` is copied first and `history.json` last, so the history file in the new
//!   folder marks a finished migration; an interrupted one is retried on the next start.
//! - A file that already exists in the new folder is never overwritten.
//! - The old folder and its files are only read, never changed or removed.
//! - On Unix the new folder is created with mode 0700 and each copied file with mode 0600.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::store::{HISTORY_FILE, SETTINGS_FILE};
use crate::{ORGANIZATION, QUALIFIER};

/// The application id of the earlier data folder.
pub const OLD_APP_ID: &str = "maccy-alternative";

/// The earlier data folder, or `None` when the system gives no home folder.
pub fn old_data_dir() -> Option<PathBuf> {
    directories::ProjectDirs::from(QUALIFIER, ORGANIZATION, OLD_APP_ID)
        .map(|dirs| dirs.data_dir().to_path_buf())
}

/// What a migration did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Migration {
    /// The file names copied into the new folder, in the order they were copied.
    pub copied: Vec<&'static str>,
}

/// Copy `settings.json` and `history.json` from `old` into `new` when `new` has no history
/// and `old` has one. Returns what was copied (nothing when no migration was needed).
pub fn migrate(old: &Path, new: &Path) -> io::Result<Migration> {
    let mut done = Migration::default();
    if exists(&new.join(HISTORY_FILE))? || !old.join(HISTORY_FILE).is_file() {
        return Ok(done);
    }
    create_private_dir(new)?;
    for name in [SETTINGS_FILE, HISTORY_FILE] {
        let from = old.join(name);
        if !from.is_file() {
            continue;
        }
        if copy_new(&from, &new.join(name))? {
            done.copied.push(name);
        }
    }
    Ok(done)
}

/// Run the migration from `old` (when there is one) to `new` and say what happened, for the
/// log. Errors are reported, not returned: the app starts either way.
pub fn migrate_and_report(old: Option<&Path>, new: &Path) -> Option<String> {
    let old = old?;
    match migrate(old, new) {
        Ok(m) if m.copied.is_empty() => None,
        Ok(m) => Some(format!(
            "copied {} from {} to {}",
            m.copied.join(" and "),
            old.display(),
            new.display()
        )),
        Err(e) => Some(format!(
            "cannot copy data from {} to {}: {e}",
            old.display(),
            new.display()
        )),
    }
}

fn exists(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Create `dir` and any missing parents; on Unix, new folders get mode 0700.
fn create_private_dir(dir: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)
}

/// Copy `from` to `to` only when `to` does not exist (checked atomically by creating it); on
/// Unix the new file gets mode 0600. Returns false when `to` already existed.
fn copy_new(from: &Path, to: &Path) -> io::Result<bool> {
    let bytes = fs::read(from)?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = match options.open(to) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Ok(false),
        Err(e) => return Err(e),
    };
    let written = file.write_all(&bytes).and_then(|()| file.sync_all());
    if let Err(e) = written {
        drop(file);
        let _ = fs::remove_file(to);
        return Err(e);
    }
    Ok(true)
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
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "patina-migrate-test-{}-{}-{nanos}",
                std::process::id(),
                N.fetch_add(1, Ordering::SeqCst)
            ));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    const HISTORY: &[u8] = br#"{"version": 1, "items": []}"#;
    const SETTINGS: &[u8] = br#"{"history_limit": 50}"#;

    /// An old folder with both files, and the path of a new folder that does not exist yet.
    fn setup() -> (TempDir, PathBuf, PathBuf) {
        let tmp = TempDir::new();
        let old = tmp.0.join("old");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join(HISTORY_FILE), HISTORY).unwrap();
        fs::write(old.join(SETTINGS_FILE), SETTINGS).unwrap();
        let new = tmp.0.join("parent").join("new");
        (tmp, old, new)
    }

    #[test]
    fn old_folder_is_the_earlier_app_id_next_to_the_new_one() {
        let old = old_data_dir().expect("a data folder");
        let new = crate::data_dir().expect("a data folder");
        assert!(old.to_string_lossy().contains(OLD_APP_ID));
        assert_ne!(old, new);
    }

    #[test]
    fn copies_history_and_settings_when_the_new_folder_has_no_history() {
        let (_tmp, old, new) = setup();
        let m = migrate(&old, &new).unwrap();
        assert_eq!(m.copied, vec![SETTINGS_FILE, HISTORY_FILE]);
        assert_eq!(fs::read(new.join(HISTORY_FILE)).unwrap(), HISTORY);
        assert_eq!(fs::read(new.join(SETTINGS_FILE)).unwrap(), SETTINGS);
    }

    #[test]
    fn copied_files_load_in_the_new_store() {
        let (_tmp, old, new) = setup();
        migrate(&old, &new).unwrap();
        let mut store = crate::store::Store::new(&new);
        let (_, status) = store.load_history(200);
        assert_eq!(status, crate::store::LoadStatus::Loaded);
        let (settings, status) = store.load_settings();
        assert_eq!(status, crate::store::LoadStatus::Loaded);
        assert_eq!(settings.history_limit, 50);
    }

    #[test]
    fn copies_history_alone_when_the_old_folder_has_no_settings() {
        let (_tmp, old, new) = setup();
        fs::remove_file(old.join(SETTINGS_FILE)).unwrap();
        let m = migrate(&old, &new).unwrap();
        assert_eq!(m.copied, vec![HISTORY_FILE]);
        assert!(!new.join(SETTINGS_FILE).exists());
    }

    #[test]
    fn nothing_happens_when_the_new_folder_already_has_history() {
        let (_tmp, old, new) = setup();
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join(HISTORY_FILE), b"new history").unwrap();
        let m = migrate(&old, &new).unwrap();
        assert!(m.copied.is_empty());
        assert_eq!(fs::read(new.join(HISTORY_FILE)).unwrap(), b"new history");
        assert!(!new.join(SETTINGS_FILE).exists());
    }

    #[test]
    fn nothing_happens_when_the_old_folder_has_no_history() {
        let (_tmp, old, new) = setup();
        fs::remove_file(old.join(HISTORY_FILE)).unwrap();
        assert!(migrate(&old, &new).unwrap().copied.is_empty());
        assert!(!new.exists());

        let missing = old.join("missing");
        assert!(migrate(&missing, &new).unwrap().copied.is_empty());
        assert!(!new.exists());
    }

    #[test]
    fn existing_settings_in_the_new_folder_are_not_overwritten() {
        let (_tmp, old, new) = setup();
        fs::create_dir_all(&new).unwrap();
        fs::write(new.join(SETTINGS_FILE), b"new settings").unwrap();
        let m = migrate(&old, &new).unwrap();
        assert_eq!(m.copied, vec![HISTORY_FILE]);
        assert_eq!(fs::read(new.join(SETTINGS_FILE)).unwrap(), b"new settings");
        assert_eq!(fs::read(new.join(HISTORY_FILE)).unwrap(), HISTORY);
    }

    #[test]
    fn copy_never_replaces_an_existing_file() {
        let (_tmp, old, new) = setup();
        fs::create_dir_all(&new).unwrap();
        let to = new.join(HISTORY_FILE);
        fs::write(&to, b"keep").unwrap();
        assert!(!copy_new(&old.join(HISTORY_FILE), &to).unwrap());
        assert_eq!(fs::read(&to).unwrap(), b"keep");
    }

    #[test]
    fn old_folder_is_left_in_place() {
        let (_tmp, old, new) = setup();
        migrate(&old, &new).unwrap();
        assert_eq!(fs::read(old.join(HISTORY_FILE)).unwrap(), HISTORY);
        assert_eq!(fs::read(old.join(SETTINGS_FILE)).unwrap(), SETTINGS);
        let mut names: Vec<_> = fs::read_dir(&old)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        names.sort();
        assert_eq!(names, vec![HISTORY_FILE, SETTINGS_FILE]);
    }

    #[test]
    fn running_twice_copies_once() {
        let (_tmp, old, new) = setup();
        assert_eq!(migrate(&old, &new).unwrap().copied.len(), 2);
        fs::write(old.join(HISTORY_FILE), b"changed later").unwrap();
        assert!(migrate(&old, &new).unwrap().copied.is_empty());
        assert_eq!(fs::read(new.join(HISTORY_FILE)).unwrap(), HISTORY);
    }

    #[test]
    fn a_folder_in_the_way_of_settings_is_left_alone() {
        let (_tmp, old, new) = setup();
        // create_new reports that the folder exists, so settings are skipped.
        fs::create_dir_all(new.join(SETTINGS_FILE)).unwrap();
        let m = migrate(&old, &new).unwrap();
        assert_eq!(m.copied, vec![HISTORY_FILE]);
        assert!(new.join(SETTINGS_FILE).is_dir());
    }

    #[test]
    fn report_says_what_was_copied_or_what_failed() {
        let (tmp, old, new) = setup();
        assert_eq!(migrate_and_report(None, &new), None);
        let text = migrate_and_report(Some(&old), &new).unwrap();
        assert!(text.contains("settings.json and history.json"), "{text}");
        assert_eq!(migrate_and_report(Some(&old), &new), None);

        // The new folder cannot be created under a file.
        let blocker = tmp.0.join("file");
        fs::write(&blocker, b"x").unwrap();
        let text = migrate_and_report(Some(&old), &blocker.join("new")).unwrap();
        assert!(text.starts_with("cannot copy data from"), "{text}");
    }

    #[cfg(unix)]
    #[test]
    fn new_folder_is_0700_and_copied_files_are_0600() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let (tmp, old, new) = setup();
        fs::set_permissions(old.join(HISTORY_FILE), fs::Permissions::from_mode(0o644)).unwrap();
        fs::set_permissions(old.join(SETTINGS_FILE), fs::Permissions::from_mode(0o644)).unwrap();
        migrate(&old, &new).unwrap();
        assert_eq!(mode(&new), 0o700);
        assert_eq!(mode(&tmp.0.join("parent")), 0o700);
        assert_eq!(mode(&new.join(HISTORY_FILE)), 0o600);
        assert_eq!(mode(&new.join(SETTINGS_FILE)), 0o600);
        // The old files keep their own permissions.
        assert_eq!(mode(&old.join(HISTORY_FILE)), 0o644);
    }
}
