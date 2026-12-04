//! Tray (or menu-bar) icon with Open, Pause capturing, Clear, Settings and Quit.
//!
//! On macOS and Windows the tray is created on the main thread, inside eframe's creation
//! callback. On Linux it lives in its own thread running the GTK main loop. Either way the menu
//! event handler runs on the thread that created the tray, so the tray and the pause item are
//! kept in thread-locals there and updated from the handler.

use std::cell::RefCell;

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use super::state::{self, lock, Shared, View};

const NAME: &str = "Maccy alternative";

thread_local! {
    static TRAY: RefCell<Option<TrayIcon>> = const { RefCell::new(None) };
    static PAUSE_ITEM: RefCell<Option<MenuItem>> = const { RefCell::new(None) };
}

/// Create the tray on this thread and install the menu handler.
pub fn create(ctx: egui::Context, shared: Shared) -> Result<(), String> {
    let open = MenuItem::new("Open", true, None);
    let pause = MenuItem::new("Pause capturing", true, None);
    let clear = MenuItem::new("Clear", true, None);
    let settings = MenuItem::new("Settings", true, None);
    let quit = MenuItem::new("Quit", true, None);
    let menu = Menu::new();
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
        .with_tooltip(NAME)
        .with_icon(icon)
        .build()
        .map_err(|e| e.to_string())?;

    let ids = (
        open.id().clone(),
        pause.id().clone(),
        clear.id().clone(),
        settings.id().clone(),
        quit.id().clone(),
    );
    TRAY.with(|t| *t.borrow_mut() = Some(tray));
    PAUSE_ITEM.with(|p| *p.borrow_mut() = Some(pause));

    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let (open, pause, clear, settings, quit) = &ids;
        let id = &event.id;
        if id == open {
            state::show(&ctx, &shared, View::Popup);
        } else if id == pause {
            let paused = {
                let mut s = lock(&shared);
                let paused = !s.history.is_paused();
                s.history.set_paused(paused);
                paused
            };
            set_paused_look(paused);
            ctx.request_repaint();
        } else if id == clear {
            let s = &mut *lock(&shared);
            s.history.clear();
            s.save_history();
            ctx.request_repaint();
        } else if id == settings {
            state::show(&ctx, &shared, View::Settings);
        } else if id == quit {
            state::quit(&shared);
        }
    }));
    Ok(())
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
            let tip = if paused {
                format!("{NAME} (paused)")
            } else {
                NAME.to_owned()
            };
            let _ = tray.set_tooltip(Some(tip));
        }
    });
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
