//! Core of the Patina clipboard manager: history, capture rules, search, storage,
//! settings and Rusty's icon. Nothing here needs a display or the system clipboard, so it is
//! fully covered by unit tests.

pub mod history;
pub mod icon;
pub mod migrate;
pub mod search;
pub mod self_install;
pub mod settings;
pub mod store;

pub use history::{History, Item, Offer, OfferResult, Watcher, MAX_TEXT_BYTES};
pub use search::search;
pub use settings::Settings;

use std::path::PathBuf;

/// The app's name, as shown in the window title, the tray and `--version`.
pub const APP_NAME: &str = "Patina";
/// The app's version, from Cargo.toml.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The app identifier: the window's app id and the last part of its data folder.
pub const APP_ID: &str = "patina";
/// Qualifier and organisation that, with [`APP_ID`], name the per-user data folders.
pub const QUALIFIER: &str = "app";
pub const ORGANIZATION: &str = "getrusty";

/// "Patina 0.2.0": the name and version shown by `--version` and in the tray.
pub fn name_and_version() -> String {
    format!("{APP_NAME} {VERSION}")
}

/// The per-user folders of this app, or `None` when the system gives no home folder.
pub fn project_dirs() -> Option<directories::ProjectDirs> {
    directories::ProjectDirs::from(QUALIFIER, ORGANIZATION, APP_ID)
}

/// The folder where history and settings are kept, or `None` when there is none.
pub fn data_dir() -> Option<PathBuf> {
    project_dirs().map(|dirs| dirs.data_dir().to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_and_version_names_the_app_and_its_version() {
        assert_eq!(
            name_and_version(),
            format!("Patina {}", env!("CARGO_PKG_VERSION"))
        );
    }

    #[test]
    fn data_folder_is_named_after_the_app() {
        // Every CI runner (and every desktop user) has a home folder.
        let dir = data_dir().expect("a data folder");
        let text = dir.to_string_lossy().to_lowercase();
        assert!(text.contains(APP_ID), "{text}");
        assert_eq!(
            project_dirs().map(|d| d.data_dir().to_path_buf()),
            Some(dir)
        );
    }
}
