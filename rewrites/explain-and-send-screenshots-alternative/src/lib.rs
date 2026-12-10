//! Explain and Send Screenshots alternative: capture a screen or region, mark it up and send it
//! on. The pure modules (`annotate`, `geometry`, `export`, `settings`, `actions`, `messages`)
//! hold the logic and are unit-tested; `capture`, `hotkey`, `tray`, `clipboard` and `app` talk
//! to the OS and the UI.

pub mod actions;
pub mod annotate;
pub mod app;
pub mod capture;
pub mod clipboard;
pub mod export;
pub mod geometry;
pub mod hotkey;
pub mod icon;
pub mod messages;
pub mod settings;
pub mod tray;

/// The app's version, from `Cargo.toml`.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_the_crate_version() {
        assert_eq!(super::version(), "0.1.0");
    }
}
