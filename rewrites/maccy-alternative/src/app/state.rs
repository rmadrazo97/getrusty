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

/// Show the window in `view`. Safe to call from any thread: it sends the viewport commands
/// itself and wakes the UI, since `update` may not run while the window is hidden.
pub fn show(ctx: &egui::Context, shared: &Shared, view: View) {
    {
        let mut state = lock(shared);
        // Switching away from (or reopening) Settings applies a limit still being edited.
        state.commit_limit();
        state.view = view;
        state.visible = true;
        state.opened = true;
    }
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
