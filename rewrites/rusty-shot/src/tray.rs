//! The tray icon and its menu (`tray-icon`). On Linux the tray runs GTK on its own thread.

use crate::messages::APP_NAME;
use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

pub const ID_CAPTURE_REGION: &str = "capture-region";
pub const ID_CAPTURE_FULL: &str = "capture-full";
pub const ID_SETTINGS: &str = "settings";
pub const ID_QUIT: &str = "quit";
const ID_HOTKEY_NOTE: &str = "hotkey-unavailable";

/// One line of the tray menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    Item {
        id: &'static str,
        text: &'static str,
        enabled: bool,
    },
    Separator,
}

/// The tray menu's lines. On Wayland, a disabled line says the hotkey is unavailable; capture
/// from the menu still works.
fn entries(hotkey_unavailable: bool) -> Vec<Entry> {
    let item = |id, text, enabled| Entry::Item { id, text, enabled };
    let mut out = vec![
        item(ID_CAPTURE_REGION, "Capture region", true),
        item(ID_CAPTURE_FULL, "Capture full screen", true),
    ];
    if hotkey_unavailable {
        out.push(item(ID_HOTKEY_NOTE, "Hotkey unavailable on Wayland", false));
    }
    out.push(Entry::Separator);
    out.push(item(ID_SETTINGS, "Settings...", true));
    out.push(item(ID_QUIT, "Quit", true));
    out
}

fn menu(hotkey_unavailable: bool) -> Result<Menu, String> {
    let menu = Menu::new();
    for entry in entries(hotkey_unavailable) {
        let r = match entry {
            Entry::Item { id, text, enabled } => {
                menu.append(&MenuItem::with_id(id, text, enabled, None))
            }
            Entry::Separator => menu.append(&PredefinedMenuItem::separator()),
        };
        r.map_err(|e| e.to_string())?;
    }
    Ok(menu)
}

/// The tray icon's tooltip: the app's name.
fn tooltip() -> &'static str {
    APP_NAME
}

/// Builds the tray icon with Rusty's icon. On macOS and Windows, call on the main thread after
/// the event loop started.
pub fn build(hotkey_unavailable: bool) -> Result<TrayIcon, String> {
    const SIZE: u32 = 64;
    let icon = Icon::from_rgba(crate::icon::rgba(SIZE), SIZE, SIZE).map_err(|e| e.to_string())?;
    TrayIconBuilder::new()
        .with_menu(Box::new(menu(hotkey_unavailable)?))
        .with_tooltip(tooltip())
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

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(entries: &[Entry]) -> Vec<&'static str> {
        entries
            .iter()
            .map(|e| match e {
                Entry::Item { id, .. } => *id,
                Entry::Separator => "-",
            })
            .collect()
    }

    #[test]
    fn menu_offers_capture_settings_and_quit() {
        let e = entries(false);
        assert_eq!(
            ids(&e),
            [
                ID_CAPTURE_REGION,
                ID_CAPTURE_FULL,
                "-",
                ID_SETTINGS,
                ID_QUIT
            ]
        );
        assert!(
            e.iter()
                .all(|e| !matches!(e, Entry::Item { enabled: false, .. }))
        );
    }

    #[test]
    fn tooltip_names_the_app() {
        assert_eq!(tooltip(), "Rusty Shot");
    }

    #[test]
    fn wayland_menu_notes_the_hotkey_and_keeps_capture() {
        let e = entries(true);
        assert_eq!(&ids(&e)[..2], [ID_CAPTURE_REGION, ID_CAPTURE_FULL]);
        assert!(e.contains(&Entry::Item {
            id: ID_HOTKEY_NOTE,
            text: "Hotkey unavailable on Wayland",
            enabled: false,
        }));
        assert!(matches!(e[0], Entry::Item { enabled: true, .. }));
    }
}
