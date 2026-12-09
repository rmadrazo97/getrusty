//! The tray icon and its menu (`tray-icon`). On Linux the tray runs GTK on its own thread.

use crate::messages::APP_NAME;
use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub const ID_CAPTURE_REGION: &str = "capture-region";
pub const ID_CAPTURE_FULL: &str = "capture-full";
pub const ID_SETTINGS: &str = "settings";
pub const ID_QUIT: &str = "quit";
const ID_HOTKEY_NOTE: &str = "hotkey-unavailable";

fn menu(hotkey_unavailable: bool) -> Result<Menu, String> {
    let menu = Menu::new();
    let item = |id: &str, text: &str, enabled: bool| MenuItem::with_id(id, text, enabled, None);
    let e = |r: Result<(), tray_icon::menu::Error>| r.map_err(|e| e.to_string());
    e(menu.append(&item(ID_CAPTURE_REGION, "Capture region", true)))?;
    e(menu.append(&item(ID_CAPTURE_FULL, "Capture full screen", true)))?;
    if hotkey_unavailable {
        e(menu.append(&item(
            ID_HOTKEY_NOTE,
            "Hotkey unavailable on Wayland",
            false,
        )))?;
    }
    e(menu.append(&PredefinedMenuItem::separator()))?;
    e(menu.append(&item(ID_SETTINGS, "Settings...", true)))?;
    e(menu.append(&item(ID_QUIT, "Quit", true)))?;
    Ok(menu)
}

/// Builds the tray icon with Rusty's icon. On macOS and Windows, call on the main thread after
/// the event loop started.
pub fn build(hotkey_unavailable: bool) -> Result<TrayIcon, String> {
    const SIZE: u32 = 64;
    let icon = Icon::from_rgba(crate::icon::rgba(SIZE), SIZE, SIZE).map_err(|e| e.to_string())?;
    TrayIconBuilder::new()
        .with_menu(Box::new(menu(hotkey_unavailable)?))
        .with_tooltip(APP_NAME)
        .with_icon(icon)
        .build()
        .map_err(|e| e.to_string())
}

/// Linux: runs GTK and the tray on their own thread, as `tray-icon` requires. Errors are
/// reported through `on_error`.
#[cfg(target_os = "linux")]
pub fn spawn_linux(hotkey_unavailable: bool, on_error: impl FnOnce(String) + Send + 'static) {
    std::thread::spawn(move || {
        if let Err(e) = gtk::init() {
            on_error(format!("GTK could not start: {e}"));
            return;
        }
        match build(hotkey_unavailable) {
            Ok(_tray) => gtk::main(),
            Err(e) => on_error(e),
        }
    });
}
