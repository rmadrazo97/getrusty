//! State shared by the UI, the clipboard watcher, the tray and the hotkey.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui::{self, ViewportCommand};
use maccy_alternative::settings::LimitEdit;
use maccy_alternative::store::Store;
use maccy_alternative::{History, Settings, Watcher};

/// What the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Popup,
    Settings,
}

pub struct State {
    pub history: History,
    pub settings: Settings,
    pub store: Store,
    pub watcher: Watcher,
    pub view: View,
    pub visible: bool,
    /// Set when the window was just opened; the UI resets search and selection.
    pub opened: bool,
    /// History limit being edited in Settings, applied when the edit ends or Settings closes.
    pub limit_edit: LimitEdit,
    /// Why the global hotkey could not be registered, shown in the tray.
    pub hotkey_error: Option<String>,
}

impl State {
    pub fn new(mut store: Store) -> Self {
        let (settings, _) = store.load_settings();
        let (history, _) = store.load_history(settings.history_limit);
        Self {
            history,
            settings,
            store,
            watcher: Watcher::new(),
            view: View::Popup,
            visible: false,
            opened: false,
            limit_edit: LimitEdit::default(),
            hotkey_error: None,
        }
    }

    pub fn save_history(&mut self) {
        if let Err(e) = self.store.save_history(&mut self.history) {
            eprintln!("maccy-alternative: cannot save history: {e}");
        }
    }

    pub fn save_settings(&self) {
        if let Err(e) = self.store.save_settings(&self.settings) {
            eprintln!("maccy-alternative: cannot save settings: {e}");
        }
    }

    pub fn save_all(&mut self) {
        self.save_history();
        self.save_settings();
    }

    /// Apply a pending history limit from Settings, and save if it changed.
    pub fn commit_limit(&mut self) {
        if self
            .limit_edit
            .commit(&mut self.settings, &mut self.history)
        {
            self.save_all();
        }
    }
}

pub type Shared = Arc<Mutex<State>>;

/// Lock the state, recovering from a poisoned lock (a panic elsewhere must not lose history).
pub fn lock(shared: &Shared) -> MutexGuard<'_, State> {
    shared.lock().unwrap_or_else(|e| e.into_inner())
}

/// Current time in Unix seconds.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Show the window in `view`: the one path for tray Open, tray Settings and the hotkey. It
/// reveals the window natively first (on Windows a hidden window draws no frame, so queued
/// viewport commands alone never run), then sends the viewport commands and wakes the UI.
pub fn show(ctx: &egui::Context, shared: &Shared, view: View) {
    {
        let mut state = lock(shared);
        // Switching away from (or reopening) Settings applies a limit still being edited.
        state.commit_limit();
        state.view = view;
        state.visible = true;
        state.opened = true;
    }
    super::platform::reveal_window();
    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
    // macOS: activate the app now when on the main thread (tray and hotkey handlers are);
    // `update` activates it again on the main thread when it handles the opening.
    super::platform::activate_app();
    ctx.request_repaint();
}

/// Hide the window.
pub fn hide(ctx: &egui::Context, shared: &Shared) {
    {
        let mut state = lock(shared);
        state.visible = false;
        // Closing Settings applies a limit still being edited.
        state.commit_limit();
    }
    ctx.send_viewport_cmd(ViewportCommand::Visible(false));
    ctx.request_repaint();
}

/// Save everything and exit the process.
pub fn quit(shared: &Shared) -> ! {
    {
        let mut state = lock(shared);
        state.commit_limit();
        state.save_all();
    }
    super::tray::drop_tray();
    std::process::exit(0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use maccy_alternative::Offer;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "maccy-alternative-state-test-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn state_with(dir: &std::path::Path, items: usize) -> Shared {
        let mut state = State::new(Store::new(dir));
        for n in 0..items {
            state
                .history
                .offer(Offer::text(format!("item {n}")), n as u64);
        }
        Arc::new(Mutex::new(state))
    }

    #[test]
    fn hiding_settings_applies_a_pending_limit_and_saves() {
        let dir = temp_dir("hide-commits");
        let shared = state_with(&dir, 20);
        let ctx = egui::Context::default();
        show(&ctx, &shared, View::Settings);
        {
            let mut s = lock(&shared);
            assert!(s.visible && s.opened);
            assert_eq!(s.view, View::Settings);
            // A drag down to 5 and back up keeps everything until the edit ends.
            s.limit_edit.set(5);
            s.limit_edit.set(10);
            assert_eq!(s.history.len(), 20);
        }
        hide(&ctx, &shared);
        let s = lock(&shared);
        assert!(!s.visible);
        assert!(!s.limit_edit.is_pending());
        assert_eq!(s.settings.history_limit, 10);
        assert_eq!(s.history.len(), 10);
        // Both files were saved with the new limit.
        let (settings, _) = s.store.load_settings();
        assert_eq!(settings.history_limit, 10);
        assert!(s.store.history_path().exists());
        drop(s);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn hiding_without_a_pending_limit_saves_nothing() {
        let dir = temp_dir("hide-unchanged");
        let shared = state_with(&dir, 3);
        let ctx = egui::Context::default();
        hide(&ctx, &shared);
        let s = lock(&shared);
        assert!(!s.visible);
        assert_eq!(s.history.len(), 3);
        assert!(!s.store.settings_path().exists());
        assert!(!s.store.history_path().exists());
    }

    #[test]
    fn save_errors_are_reported_not_fatal() {
        // The data folder's parent is a file, so no save can succeed.
        let dir = temp_dir("save-error");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("not-a-folder");
        std::fs::write(&file, b"x").unwrap();
        let mut state = State::new(Store::new(file.join("data")));
        state.history.offer(Offer::text("kept in memory"), 1);
        state.save_all();
        assert_eq!(state.history.len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn now_is_after_2020() {
        assert!(now() > 1_577_836_800);
    }
}
