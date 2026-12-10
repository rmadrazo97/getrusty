//! Tray (or menu-bar) icon with Open, Pause capturing, Clear, Settings and Quit.
//!
//! On macOS and Windows the tray is created on the main thread, inside eframe's creation
//! callback. On Linux it lives in its own thread running the GTK main loop. Either way the menu
//! event handler runs on the thread that created the tray, so the tray and the pause item are
//! kept in thread-locals there and updated from the handler.
//!
//! If the global hotkey could not be registered, the menu shows a disabled line saying so and
//! the tooltip says so too, since stderr is not visible for an app started from a launcher.

use std::cell::RefCell;

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use maccy_alternative::{name_and_version, APP_NAME};

use super::state::{self, lock, Shared, View};

thread_local! {
    static TRAY: RefCell<Option<TrayIcon>> = const { RefCell::new(None) };
    static HOTKEY_ERROR: RefCell<Option<String>> = const { RefCell::new(None) };
    static PAUSE_ITEM: RefCell<Option<MenuItem>> = const { RefCell::new(None) };
}

/// Create the tray on this thread and install the menu handler.
pub fn create(ctx: egui::Context, shared: Shared) -> Result<(), String> {
    let hotkey_error = lock(&shared).hotkey_error.clone();
    let open = MenuItem::new("Open", true, None);
    let pause = MenuItem::new("Pause capturing", true, None);
    let clear = MenuItem::new("Clear", true, None);
    let settings = MenuItem::new("Settings", true, None);
    let quit = MenuItem::new("Quit", true, None);
    let menu = Menu::new();
    // A disabled line at the top with the name and version: shown, not clickable.
    let about = MenuItem::new(name_and_version(), false, None);
    menu.append_items(&[&about, &PredefinedMenuItem::separator()])
        .map_err(|e| e.to_string())?;
    if let Some(error) = &hotkey_error {
        // A disabled line at the top: shown, not clickable.
        let notice = MenuItem::new(hotkey_menu_text(error), false, None);
        menu.append_items(&[&notice, &PredefinedMenuItem::separator()])
            .map_err(|e| e.to_string())?;
    }
    menu.append_items(&[
        &open,
        &pause,
        &clear,
        &PredefinedMenuItem::separator(),
        &settings,
        &PredefinedMenuItem::separator(),
        &quit,
    ])
    .map_err(|e| e.to_string())?;

    let size = 64;
    let icon = Icon::from_rgba(maccy_alternative::icon::rgba(size), size, size)
        .map_err(|e| e.to_string())?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip(tooltip(false, hotkey_error.as_deref()))
        .with_icon(icon)
        .build()
        .map_err(|e| e.to_string())?;

    let ids = MenuIds {
        open: open.id().clone(),
        pause: pause.id().clone(),
        clear: clear.id().clone(),
        settings: settings.id().clone(),
        quit: quit.id().clone(),
    };
    TRAY.with(|t| *t.borrow_mut() = Some(tray));
    HOTKEY_ERROR.with(|h| *h.borrow_mut() = hotkey_error);
    PAUSE_ITEM.with(|p| *p.borrow_mut() = Some(pause));

    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        on_menu(&ctx, &shared, &ids, &event.id);
    }));
    Ok(())
}

/// The ids of the menu entries that do something.
struct MenuIds {
    open: MenuId,
    pause: MenuId,
    clear: MenuId,
    settings: MenuId,
    quit: MenuId,
}

/// Handle a menu click. Open and Settings go through `state::show`, the same path as the
/// hotkey, so the window is revealed natively even while hidden.
fn on_menu(ctx: &egui::Context, shared: &Shared, ids: &MenuIds, id: &MenuId) {
    if id == &ids.open {
        state::show(ctx, shared, View::Popup);
    } else if id == &ids.pause {
        let paused = {
            let mut s = lock(shared);
            let paused = !s.history.is_paused();
            s.history.set_paused(paused);
            paused
        };
        set_paused_look(paused);
        ctx.request_repaint();
    } else if id == &ids.clear {
        let s = &mut *lock(shared);
        s.history.clear();
        s.save_history();
        ctx.request_repaint();
    } else if id == &ids.settings {
        state::show(ctx, shared, View::Settings);
    } else if id == &ids.quit {
        state::quit(shared);
    }
}

/// Update the pause entry and the tooltip. Runs on the tray's thread.
fn set_paused_look(paused: bool) {
    PAUSE_ITEM.with(|p| {
        if let Some(item) = p.borrow().as_ref() {
            item.set_text(if paused {
                "Resume capturing"
            } else {
                "Pause capturing"
            });
        }
    });
    TRAY.with(|t| {
        if let Some(tray) = t.borrow().as_ref() {
            let tip = HOTKEY_ERROR.with(|h| tooltip(paused, h.borrow().as_deref()));
            let _ = tray.set_tooltip(Some(tip));
        }
    });
}

/// The tray tooltip: the app name, "(paused)" while paused, and a hotkey failure if any.
fn tooltip(paused: bool, hotkey_error: Option<&str>) -> String {
    let mut tip = APP_NAME.to_owned();
    if paused {
        tip.push_str(" (paused)");
    }
    if hotkey_error.is_some() {
        tip.push_str(" - hotkey unavailable, use Open");
    }
    tip
}

/// The menu line shown when the hotkey could not be registered.
fn hotkey_menu_text(error: &str) -> String {
    format!("Hotkey unavailable: {error}")
}

/// Remove the tray icon of this thread, if any (before exiting).
pub fn drop_tray() {
    let _ = TRAY.try_with(|t| t.borrow_mut().take());
}

/// Linux: run the tray in its own thread with a GTK main loop.
#[cfg(target_os = "linux")]
pub fn spawn(ctx: egui::Context, shared: Shared) {
    let spawned = std::thread::Builder::new()
        .name("tray".into())
        .spawn(move || {
            if let Err(e) = gtk::init() {
                eprintln!("maccy-alternative: cannot start GTK for the tray: {e}");
                return;
            }
            if let Err(e) = create(ctx, shared) {
                eprintln!("maccy-alternative: cannot create the tray icon: {e}");
                return;
            }
            gtk::main();
        });
    if let Err(e) = spawned {
        eprintln!("maccy-alternative: cannot start the tray thread: {e}");
    }
}

/// macOS and Windows: create the tray on the current (main) thread.
#[cfg(not(target_os = "linux"))]
pub fn spawn(ctx: egui::Context, shared: Shared) {
    if let Err(e) = create(ctx, shared) {
        eprintln!("maccy-alternative: cannot create the tray icon: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::{hotkey_menu_text, on_menu, tooltip, MenuId, MenuIds};
    use crate::app::platform;
    use crate::app::state::{lock, Shared, State, View};
    use eframe::egui;
    use maccy_alternative::store::Store;
    use std::sync::{Arc, Mutex};

    fn ids() -> MenuIds {
        MenuIds {
            open: MenuId::new("open"),
            pause: MenuId::new("pause"),
            clear: MenuId::new("clear"),
            settings: MenuId::new("settings"),
            quit: MenuId::new("quit"),
        }
    }

    fn hidden_state() -> Shared {
        // Nothing is written: the folder is only read, and it does not exist.
        let dir = std::env::temp_dir().join(format!(
            "maccy-alternative-tray-test-{}-never-created",
            std::process::id()
        ));
        Arc::new(Mutex::new(State::new(Store::new(dir))))
    }

    #[test]
    fn open_and_settings_use_the_shared_show_path() {
        let ctx = egui::Context::default();
        let ids = ids();
        for (id, view) in [
            (MenuId::new("open"), View::Popup),
            (MenuId::new("settings"), View::Settings),
        ] {
            let shared = hidden_state();
            let reveals = platform::reveals();
            on_menu(&ctx, &shared, &ids, &id);
            assert_eq!(platform::reveals(), reveals + 1, "{id:?} reveals natively");
            let s = lock(&shared);
            assert!(s.visible && s.opened);
            assert_eq!(s.view, view);
        }
    }

    #[test]
    fn pause_toggles_capturing_without_showing() {
        let ctx = egui::Context::default();
        let shared = hidden_state();
        let reveals = platform::reveals();
        on_menu(&ctx, &shared, &ids(), &MenuId::new("pause"));
        assert!(lock(&shared).history.is_paused());
        on_menu(&ctx, &shared, &ids(), &MenuId::new("pause"));
        assert!(!lock(&shared).history.is_paused());
        on_menu(&ctx, &shared, &ids(), &MenuId::new("unknown"));
        assert_eq!(platform::reveals(), reveals);
        assert!(!lock(&shared).visible);
    }

    #[test]
    fn tooltip_shows_pause_and_hotkey_failure() {
        assert_eq!(tooltip(false, None), "Maccy alternative");
        assert_eq!(tooltip(true, None), "Maccy alternative (paused)");
        let tip = tooltip(true, Some("cannot register the hotkey: taken"));
        assert!(tip.starts_with("Maccy alternative (paused)"));
        assert!(tip.contains("hotkey unavailable"));
    }

    #[test]
    fn menu_names_the_hotkey_failure() {
        let text = hotkey_menu_text("cannot register the hotkey: taken");
        assert_eq!(
            text,
            "Hotkey unavailable: cannot register the hotkey: taken"
        );
    }
}
