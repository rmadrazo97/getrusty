//! Saving and loading history and settings in a data directory.
//!
//! - History: `history.json`, `{"version": 1, "items": [...]}`.
//! - Settings: `settings.json`.
//! - Writes are atomic: a temp file in the same folder, then a rename.
//! - A missing file gives an empty history or default settings.
//! - A file that does not parse is moved aside to `<name>.corrupt` (or `<name>.corrupt.1`,
//!   `.2`, ... when that exists, so an older backup is never overwritten) and the app starts
//!   empty.
//! - When a history file does not parse and cannot be moved aside, it is left in place and
//!   saving history is blocked, as for an unreadable file: a save would overwrite the only copy.
//!   Each save retries the load (and so the move) first.
//! - A history file that exists but cannot be read (any error other than not-found) is left
//!   untouched, and saving history is blocked until a later load succeeds; each save retries
//!   the load first and merges what it finds.
//! - On Unix the data folder is created with mode 0700 and files with mode 0600.
//!
//! Everything stays on this machine; nothing here does network I/O.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::history::{History, Item};
use crate::settings::Settings;

pub const HISTORY_FILE: &str = "history.json";
pub const SETTINGS_FILE: &str = "settings.json";
pub const HISTORY_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct HistoryFile {
    version: u32,
    items: Vec<Item>,
}

#[derive(Serialize)]
struct HistoryFileRef<'a> {
    version: u32,
    items: &'a [Item],
}

/// What happened when a file was loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadStatus {
    Loaded,
    Missing,
    /// The file did not parse and was moved aside to this path.
    Corrupt(PathBuf),
    /// The file did not parse and could not be moved aside (the error text). It was left
    /// untouched.
    CorruptNotMoved(String),
    /// The file exists but could not be read (the error text). It was left untouched.
    Unreadable(String),
}

/// Files in one data directory.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
    /// Set while the history file could not be read, or did not parse and could not be moved
    /// aside: saving would overwrite it.
    history_blocked: bool,
    /// Moves a file that does not parse aside (`fs::rename`; replaced in tests).
    move_aside: fn(&Path, &Path) -> io::Result<()>,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            history_blocked: false,
            move_aside: rename,
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn history_path(&self) -> PathBuf {
        self.dir.join(HISTORY_FILE)
    }

    pub fn settings_path(&self) -> PathBuf {
        self.dir.join(SETTINGS_FILE)
    }

    /// True while saving history is blocked because the history file could not be read, or
    /// did not parse and could not be moved aside.
    pub fn history_blocked(&self) -> bool {
        self.history_blocked
    }

    /// Load the history, keeping at most `limit` unpinned items. If the file cannot be read,
    /// the history is empty and saving it is blocked until a load succeeds.
    pub fn load_history(&mut self, limit: usize) -> (History, LoadStatus) {
        let (items, status) = self.load_history_items();
        (History::from_items(items, limit), status)
    }

    fn load_history_items(&mut self) -> (Vec<Item>, LoadStatus) {
        let (file, status) = load_json::<HistoryFile>(
            &self.history_path(),
            |f| f.version == HISTORY_VERSION,
            self.move_aside,
        );
        self.history_blocked = matches!(
            status,
            LoadStatus::Unreadable(_) | LoadStatus::CorruptNotMoved(_)
        );
        (file.map(|f| f.items).unwrap_or_default(), status)
    }

    /// Save the history. While saving is blocked, the load is retried first: if it still
    /// fails, nothing is written and an error is returned; if it succeeds, the loaded items are
    /// merged into `history` and the result is saved.
    pub fn save_history(&mut self, history: &mut History) -> io::Result<()> {
        if self.history_blocked {
            let (items, status) = self.load_history_items();
            match status {
                LoadStatus::Unreadable(e) => {
                    return Err(io::Error::other(format!(
                        "{} cannot be read ({e}); not saving over it",
                        self.history_path().display()
                    )));
                }
                LoadStatus::CorruptNotMoved(e) => {
                    return Err(io::Error::other(format!(
                        "{} did not parse and cannot be moved aside ({e}); not saving over it",
                        self.history_path().display()
                    )));
                }
                _ => {}
            }
            history.merge_saved(items);
        }
        let file = HistoryFileRef {
            version: HISTORY_VERSION,
            items: history.items(),
        };
        write_json(&self.history_path(), &file)
    }

    pub fn load_settings(&self) -> (Settings, LoadStatus) {
        let (settings, status) = load_json::<Settings>(&self.settings_path(), |_| true, rename);
        let mut settings = settings.unwrap_or_default();
        settings.history_limit = settings.effective_limit();
        (settings, status)
    }

    pub fn save_settings(&self, settings: &Settings) -> io::Result<()> {
        write_json(&self.settings_path(), settings)
    }
}

fn rename(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

fn load_json<T: DeserializeOwned>(
    path: &Path,
    valid: impl Fn(&T) -> bool,
    move_aside: fn(&Path, &Path) -> io::Result<()>,
) -> (Option<T>, LoadStatus) {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (None, LoadStatus::Missing),
        Err(e) => {
            eprintln!("maccy-alternative: cannot read {}: {e}", path.display());
            return (None, LoadStatus::Unreadable(e.to_string()));
        }
    };
    match serde_json::from_slice::<T>(&bytes) {
        Ok(value) if valid(&value) => (Some(value), LoadStatus::Loaded),
        _ => {
            let aside = free_corrupt_path(path);
            if let Err(e) = move_aside(path, &aside) {
                eprintln!(
                    "maccy-alternative: {} did not parse and cannot be moved aside: {e}",
                    path.display()
                );
                return (None, LoadStatus::CorruptNotMoved(e.to_string()));
            }
            eprintln!(
                "maccy-alternative: {} did not parse; moved to {}",
                path.display(),
                aside.display()
            );
            (None, LoadStatus::Corrupt(aside))
        }
    }
}

/// `<path>.corrupt`, or `<path>.corrupt.<n>` with the first `n` not taken, so an existing
/// backup is never overwritten.
fn free_corrupt_path(path: &Path) -> PathBuf {
    let mut base = path.as_os_str().to_owned();
    base.push(".corrupt");
    let base = PathBuf::from(base);
    let mut candidate = base.clone();
    let mut n = 1u32;
    while fs::symlink_metadata(&candidate).is_ok() {
        let mut next = base.as_os_str().to_owned();
        next.push(format!(".{n}"));
        candidate = PathBuf::from(next);
        n += 1;
    }
    candidate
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

/// Create a fresh temp file at `path` (replacing a stale one); on Unix with mode 0600.
fn create_private_file(path: &Path) -> io::Result<fs::File> {
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

fn write_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no folder"))?;
    create_private_dir(dir)?;
    let bytes = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        let mut f = create_private_file(&tmp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Offer;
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
                "maccy-alternative-test-{}-{}-{nanos}",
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

    #[test]
    fn missing_files_give_empty_history_and_defaults() {
        let tmp = TempDir::new();
        let mut store = Store::new(tmp.0.join("not-yet"));
        let (h, status) = store.load_history(200);
        assert!(h.is_empty());
        assert_eq!(status, LoadStatus::Missing);
        let (s, status) = store.load_settings();
        assert_eq!(s, Settings::default());
        assert_eq!(status, LoadStatus::Missing);
    }

    #[test]
    fn save_then_load_gives_equal_history_and_settings() {
        let tmp = TempDir::new();
        let mut store = Store::new(tmp.0.join("data"));
        let mut h = History::new(50);
        for (n, t) in ["one", "two", "Three", "four"].iter().enumerate() {
            h.offer(Offer::text(*t), 100 + n as u64);
        }
        let two = h.items().iter().find(|i| i.text == "two").unwrap().id;
        h.pin(two);
        store.save_history(&mut h).unwrap();
        let settings = Settings {
            history_limit: 50,
            auto_paste: true,
        };
        store.save_settings(&settings).unwrap();

        let (loaded, status) = store.load_history(50);
        assert_eq!(status, LoadStatus::Loaded);
        assert_eq!(loaded.items(), h.items());
        let (loaded_settings, status) = store.load_settings();
        assert_eq!(status, LoadStatus::Loaded);
        assert_eq!(loaded_settings, settings);

        let raw: serde_json::Value =
            serde_json::from_slice(&fs::read(store.history_path()).unwrap()).unwrap();
        assert_eq!(raw["version"], 1);
        assert_eq!(raw["items"].as_array().unwrap().len(), 4);
        assert!(!store.history_path().with_extension("json.tmp").exists());
    }

    #[test]
    fn corrupt_history_loads_empty_and_is_renamed() {
        let tmp = TempDir::new();
        let mut store = Store::new(&tmp.0);
        fs::write(store.history_path(), b"{not json").unwrap();
        let (mut h, status) = store.load_history(200);
        assert!(h.is_empty());
        let aside = tmp.0.join("history.json.corrupt");
        assert_eq!(status, LoadStatus::Corrupt(aside.clone()));
        assert!(aside.exists());
        assert!(!store.history_path().exists());
        // Saving again works after recovery.
        store.save_history(&mut h).unwrap();
        assert_eq!(store.load_history(200).1, LoadStatus::Loaded);
    }

    #[test]
    fn unknown_history_version_is_treated_as_corrupt() {
        let tmp = TempDir::new();
        let mut store = Store::new(&tmp.0);
        fs::write(store.history_path(), b"{\"version\": 99, \"items\": []}").unwrap();
        let (_, status) = store.load_history(200);
        assert!(matches!(status, LoadStatus::Corrupt(_)));
    }

    #[test]
    fn corrupt_settings_load_defaults_and_are_renamed() {
        let tmp = TempDir::new();
        let store = Store::new(&tmp.0);
        fs::write(store.settings_path(), b"[1, 2").unwrap();
        let (s, status) = store.load_settings();
        assert_eq!(s, Settings::default());
        assert!(matches!(status, LoadStatus::Corrupt(_)));
        assert!(tmp.0.join("settings.json.corrupt").exists());
    }

    #[test]
    fn loaded_settings_limit_is_clamped() {
        let tmp = TempDir::new();
        let store = Store::new(&tmp.0);
        fs::write(store.settings_path(), b"{\"history_limit\": 0}").unwrap();
        assert_eq!(store.load_settings().0.history_limit, 1);
    }

    #[test]
    fn loading_applies_the_limit() {
        let tmp = TempDir::new();
        let mut store = Store::new(&tmp.0);
        let mut h = History::new(100);
        for n in 0..10 {
            h.offer(Offer::text(format!("t{n}")), n);
        }
        store.save_history(&mut h).unwrap();
        let (loaded, _) = store.load_history(3);
        let texts: Vec<_> = loaded.items().iter().map(|i| i.text.as_str()).collect();
        assert_eq!(texts, ["t9", "t8", "t7"]);
    }

    #[test]
    fn second_corrupt_file_does_not_overwrite_the_first_backup() {
        let tmp = TempDir::new();
        let mut store = Store::new(&tmp.0);
        fs::write(store.history_path(), b"first bad").unwrap();
        let (_, status) = store.load_history(200);
        let first = tmp.0.join("history.json.corrupt");
        assert_eq!(status, LoadStatus::Corrupt(first.clone()));

        fs::write(store.history_path(), b"second bad").unwrap();
        let (_, status) = store.load_history(200);
        let second = tmp.0.join("history.json.corrupt.1");
        assert_eq!(status, LoadStatus::Corrupt(second.clone()));
        assert_eq!(fs::read(&first).unwrap(), b"first bad");
        assert_eq!(fs::read(&second).unwrap(), b"second bad");

        fs::write(store.history_path(), b"third bad").unwrap();
        let (_, status) = store.load_history(200);
        assert_eq!(
            status,
            LoadStatus::Corrupt(tmp.0.join("history.json.corrupt.2"))
        );
        assert_eq!(fs::read(&first).unwrap(), b"first bad");
    }

    #[test]
    fn unreadable_history_is_left_alone_and_blocks_saves_until_a_load_works() {
        let tmp = TempDir::new();
        let mut store = Store::new(&tmp.0);
        // A folder where the file should be: reading it fails, and not with "not found".
        let path = store.history_path();
        fs::create_dir(&path).unwrap();
        fs::write(path.join("keep"), b"untouched").unwrap();

        let (mut h, status) = store.load_history(200);
        assert!(matches!(status, LoadStatus::Unreadable(_)), "{status:?}");
        assert!(h.is_empty());
        assert!(store.history_blocked());

        h.offer(Offer::text("new"), 50);
        assert!(store.save_history(&mut h).is_err());
        assert!(store.history_blocked());
        assert!(path.is_dir(), "history.json is unchanged");
        assert_eq!(fs::read(path.join("keep")).unwrap(), b"untouched");
        assert!(
            !tmp.0.join("history.json.tmp").exists(),
            "nothing was written"
        );
        assert!(!tmp.0.join("history.json.corrupt").exists());

        // The file becomes readable: the next save retries the load and keeps both.
        fs::remove_dir_all(&path).unwrap();
        let mut old = History::new(200);
        old.offer(Offer::text("saved"), 10);
        Store::new(&tmp.0).save_history(&mut old).unwrap();

        store.save_history(&mut h).unwrap();
        assert!(!store.history_blocked());
        let texts: Vec<_> = h.items().iter().map(|i| i.text.as_str()).collect();
        assert_eq!(texts, ["new", "saved"]);
        let (loaded, status) = store.load_history(200);
        assert_eq!(status, LoadStatus::Loaded);
        assert_eq!(loaded.items(), h.items());
    }

    fn failing_move(_: &Path, _: &Path) -> io::Result<()> {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "move refused",
        ))
    }

    #[test]
    fn corrupt_history_that_cannot_be_moved_aside_is_never_overwritten() {
        let tmp = TempDir::new();
        let mut store = Store::new(&tmp.0);
        store.move_aside = failing_move;
        let path = store.history_path();
        fs::write(&path, b"{not json, but the only copy").unwrap();

        let (mut h, status) = store.load_history(200);
        assert!(
            matches!(status, LoadStatus::CorruptNotMoved(_)),
            "{status:?}"
        );
        assert!(h.is_empty());
        assert!(store.history_blocked());

        h.offer(Offer::text("new"), 50);
        let err = store.save_history(&mut h).unwrap_err();
        assert!(err.to_string().contains("not saving over it"), "{err}");
        assert!(store.history_blocked());
        assert_eq!(fs::read(&path).unwrap(), b"{not json, but the only copy");
        assert!(
            !tmp.0.join("history.json.tmp").exists(),
            "nothing was written"
        );
        assert!(!tmp.0.join("history.json.corrupt").exists());
    }

    #[test]
    fn failed_move_aside_is_retried_on_the_next_save() {
        let tmp = TempDir::new();
        let mut store = Store::new(&tmp.0);
        store.move_aside = failing_move;
        let path = store.history_path();
        fs::write(&path, b"bad bytes").unwrap();
        let (mut h, _) = store.load_history(200);
        h.offer(Offer::text("new"), 50);
        assert!(store.save_history(&mut h).is_err());
        assert!(store.save_history(&mut h).is_err(), "still blocked");
        assert_eq!(fs::read(&path).unwrap(), b"bad bytes");

        // The move works again: the next save moves the file aside first, then saves.
        store.move_aside = rename;
        store.save_history(&mut h).unwrap();
        assert!(!store.history_blocked());
        let aside = tmp.0.join("history.json.corrupt");
        assert_eq!(fs::read(&aside).unwrap(), b"bad bytes");
        let (loaded, status) = store.load_history(200);
        assert_eq!(status, LoadStatus::Loaded);
        let texts: Vec<_> = loaded.items().iter().map(|i| i.text.as_str()).collect();
        assert_eq!(texts, ["new"]);
    }

    #[test]
    fn missing_history_does_not_block_saves() {
        let tmp = TempDir::new();
        let mut store = Store::new(&tmp.0);
        let (mut h, _) = store.load_history(200);
        assert!(!store.history_blocked());
        store.save_history(&mut h).unwrap();
        assert!(store.history_path().is_file());
    }

    #[cfg(unix)]
    #[test]
    fn data_folder_is_0700_and_temp_file_is_0600() {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o777;

        let tmp = TempDir::new();
        let dir = tmp.0.join("a").join("data");
        let mut store = Store::new(&dir);
        let mut h = History::new(10);
        h.offer(Offer::text("secret"), 1);
        store.save_history(&mut h).unwrap();
        assert_eq!(mode(&dir), 0o700);
        assert_eq!(mode(&tmp.0.join("a")), 0o700);
        // history.json is the renamed temp file.
        assert_eq!(mode(&store.history_path()), 0o600);

        // The temp file itself, also when a stale one with wider permissions is in the way.
        let stale = dir.join("history.json.tmp");
        fs::write(&stale, b"stale").unwrap();
        fs::set_permissions(&stale, fs::Permissions::from_mode(0o644)).unwrap();
        drop(create_private_file(&stale).unwrap());
        assert_eq!(mode(&stale), 0o600);
        assert_eq!(fs::read(&stale).unwrap(), b"");
    }
}
