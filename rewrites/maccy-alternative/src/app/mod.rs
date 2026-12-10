//! The desktop app: eframe window (popup and settings), clipboard watcher, tray and hotkey.

mod platform;
mod state;
mod tray;

use std::process::ExitCode;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eframe::egui::{self, Key, Modifiers, ViewportCommand};
use global_hotkey::hotkey::{Code, HotKey, Modifiers as HotKeyModifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use maccy_alternative::settings::{MAX_HISTORY_LIMIT, MIN_HISTORY_LIMIT};
use maccy_alternative::store::Store;
use maccy_alternative::{search, OfferResult, APP_ID, APP_NAME};

use state::{hide, lock, now, Shared, State, View};

const POPUP_SIZE: [f32; 2] = [420.0, 480.0];
/// Characters shown per row before the text is cut.
const ROW_CHARS: usize = 80;
const POLL: Duration = Duration::from_millis(500);
/// How often the hidden window wakes on Windows.
const HIDDEN_TICK: Duration = Duration::from_millis(250);

/// Start the app. Returns when the event loop ends.
pub fn run() -> ExitCode {
    let Some(data_dir) = maccy_alternative::data_dir() else {
        eprintln!("maccy-alternative: cannot find a data folder for this user");
        return ExitCode::FAILURE;
    };
    let store = Store::new(data_dir);
    let shared: Shared = Arc::new(Mutex::new(State::new(store)));

    let icon_size = 64;
    let icon = egui::IconData {
        rgba: maccy_alternative::icon::rgba(icon_size),
        width: icon_size,
        height: icon_size,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(APP_NAME)
            .with_app_id(APP_ID)
            .with_inner_size(POPUP_SIZE)
            .with_resizable(false)
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_visible(false)
            .with_icon(icon),
        ..Default::default()
    };

    let result = eframe::run_native(
        APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, shared)))),
    );
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("maccy-alternative: {e}");
            ExitCode::FAILURE
        }
    }
}

struct App {
    shared: Shared,
    /// Kept alive for the whole run: on Linux the clipboard owner must live to serve pastes.
    clipboard: Option<arboard::Clipboard>,
    query: String,
    selected: usize,
    scroll_to_selected: bool,
    focus_search: bool,
    had_focus: bool,
    startup_frames: u8,
    _hotkeys: Option<GlobalHotKeyManager>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, shared: Shared) -> Self {
        let ctx = cc.egui_ctx.clone();
        // Windows: keep the window handle, so the hotkey can show the hidden popup directly.
        #[cfg(windows)]
        {
            use raw_window_handle::HasWindowHandle;
            match cc.window_handle() {
                Ok(handle) => platform::remember_window(handle.as_raw()),
                Err(e) => eprintln!("maccy-alternative: no window handle: {e}"),
            }
        }
        // The hotkey first, so the tray can show a registration failure.
        let hotkeys = match register_hotkey(ctx.clone(), shared.clone()) {
            Ok(manager) => Some(manager),
            Err(e) => {
                eprintln!("maccy-alternative: {e}");
                lock(&shared).hotkey_error = Some(e);
                None
            }
        };
        tray::spawn(ctx.clone(), shared.clone());
        spawn_watcher(ctx, shared.clone());
        let clipboard = match arboard::Clipboard::new() {
            Ok(c) => Some(c),
            Err(e) => {
                eprintln!("maccy-alternative: cannot open the clipboard: {e}");
                None
            }
        };
        Self {
            shared,
            clipboard,
            query: String::new(),
            selected: 0,
            scroll_to_selected: false,
            focus_search: false,
            had_focus: false,
            startup_frames: 0,
            _hotkeys: hotkeys,
        }
    }

    fn pick(&mut self, ctx: &egui::Context, id: u64) {
        let (text, auto_paste) = {
            let s = &mut *lock(&self.shared);
            let Some(text) = s.history.get(id).map(|i| i.text.clone()) else {
                return;
            };
            s.history.touch(id, now());
            s.watcher.remember(&text);
            s.save_history();
            (text, s.settings.auto_paste)
        };
        let copied = match self.clipboard.as_mut() {
            Some(c) => c.set_text(text).map_err(|e| e.to_string()),
            None => Err("clipboard not available".to_owned()),
        };
        if let Err(e) = &copied {
            eprintln!("maccy-alternative: cannot copy: {e}");
        }
        hide(ctx, &self.shared);
        // macOS: hide the app before any auto-paste, so focus goes back to the app the user
        // came from and the paste lands there.
        platform::hide_app();
        if auto_paste && copied.is_ok() {
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_millis(100));
                if let Err(e) = platform::send_paste() {
                    eprintln!("maccy-alternative: auto-paste failed (text stays copied): {e}");
                }
            });
        }
    }

    fn popup_ui(&mut self, ctx: &egui::Context) {
        // Keys the search field must not see.
        let (down, up, enter, toggle_pin, delete) = ctx.input_mut(|i| {
            let mut delete = i.consume_key(Modifiers::COMMAND, Key::Delete);
            if cfg!(target_os = "macos") {
                delete |= i.consume_key(Modifiers::COMMAND, Key::Backspace);
            }
            (
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::COMMAND, Key::P),
                delete,
            )
        });

        // (id, label, pinned) of the matches, in display order.
        let matches: Vec<(u64, String, bool)> = {
            let s = lock(&self.shared);
            search(s.history.items(), &self.query)
                .into_iter()
                .map(|i| (i.id, row_label(&i.text), i.is_pinned()))
                .collect()
        };
        if down && self.selected + 1 < matches.len() {
            self.selected += 1;
            self.scroll_to_selected = true;
        }
        if up && self.selected > 0 {
            self.selected -= 1;
            self.scroll_to_selected = true;
        }
        self.selected = self.selected.min(matches.len().saturating_sub(1));
        let current = matches.get(self.selected).map(|m| m.0);

        if let Some(id) = current {
            if enter {
                self.pick(ctx, id);
                return;
            }
            if toggle_pin {
                let s = &mut *lock(&self.shared);
                s.history.toggle_pin(id);
                s.save_history();
                ctx.request_repaint();
            }
            if delete {
                let s = &mut *lock(&self.shared);
                s.history.delete(id);
                s.save_history();
                ctx.request_repaint();
            }
        }

        let mut picked = None;
        let mut pin_clicked = None;
        let mut delete_clicked = None;
        egui::CentralPanel::default().show(ctx, |ui| {
            let search_box = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .hint_text("Type to search")
                    .desired_width(f32::INFINITY),
            );
            if std::mem::take(&mut self.focus_search) {
                search_box.request_focus();
            }
            if search_box.changed() {
                self.selected = 0;
            }
            ui.separator();
            if matches.is_empty() {
                ui.weak(if self.query.trim().is_empty() {
                    "Nothing copied yet."
                } else {
                    "No matches."
                });
            }
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for (n, (id, label, pinned)) in matches.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let delete = ui
                                .small_button("🗑")
                                .on_hover_text("Delete (Ctrl/Cmd+Delete)");
                            if delete.clicked() {
                                delete_clicked = Some(*id);
                            }
                            let pin = ui
                                .small_button(if *pinned { "Unpin" } else { "Pin" })
                                .on_hover_text("Pin or unpin (Ctrl/Cmd+P)");
                            if pin.clicked() {
                                pin_clicked = Some(*id);
                            }
                            let text = if *pinned {
                                format!("📌 {label}")
                            } else {
                                label.clone()
                            };
                            let row = ui.add(
                                egui::Button::selectable(n == self.selected, text)
                                    .truncate()
                                    .min_size(egui::vec2(ui.available_width(), 0.0)),
                            );
                            if n == self.selected && self.scroll_to_selected {
                                row.scroll_to_me(None);
                            }
                            if row.clicked() {
                                picked = Some(*id);
                            }
                        });
                    }
                });
        });
        self.scroll_to_selected = false;

        if let Some(id) = pin_clicked {
            let s = &mut *lock(&self.shared);
            s.history.toggle_pin(id);
            s.save_history();
            self.focus_search = true;
        }
        if let Some(id) = delete_clicked {
            let s = &mut *lock(&self.shared);
            s.history.delete(id);
            s.save_history();
            self.focus_search = true;
        }
        if let Some(id) = picked {
            self.pick(ctx, id);
        }
    }

    fn settings_ui(&mut self, ctx: &egui::Context) {
        let mut close = false;
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading(format!("{APP_NAME} settings"));
            ui.add_space(8.0);
            let s = &mut *lock(&self.shared);

            ui.horizontal(|ui| {
                ui.label("History limit:");
                // Held while dragging or typing; applied when the drag ends or the field
                // loses focus (and when Settings closes), so a drag down and back up does not
                // trim the history on the way.
                let mut limit = s.limit_edit.value(&s.settings);
                let field = ui.add(
                    egui::DragValue::new(&mut limit).range(MIN_HISTORY_LIMIT..=MAX_HISTORY_LIMIT),
                );
                if field.changed() {
                    s.limit_edit.set(limit);
                }
                if field.drag_stopped() || field.lost_focus() {
                    s.commit_limit();
                }
            });
            ui.weak("Pinned items do not count toward the limit.");
            ui.add_space(8.0);

            if ui
                .checkbox(&mut s.settings.auto_paste, "Paste after picking an item")
                .changed()
            {
                s.save_settings();
            }
            if cfg!(target_os = "macos") {
                ui.weak(
                    "Auto-paste needs Accessibility permission: System Settings, Privacy & \
                     Security, Accessibility.",
                );
            }
            ui.add_space(8.0);

            ui.label("Data folder:");
            let mut path = s.store.dir().display().to_string();
            ui.add(egui::TextEdit::singleline(&mut path).interactive(false));
            ui.weak("History stays on this machine.");
            ui.add_space(12.0);

            if ui.button("Close").clicked() {
                close = true;
            }
        });
        let esc = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if close || esc {
            hide(ctx, &self.shared);
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // eframe shows the window after its first frame; keep it hidden until asked.
        if self.startup_frames < 3 {
            self.startup_frames += 1;
            if !lock(&self.shared).visible {
                ctx.send_viewport_cmd(ViewportCommand::Visible(false));
                ctx.request_repaint();
            }
        }

        // Closing the window (Alt+F4, Cmd+W) hides it; Quit is in the tray menu.
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            hide(ctx, &self.shared);
        }

        let (visible, view, opened) = {
            let mut s = lock(&self.shared);
            (s.visible, s.view, std::mem::take(&mut s.opened))
        };
        if opened {
            self.query.clear();
            self.selected = 0;
            self.focus_search = true;
            self.had_focus = false;
            if let Some(cmd) = ViewportCommand::center_on_screen(ctx) {
                ctx.send_viewport_cmd(cmd);
            }
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            // macOS: bring the app to the front (update runs on the main thread).
            platform::activate_app();
        }
        if !visible {
            egui::CentralPanel::default().show(ctx, |_| {});
            // Windows: keep the event loop ticking while hidden, so a hotkey that arrives
            // then is handled and the popup reliably reappears.
            if cfg!(windows) {
                ctx.request_repaint_after(HIDDEN_TICK);
            }
            return;
        }

        // Losing focus hides the window (best effort).
        match ctx.input(|i| i.viewport().focused) {
            Some(true) => self.had_focus = true,
            Some(false) if self.had_focus => {
                self.had_focus = false;
                hide(ctx, &self.shared);
                return;
            }
            _ => {}
        }

        if view == View::Popup && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            hide(ctx, &self.shared);
            return;
        }

        match view {
            View::Popup => self.popup_ui(ctx),
            View::Settings => self.settings_ui(ctx),
        }
    }
}

/// One line of at most `ROW_CHARS` characters.
fn row_label(text: &str) -> String {
    let line: String = text
        .trim()
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(ROW_CHARS + 1)
        .collect();
    if line.chars().count() > ROW_CHARS {
        let mut cut: String = line.chars().take(ROW_CHARS - 1).collect();
        cut.push('…');
        cut
    } else {
        line
    }
}

/// Register Cmd+Shift+C (macOS) or Ctrl+Shift+C (elsewhere). On failure the app keeps running,
/// the error is shown in the tray, and Open in the tray still works.
fn register_hotkey(ctx: egui::Context, shared: Shared) -> Result<GlobalHotKeyManager, String> {
    let modifier = if cfg!(target_os = "macos") {
        HotKeyModifiers::SUPER
    } else {
        HotKeyModifiers::CONTROL
    };
    let hotkey = HotKey::new(Some(modifier | HotKeyModifiers::SHIFT), Code::KeyC);
    let manager =
        GlobalHotKeyManager::new().map_err(|e| format!("global hotkeys unavailable: {e}"))?;
    manager
        .register(hotkey)
        .map_err(|e| format!("cannot register the hotkey: {e}"))?;
    let id = hotkey.id();
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        on_hotkey(&ctx, &shared, id, event);
    }));
    Ok(manager)
}

/// How a hotkey press brings the popup back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reveal {
    /// Viewport commands and a repaint: the UI shows the window.
    Viewport,
    /// Windows, while hidden: show the window and bring it to the front through the Windows
    /// API first (a hidden window gets no paint events, so queued commands may never run),
    /// then the viewport commands as usual.
    Native,
}

/// Decide how to bring the popup back: natively only on Windows, while the window is hidden
/// and its handle is known.
fn reveal(windows: bool, visible: bool, have_handle: bool) -> Reveal {
    if windows && !visible && have_handle {
        Reveal::Native
    } else {
        Reveal::Viewport
    }
}

/// Handle a hotkey event. It runs whether or not the window is shown: while the popup is
/// hidden, eframe may not run `update`, so this shows the window itself (on Windows through
/// the Windows API) and requests a repaint to wake the event loop.
fn on_hotkey(ctx: &egui::Context, shared: &Shared, id: u32, event: GlobalHotKeyEvent) {
    if event.id != id || event.state != HotKeyState::Pressed {
        return;
    }
    let visible = lock(shared).visible;
    #[cfg(windows)]
    let have_handle = platform::has_window();
    #[cfg(not(windows))]
    let have_handle = false;
    if reveal(cfg!(windows), visible, have_handle) == Reveal::Native {
        #[cfg(windows)]
        platform::show_window();
    }
    state::show(ctx, shared, View::Popup);
    ctx.request_repaint();
}

/// Poll the clipboard about every 500 ms and offer new text to the history.
fn spawn_watcher(ctx: egui::Context, shared: Shared) {
    let spawned = std::thread::Builder::new()
        .name("clipboard-watcher".into())
        .spawn(move || {
            let mut clipboard = match arboard::Clipboard::new() {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("maccy-alternative: cannot watch the clipboard: {e}");
                    return;
                }
            };
            loop {
                std::thread::sleep(POLL);
                // Only text is captured; images and files give an error here and are skipped.
                let Ok(text) = clipboard.get_text() else {
                    continue;
                };
                let markers = platform::markers();
                let s = &mut *lock(&shared);
                let Some(offer) = s
                    .watcher
                    .observe(&text, markers.transient, markers.concealed)
                else {
                    continue;
                };
                if matches!(
                    s.history.offer(offer, now()),
                    OfferResult::Added(_) | OfferResult::Moved(_)
                ) {
                    s.save_history();
                    ctx.request_repaint();
                }
            }
        });
    if let Err(e) = spawned {
        eprintln!("maccy-alternative: cannot start the clipboard watcher: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn hidden_state() -> Shared {
        // Nothing is written: the folder is only read, and it does not exist.
        let dir = std::env::temp_dir().join(format!(
            "maccy-alternative-app-test-{}-never-created",
            std::process::id()
        ));
        Arc::new(Mutex::new(State::new(Store::new(dir))))
    }

    #[test]
    fn hotkey_while_hidden_shows_popup_and_requests_repaint() {
        let ctx = egui::Context::default();
        let repaints = Arc::new(AtomicUsize::new(0));
        let counter = repaints.clone();
        ctx.set_request_repaint_callback(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        let shared = hidden_state();
        lock(&shared).view = View::Settings;
        assert!(!lock(&shared).visible);

        let press = GlobalHotKeyEvent {
            id: 7,
            state: HotKeyState::Pressed,
        };
        on_hotkey(&ctx, &shared, 7, press);
        assert!(
            repaints.load(Ordering::SeqCst) > 0,
            "the hidden window is woken"
        );
        let s = lock(&shared);
        assert!(s.visible && s.opened);
        assert_eq!(s.view, View::Popup);
    }

    #[test]
    fn other_hotkeys_and_releases_are_ignored() {
        let ctx = egui::Context::default();
        let shared = hidden_state();
        let release = GlobalHotKeyEvent {
            id: 7,
            state: HotKeyState::Released,
        };
        on_hotkey(&ctx, &shared, 7, release);
        let other = GlobalHotKeyEvent {
            id: 8,
            state: HotKeyState::Pressed,
        };
        on_hotkey(&ctx, &shared, 7, other);
        assert!(!lock(&shared).visible);
    }

    #[test]
    fn hidden_popup_on_windows_is_shown_natively() {
        assert_eq!(reveal(true, false, true), Reveal::Native);
        // Already visible, no handle yet, or not Windows: the usual viewport commands.
        assert_eq!(reveal(true, true, true), Reveal::Viewport);
        assert_eq!(reveal(true, false, false), Reveal::Viewport);
        assert_eq!(reveal(false, false, true), Reveal::Viewport);
        assert_eq!(reveal(false, true, false), Reveal::Viewport);
    }

    #[test]
    fn row_label_is_one_short_line() {
        assert_eq!(row_label("  hello\nworld "), "hello world");
        let long = "x".repeat(200);
        let label = row_label(&long);
        assert_eq!(label.chars().count(), 80);
        assert!(label.ends_with('…'));
        assert_eq!(row_label(&"y".repeat(80)), "y".repeat(80));
    }
}
