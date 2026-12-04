//! Saving and loading history and settings in a data directory.
//!
//! - History: `history.json`, `{"version": 1, "items": [...]}`.
//! - Settings: `settings.json`.
//! - Writes are atomic: a temp file in the same folder, then a rename.
//! - A missing file gives an empty history or default settings.
//! - A file that does not parse is renamed to `<name>.corrupt` and the app starts empty.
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
}

/// Files in one data directory.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

impl Store {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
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

    /// Load the history, keeping at most `limit` unpinned items.
    pub fn load_history(&self, limit: usize) -> (History, LoadStatus) {
        let (file, status) =
            load_json::<HistoryFile>(&self.history_path(), |f| f.version == HISTORY_VERSION);
        let items = file.map(|f| f.items).unwrap_or_default();
        (History::from_items(items, limit), status)
    }

    pub fn save_history(&self, history: &History) -> io::Result<()> {
        let file = HistoryFileRef {
            version: HISTORY_VERSION,
            items: history.items(),
        };
        write_json(&self.history_path(), &file)
    }

    pub fn load_settings(&self) -> (Settings, LoadStatus) {
        let (settings, status) = load_json::<Settings>(&self.settings_path(), |_| true);
        let mut settings = settings.unwrap_or_default();
        settings.history_limit = settings.effective_limit();
        (settings, status)
    }

    pub fn save_settings(&self, settings: &Settings) -> io::Result<()> {
        write_json(&self.settings_path(), settings)
    }
}

fn load_json<T: DeserializeOwned>(
    path: &Path,
    valid: impl Fn(&T) -> bool,
) -> (Option<T>, LoadStatus) {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (None, LoadStatus::Missing),
        Err(e) => {
            eprintln!("maccy-alternative: cannot read {}: {e}", path.display());
            return (None, LoadStatus::Missing);
        }
    };
    match serde_json::from_slice::<T>(&bytes) {
        Ok(value) if valid(&value) => (Some(value), LoadStatus::Loaded),
        _ => {
            let mut aside = path.as_os_str().to_owned();
            aside.push(".corrupt");
            let aside = PathBuf::from(aside);
            if let Err(e) = fs::rename(path, &aside) {
                eprintln!(
                    "maccy-alternative: cannot move {} aside: {e}",
                    path.display()
                );
            } else {
                eprintln!(
                    "maccy-alternative: {} did not parse; moved to {}",
                    path.display(),
                    aside.display()
                );
            }
            (None, LoadStatus::Corrupt(aside))
        }
    }
}

fn write_json<T: Serialize + ?Sized>(path: &Path, value: &T) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "path has no folder"))?;
    fs::create_dir_all(dir)?;
    let bytes = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        let mut f = fs::File::create(&tmp)?;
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
        let store = Store::new(tmp.0.join("not-yet"));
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
        let store = Store::new(tmp.0.join("data"));
        let mut h = History::new(50);
        for (n, t) in ["one", "two", "Three", "four"].iter().enumerate() {
            h.offer(Offer::text(*t), 100 + n as u64);
        }
        let two = h.items().iter().find(|i| i.text == "two").unwrap().id;
        h.pin(two);
        store.save_history(&h).unwrap();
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
        let store = Store::new(&tmp.0);
        fs::write(store.history_path(), b"{not json").unwrap();
        let (h, status) = store.load_history(200);
        assert!(h.is_empty());
        let aside = tmp.0.join("history.json.corrupt");
        assert_eq!(status, LoadStatus::Corrupt(aside.clone()));
        assert!(aside.exists());
        assert!(!store.history_path().exists());
        // Saving again works after recovery.
        store.save_history(&h).unwrap();
        assert_eq!(store.load_history(200).1, LoadStatus::Loaded);
    }

    #[test]
    fn unknown_history_version_is_treated_as_corrupt() {
        let tmp = TempDir::new();
        let store = Store::new(&tmp.0);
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
        let store = Store::new(&tmp.0);
        let mut h = History::new(100);
        for n in 0..10 {
            h.offer(Offer::text(format!("t{n}")), n);
        }
        store.save_history(&h).unwrap();
        let (loaded, _) = store.load_history(3);
        let texts: Vec<_> = loaded.items().iter().map(|i| i.text.as_str()).collect();
        assert_eq!(texts, ["t9", "t8", "t7"]);
    }
}
