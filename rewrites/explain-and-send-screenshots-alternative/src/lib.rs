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
