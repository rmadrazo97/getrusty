//! Settings (hotkey and save folder), kept as TOML in the platform config folder, and the
//! hotkey string parser. No UI calls.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Cmd+Shift+2 on macOS, Ctrl+Shift+2 elsewhere.
pub const DEFAULT_HOTKEY: &str = "CmdOrCtrl+Shift+2";
pub const FILE_NAME: &str = "settings.toml";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub hotkey: String,
    pub save_folder: PathBuf,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: DEFAULT_HOTKEY.to_string(),
            save_folder: default_save_folder(),
        }
    }
}

/// `<Pictures>/Screenshots`, or `<home>/Pictures/Screenshots` when the OS reports no Pictures
/// folder.
pub fn default_save_folder() -> PathBuf {
    let user = directories::UserDirs::new();
    let pictures = user
        .as_ref()
        .and_then(|u| u.picture_dir().map(Path::to_path_buf));
    let home = user.as_ref().map(|u| u.home_dir().to_path_buf());
    save_folder_from(pictures, home)
}

/// The default save folder from what the OS reports.
pub fn save_folder_from(pictures: Option<PathBuf>, home: Option<PathBuf>) -> PathBuf {
    match (pictures, home) {
        (Some(p), _) => p.join("Screenshots"),
        (None, Some(h)) => h.join("Pictures").join("Screenshots"),
        (None, None) => PathBuf::from("Pictures").join("Screenshots"),
    }
}

/// The user's home folder, as the OS reports it.
pub fn home_dir() -> Option<PathBuf> {
    directories::UserDirs::new().map(|u| u.home_dir().to_path_buf())
}

/// Turns a save folder typed by the user into a full path: `~` alone or a leading `~/` (also
/// `~\` on Windows) is replaced by `home`. Empty and relative folders are refused with a
/// message saying why, as are `~` paths when the home folder is unknown.
pub fn resolve_save_folder(input: &str, home: Option<&Path>) -> Result<PathBuf, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("Choose a save folder.".into());
    }
    let rest = if input == "~" {
        Some("")
    } else {
        let windows_sep = if cfg!(windows) { "~\\" } else { "~/" };
        input
            .strip_prefix("~/")
            .or_else(|| input.strip_prefix(windows_sep))
    };
    let path = match rest {
        Some(rest) => {
            let home = home.ok_or("The save folder starts with ~, but the home folder is unknown. Type the full path instead.")?;
            if rest.is_empty() {
                home.to_path_buf()
            } else {
                home.join(rest)
            }
        }
        None => PathBuf::from(input),
    };
    if !path.is_absolute() {
        return Err(format!(
            "The save folder \"{input}\" is a relative path. Type a full path, such as {}, or one starting with ~.",
            example_folder().display()
        ));
    }
    Ok(path)
}

/// An example full save folder for messages.
fn example_folder() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\Users\you\Pictures\Screenshots")
    } else {
        PathBuf::from("/home/you/Pictures/Screenshots")
    }
}

/// The app's id: its config folder (`app.getrusty.rusty-shot` on macOS) and window app id.
pub const APP_ID: &str = "rusty-shot";

/// The config folder name used before 0.2.0. Only read to migrate old settings.
const LEGACY_APP_ID: &str = "explain-and-send-screenshots-alternative";

/// `<platform config dir>/settings.toml`: `~/Library/Application Support/app.getrusty.rusty-shot/`
/// on macOS, `%APPDATA%\getrusty\rusty-shot\config\` on Windows and
/// `$XDG_CONFIG_HOME/rusty-shot/` on Linux.
pub fn config_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("app", "getrusty", APP_ID)
        .map(|d| d.config_dir().join(FILE_NAME))
}

/// Where versions before 0.2.0 kept `settings.toml`. Only read, never changed.
pub fn legacy_config_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("org", "Rusty", LEGACY_APP_ID)
        .map(|d| d.config_dir().join(FILE_NAME))
}

/// What [`migrate_settings`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Migration {
    /// The old settings were copied to the new path.
    Copied,
    /// The new path already has settings; nothing was touched.
    AlreadySet,
    /// There are no old settings to copy.
    NothingToCopy,
}

/// Suffix of the temporary file a migrated copy is written to before it is moved into place.
pub const TEMP_SUFFIX: &str = ".migrate-tmp";

/// The temporary file for a migrated copy to `new`, in the same folder.
fn temp_path(new: &Path) -> PathBuf {
    let mut name = new.file_name().unwrap_or_default().to_os_string();
    name.push(TEMP_SUFFIX);
    new.with_file_name(name)
}

/// Copies the settings file at `old` to `new` when `new` does not exist yet, creating its
/// folder (mode 0700 on Unix). Existing settings at `new` are never overwritten, and `old` is
/// left in place.
///
/// The copy is written to a temporary file next to `new` (mode 0600 on Unix), flushed to disk
/// and then moved into place without overwriting: the move fails if `new` exists, and then
/// `new` is left as it is. A stale temporary file left by an interrupted earlier run is
/// deleted first, so a copy cut short never leaves a half-written file and is retried.
pub fn migrate_settings(old: &Path, new: &Path) -> Result<Migration, String> {
    let tmp = temp_path(new);
    match std::fs::remove_file(&tmp) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("{}: {e}", tmp.display()));
        }
        _ => {}
    }
    if new.symlink_metadata().is_ok() {
        return Ok(Migration::AlreadySet);
    }
    let bytes = match std::fs::read(old) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Migration::NothingToCopy),
        Err(e) => return Err(format!("{}: {e}", old.display())),
    };
    if let Some(dir) = new.parent() {
        create_private_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    match write_new_private(&bytes, &tmp, new) {
        Ok(true) => Ok(Migration::Copied),
        Ok(false) => Ok(Migration::AlreadySet),
        Err(e) => Err(format!("{}: {e}", new.display())),
    }
}

/// Creates `dir` and its missing parents; on Unix with mode 0700.
fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)
}

/// Writes `bytes` to the new file `tmp` (mode 0600 on Unix), flushes it to disk and links it
/// to `to`. Returns `Ok(false)`, leaving `to` as it is, when `to` already exists. `tmp` is
/// removed in every case.
fn write_new_private(bytes: &[u8], tmp: &Path, to: &Path) -> std::io::Result<bool> {
    use std::io::Write;

    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(tmp)?;
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    let moved = written.and_then(|()| std::fs::hard_link(tmp, to));
    let _ = std::fs::remove_file(tmp);
    match moved {
        Ok(()) => {
            sync_parent(to);
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e),
    }
}

/// Flushes the folder entry of `path` to disk where the system allows it (Unix).
fn sync_parent(path: &Path) {
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        let _ = std::fs::File::open(dir).and_then(|d| d.sync_all());
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// Loads settings from `path`. A missing file gives the defaults; a malformed one gives the
/// defaults plus a warning to show. Unknown keys are ignored.
pub fn load_from(path: &Path) -> (Settings, Option<String>) {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (Settings::default(), None),
        Err(e) => {
            return (
                Settings::default(),
                Some(format!(
                    "Could not read {}: {e}. Using the default settings.",
                    path.display()
                )),
            );
        }
    };
    match toml::from_str::<Settings>(&text) {
        Ok(mut s) => {
            let mut warnings = Vec::new();
            let folder = s.save_folder.to_string_lossy().into_owned();
            match resolve_save_folder(&folder, home_dir().as_deref()) {
                Ok(p) => s.save_folder = p,
                Err(e) => {
                    s.save_folder = default_save_folder();
                    warnings.push(format!(
                        "{e} Found in {}; using {}.",
                        path.display(),
                        s.save_folder.display()
                    ));
                }
            }
            if let Err(e) = parse_hotkey(&s.hotkey) {
                let bad = std::mem::replace(&mut s.hotkey, DEFAULT_HOTKEY.to_string());
                warnings.push(format!(
                    "The hotkey \"{bad}\" in {} is not valid ({e}). Using {DEFAULT_HOTKEY}.",
                    path.display()
                ));
            }
            let warning = (!warnings.is_empty()).then(|| warnings.join(" "));
            (s, warning)
        }
        Err(e) => (
            Settings::default(),
            Some(format!(
                "{} is malformed ({}). Using the default settings.",
                path.display(),
                e.message()
            )),
        ),
    }
}

/// Writes settings to `path`, creating its folder.
pub fn save_to(settings: &Settings, path: &Path) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let text = toml::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// The non-modifier key of a hotkey.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotkeyKey {
    /// `'A'..='Z'`
    Letter(char),
    /// `0..=9`
    Digit(u8),
    /// `1..=12`
    F(u8),
}

/// A parsed hotkey such as `CmdOrCtrl+Shift+2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotkeySpec {
    pub cmd_or_ctrl: bool,
    pub cmd: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: HotkeyKey,
}

/// Parses and validates a hotkey: one or more of `CmdOrCtrl`, `Cmd`, `Ctrl`, `Alt`, `Shift`,
/// then one letter, digit or F1-F12, joined by `+`. Case-insensitive.
pub fn parse_hotkey(s: &str) -> Result<HotkeySpec, String> {
    let parts: Vec<&str> = s.split('+').map(str::trim).collect();
    if parts.iter().any(|p| p.is_empty()) {
        return Err("empty part; write it like CmdOrCtrl+Shift+2".into());
    }
    let (key, mods) = parts.split_last().ok_or("empty hotkey")?;
    let mut spec = HotkeySpec {
        cmd_or_ctrl: false,
        cmd: false,
        ctrl: false,
        alt: false,
        shift: false,
        key: parse_key(key)?,
    };
    if mods.is_empty() {
        return Err("needs at least one modifier (CmdOrCtrl, Cmd, Ctrl, Alt or Shift)".into());
    }
    for m in mods {
        let flag = match m.to_ascii_lowercase().as_str() {
            "cmdorctrl" | "commandorcontrol" => &mut spec.cmd_or_ctrl,
            "cmd" | "command" | "super" | "meta" => &mut spec.cmd,
            "ctrl" | "control" => &mut spec.ctrl,
            "alt" | "option" => &mut spec.alt,
            "shift" => &mut spec.shift,
            _ => return Err(format!("unknown modifier \"{m}\"")),
        };
        if *flag {
            return Err(format!("modifier \"{m}\" appears twice"));
        }
        *flag = true;
    }
    Ok(spec)
}

fn parse_key(k: &str) -> Result<HotkeyKey, String> {
    let upper = k.to_ascii_uppercase();
    let mut chars = upper.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_uppercase() => return Ok(HotkeyKey::Letter(c)),
        (Some(c), None) if c.is_ascii_digit() => return Ok(HotkeyKey::Digit(c as u8 - b'0')),
        _ => {}
    }
    if let Some(n) = upper.strip_prefix('F').and_then(|n| n.parse::<u8>().ok())
        && (1..=12).contains(&n)
    {
        return Ok(HotkeyKey::F(n));
    }
    Err(format!(
        "unknown key \"{k}\" (use a letter, a digit or F1-F12)"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_copies_old_settings_when_the_new_folder_has_none() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join(LEGACY_APP_ID).join(FILE_NAME);
        let new = dir.path().join(APP_ID).join(FILE_NAME);
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::write(&old, "hotkey = \"Alt+F9\"\n").unwrap();

        assert_eq!(migrate_settings(&old, &new), Ok(Migration::Copied));
        assert_eq!(
            std::fs::read_to_string(&new).unwrap(),
            "hotkey = \"Alt+F9\"\n"
        );
        // The old folder and file stay where they were.
        assert_eq!(
            std::fs::read_to_string(&old).unwrap(),
            "hotkey = \"Alt+F9\"\n"
        );
        assert_eq!(load_from(&new).0.hotkey, "Alt+F9");
    }

    #[test]
    fn migration_never_overwrites_existing_settings() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old").join(FILE_NAME);
        let new = dir.path().join("new").join(FILE_NAME);
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::create_dir_all(new.parent().unwrap()).unwrap();
        std::fs::write(&old, "hotkey = \"Alt+F9\"\n").unwrap();
        std::fs::write(&new, "hotkey = \"Ctrl+Alt+S\"\n").unwrap();

        assert_eq!(migrate_settings(&old, &new), Ok(Migration::AlreadySet));
        assert_eq!(
            std::fs::read_to_string(&new).unwrap(),
            "hotkey = \"Ctrl+Alt+S\"\n"
        );
        assert!(old.exists());
        // A second start changes nothing either.
        assert_eq!(migrate_settings(&old, &new), Ok(Migration::AlreadySet));
    }

    #[test]
    fn migration_without_old_settings_creates_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old").join(FILE_NAME);
        let new = dir.path().join("new").join(FILE_NAME);
        assert_eq!(migrate_settings(&old, &new), Ok(Migration::NothingToCopy));
        assert!(!new.exists());
        assert!(!new.parent().unwrap().exists());
    }

    #[test]
    fn migration_reports_an_unreadable_old_file() {
        let dir = tempfile::tempdir().unwrap();
        // A folder where the old file should be cannot be read as a file.
        let old = dir.path().join("old");
        std::fs::create_dir_all(&old).unwrap();
        let new = dir.path().join("new").join(FILE_NAME);
        let err = migrate_settings(&old, &new).unwrap_err();
        assert!(err.contains(&old.display().to_string()), "{err}");
        assert!(!new.exists());
    }

    #[test]
    fn migration_removes_a_stale_temporary_file_and_copies_in_full() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old").join(FILE_NAME);
        let new = dir.path().join("new").join(FILE_NAME);
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::create_dir_all(new.parent().unwrap()).unwrap();
        std::fs::write(&old, "hotkey = \"Alt+F9\"\n").unwrap();
        // A run killed partway left a half-written temporary file.
        std::fs::write(temp_path(&new), "hotkey = \"Al").unwrap();

        assert_eq!(migrate_settings(&old, &new), Ok(Migration::Copied));
        assert_eq!(
            std::fs::read_to_string(&new).unwrap(),
            "hotkey = \"Alt+F9\"\n"
        );
        assert!(!temp_path(&new).exists());
    }

    #[test]
    fn migration_removes_a_stale_temporary_file_when_settings_exist() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old").join(FILE_NAME);
        let new = dir.path().join("new").join(FILE_NAME);
        std::fs::create_dir_all(new.parent().unwrap()).unwrap();
        std::fs::write(&new, "hotkey = \"Ctrl+Alt+S\"\n").unwrap();
        std::fs::write(temp_path(&new), "half").unwrap();
        assert_eq!(migrate_settings(&old, &new), Ok(Migration::AlreadySet));
        assert!(!temp_path(&new).exists());
        assert_eq!(
            std::fs::read_to_string(&new).unwrap(),
            "hotkey = \"Ctrl+Alt+S\"\n"
        );
    }

    #[test]
    fn migration_reports_a_temporary_path_it_cannot_remove() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old").join(FILE_NAME);
        let new = dir.path().join("new").join(FILE_NAME);
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::write(&old, "hotkey = \"Alt+F9\"\n").unwrap();
        // A folder in the temporary file's place cannot be removed as a file.
        std::fs::create_dir_all(temp_path(&new)).unwrap();
        let err = migrate_settings(&old, &new).unwrap_err();
        assert!(
            err.contains(&temp_path(&new).display().to_string()),
            "{err}"
        );
        assert!(!new.exists());
    }

    #[test]
    fn migration_reports_a_new_folder_it_cannot_create() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old").join(FILE_NAME);
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::write(&old, "hotkey = \"Alt+F9\"\n").unwrap();
        // A file where the new folder should be.
        let blocker = dir.path().join("new");
        std::fs::write(&blocker, "").unwrap();
        let new = blocker.join("sub").join(FILE_NAME);
        let err = migrate_settings(&old, &new).unwrap_err();
        assert!(err.contains("sub"), "{err}");
    }

    #[test]
    fn the_final_move_never_replaces_an_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join(FILE_NAME);
        let tmp = temp_path(&to);
        std::fs::write(&to, "hotkey = \"Ctrl+Alt+S\"\n").unwrap();
        assert!(!write_new_private(b"hotkey = \"Alt+F9\"\n", &tmp, &to).unwrap());
        assert_eq!(
            std::fs::read_to_string(&to).unwrap(),
            "hotkey = \"Ctrl+Alt+S\"\n"
        );
        assert!(!tmp.exists());
    }

    #[test]
    fn a_failed_write_reports_the_error_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("missing").join(FILE_NAME);
        let tmp = temp_path(&to);
        assert!(write_new_private(b"x", &tmp, &to).is_err());
        assert!(!to.exists());
        assert!(!tmp.exists());
    }

    #[test]
    fn the_temporary_file_sits_next_to_the_target() {
        let to = Path::new("dir").join(FILE_NAME);
        assert_eq!(
            temp_path(&to),
            Path::new("dir").join(format!("{FILE_NAME}{TEMP_SUFFIX}"))
        );
    }

    /// Every entry under `dir` with its mode and, for files, its bytes, in name order.
    #[cfg(unix)]
    fn snapshot(dir: &Path) -> Vec<(PathBuf, u32, Option<Vec<u8>>)> {
        use std::os::unix::fs::PermissionsExt;
        let mut out = vec![(
            dir.to_path_buf(),
            std::fs::metadata(dir).unwrap().permissions().mode(),
            None,
        )];
        let mut entries: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                out.extend(snapshot(&path));
            } else {
                let mode = std::fs::metadata(&path).unwrap().permissions().mode();
                out.push((path.clone(), mode, Some(std::fs::read(&path).unwrap())));
            }
        }
        out
    }

    #[cfg(unix)]
    #[test]
    fn migrated_settings_are_owner_only_and_the_old_folder_is_unchanged_on_unix() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let old_dir = dir.path().join(LEGACY_APP_ID);
        let old = old_dir.join(FILE_NAME);
        std::fs::create_dir_all(&old_dir).unwrap();
        std::fs::write(&old, "hotkey = \"Alt+F9\"\n").unwrap();
        std::fs::write(old_dir.join("other.txt"), "kept").unwrap();
        std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o644)).unwrap();
        let before = snapshot(&old_dir);
        let new_dir = dir.path().join("nested").join(APP_ID);
        let new = new_dir.join(FILE_NAME);

        assert_eq!(migrate_settings(&old, &new), Ok(Migration::Copied));
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&new_dir), 0o700);
        assert_eq!(mode(&new), 0o600);
        assert_eq!(snapshot(&old_dir), before);
    }

    #[test]
    fn config_paths_name_the_new_and_old_folders() {
        if let Some(p) = config_path() {
            assert!(p.ends_with(FILE_NAME));
            assert!(p.to_string_lossy().contains(APP_ID));
            assert!(!p.to_string_lossy().contains(LEGACY_APP_ID));
            if cfg!(target_os = "macos") {
                assert!(p.to_string_lossy().contains("app.getrusty.rusty-shot"));
            }
        }
        if let Some(p) = legacy_config_path() {
            assert!(p.ends_with(FILE_NAME));
            assert!(p.to_string_lossy().contains(LEGACY_APP_ID));
        }
    }

    #[test]
    fn defaults_when_file_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let (s, warning) = load_from(&dir.path().join("settings.toml"));
        assert_eq!(warning, None);
        assert_eq!(s.hotkey, "CmdOrCtrl+Shift+2");
        assert!(
            s.save_folder
                .ends_with(Path::new("Pictures").join("Screenshots"))
                || s.save_folder.ends_with("Screenshots"),
            "{}",
            s.save_folder.display()
        );
        assert_eq!(s.save_folder.file_name().unwrap(), "Screenshots");
    }

    #[test]
    fn default_folder_is_pictures_screenshots() {
        let pics = PathBuf::from("/home/u/Pictures");
        assert_eq!(
            save_folder_from(Some(pics.clone()), Some("/home/u".into())),
            pics.join("Screenshots")
        );
        assert_eq!(
            save_folder_from(None, Some("/home/u".into())),
            PathBuf::from("/home/u")
                .join("Pictures")
                .join("Screenshots")
        );
        assert!(save_folder_from(None, None).ends_with(Path::new("Pictures").join("Screenshots")));
    }

    #[test]
    fn save_then_load_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("settings.toml");
        let s = Settings {
            hotkey: "Ctrl+Alt+F5".into(),
            save_folder: dir.path().join("shots"),
        };
        save_to(&s, &path).unwrap();
        assert_eq!(load_from(&path), (s, None));
    }

    #[test]
    fn malformed_file_gives_defaults_and_a_warning() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "hotkey = [not toml").unwrap();
        let (s, warning) = load_from(&path);
        assert_eq!(s, Settings::default());
        assert!(warning.unwrap().contains("malformed"));
    }

    #[test]
    fn unknown_keys_are_ignored_and_missing_keys_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "hotkey = \"Alt+S\"\ncolour = \"blue\"\n").unwrap();
        let (s, warning) = load_from(&path);
        assert_eq!(warning, None);
        assert_eq!(s.hotkey, "Alt+S");
        assert_eq!(s.save_folder, default_save_folder());
    }

    #[test]
    fn invalid_stored_hotkey_falls_back_with_a_warning() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        let shots = dir.path().join("x");
        std::fs::write(
            &path,
            format!("hotkey = \"Banana\"\nsave_folder = '{}'\n", shots.display()),
        )
        .unwrap();
        let (s, warning) = load_from(&path);
        assert_eq!(s.hotkey, DEFAULT_HOTKEY);
        assert_eq!(s.save_folder, shots);
        assert!(warning.unwrap().contains("Banana"));
    }

    #[test]
    fn tilde_save_folder_expands_to_home() {
        let home = std::env::temp_dir().join("home-of-you");
        assert_eq!(resolve_save_folder("~", Some(&home)), Ok(home.clone()));
        assert_eq!(
            resolve_save_folder(" ~/Pictures/Shots ", Some(&home)),
            Ok(home.join("Pictures/Shots"))
        );
        if cfg!(windows) {
            assert_eq!(
                resolve_save_folder(r"~\Shots", Some(&home)),
                Ok(home.join("Shots"))
            );
        }
        let err = resolve_save_folder("~/Shots", None).unwrap_err();
        assert!(err.contains("home folder is unknown"), "{err}");
        // `~name` is not the home folder: it is a relative path.
        assert!(resolve_save_folder("~other/Shots", Some(&home)).is_err());
    }

    #[test]
    fn relative_save_folder_is_refused() {
        let home = std::env::temp_dir();
        for bad in ["Shots", "./Shots", "../Pictures", "Pictures/Screenshots"] {
            let err = resolve_save_folder(bad, Some(&home)).unwrap_err();
            assert!(
                err.contains("relative path") && err.contains(bad) && err.contains("full path"),
                "{bad}: {err}"
            );
        }
        assert_eq!(
            resolve_save_folder("  ", Some(&home)),
            Err("Choose a save folder.".to_string())
        );
        let full = home.join("Shots");
        assert_eq!(
            resolve_save_folder(&full.display().to_string(), None),
            Ok(full)
        );
    }

    #[test]
    fn stored_folders_are_expanded_or_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.toml");
        std::fs::write(&path, "save_folder = \"~/Shots\"\n").unwrap();
        let (s, warning) = load_from(&path);
        assert_eq!(warning, None);
        assert_eq!(s.save_folder, home_dir().unwrap().join("Shots"));

        std::fs::write(&path, "hotkey = \"Nope\"\nsave_folder = \"shots\"\n").unwrap();
        let (s, warning) = load_from(&path);
        let warning = warning.unwrap();
        assert_eq!(s.save_folder, default_save_folder());
        assert_eq!(s.hotkey, DEFAULT_HOTKEY);
        assert!(
            warning.contains("relative path") && warning.contains("Nope"),
            "{warning}"
        );
    }

    #[test]
    fn hotkey_parser_accepts_valid_strings() {
        let d = parse_hotkey("CmdOrCtrl+Shift+2").unwrap();
        assert!(d.cmd_or_ctrl && d.shift && !d.ctrl && !d.alt && !d.cmd);
        assert_eq!(d.key, HotkeyKey::Digit(2));
        let s = parse_hotkey("ctrl + alt + f12").unwrap();
        assert!(s.ctrl && s.alt);
        assert_eq!(s.key, HotkeyKey::F(12));
        assert_eq!(parse_hotkey("Cmd+x").unwrap().key, HotkeyKey::Letter('X'));
    }

    #[test]
    fn hotkey_parser_rejects_invalid_strings() {
        for bad in [
            "",
            "2",
            "Shift+",
            "+2",
            "Hyper+2",
            "Ctrl+Ctrl+2",
            "Ctrl+F13",
            "Ctrl+F0",
            "Ctrl+Enter",
            "Ctrl+AB",
        ] {
            assert!(parse_hotkey(bad).is_err(), "{bad:?} should be rejected");
        }
    }
}
