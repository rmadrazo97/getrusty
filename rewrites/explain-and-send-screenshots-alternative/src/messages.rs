//! User-facing texts for platform limits and errors. Pure: chosen from a platform and an error
//! kind.

pub const APP_NAME: &str = "Explain and Send Screenshots alternative";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Windows,
    LinuxX11,
    LinuxWayland,
}

impl Platform {
    /// The platform this build runs on; on Linux, `wayland` picks the session type.
    pub fn detect(wayland: bool) -> Self {
        if cfg!(target_os = "macos") {
            Platform::MacOs
        } else if cfg!(windows) {
            Platform::Windows
        } else if wayland {
            Platform::LinuxWayland
        } else {
            Platform::LinuxX11
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorKind {
    /// Capture failed or Screen Recording access is missing.
    CaptureFailed(String),
    /// macOS reported that Screen Recording access is missing.
    CapturePermission,
    /// The global hotkey cannot be used (Wayland).
    HotkeyUnavailable,
    /// The hotkey could not be registered, for example because it is taken.
    HotkeyFailed {
        hotkey: String,
        error: String,
    },
    SaveFailed(String),
    ClipboardFailed(String),
    SettingsWarning(String),
    /// The tray icon could not be created.
    TrayFailed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    pub title: String,
    pub body: String,
}

impl Message {
    fn new(title: &str, body: String) -> Self {
        Self {
            title: title.to_string(),
            body,
        }
    }
}

fn screen_recording() -> String {
    format!(
        "{APP_NAME} needs the Screen Recording permission to take screenshots.\n\n\
         Open System Settings > Privacy & Security > Screen Recording, turn on \
         \"{APP_NAME}\", then quit and reopen the app."
    )
}

/// The message to show for `kind` on `platform`.
pub fn message(platform: Platform, kind: &ErrorKind) -> Message {
    match (platform, kind) {
        (Platform::MacOs, ErrorKind::CapturePermission | ErrorKind::CaptureFailed(_)) => {
            Message::new("Screen Recording permission needed", screen_recording())
        }
        (Platform::LinuxWayland, ErrorKind::CaptureFailed(_) | ErrorKind::CapturePermission) => {
            Message::new(
                "Screen capture unavailable on Wayland",
                format!(
                    "Direct screen capture did not work in this Wayland session ({e}).\n\n\
                     Allow the screenshot prompt your desktop shows when you choose Capture in \
                     the tray menu, or log in with an X11 session for full support.",
                    e = match kind {
                        ErrorKind::CaptureFailed(e) => e.as_str(),
                        _ => "access denied",
                    }
                ),
            )
        }
        (_, ErrorKind::CapturePermission) => Message::new(
            "Screen capture failed",
            "Access to the screen was denied.".to_string(),
        ),
        (_, ErrorKind::CaptureFailed(e)) => Message::new(
            "Screen capture failed",
            format!("The screenshot failed: {e}"),
        ),
        (_, ErrorKind::HotkeyUnavailable) => Message::new(
            "Hotkey unavailable on Wayland",
            "Wayland does not let apps register a global hotkey, so the capture hotkey is off.\n\n\
             Capture from the tray icon menu instead (Capture region or Capture full screen). \
             For the hotkey, log in with an X11 session."
                .to_string(),
        ),
        (_, ErrorKind::HotkeyFailed { hotkey, error }) => Message::new(
            "Hotkey not registered",
            format!(
                "The hotkey {hotkey} could not be registered ({error}). Another app may use it. \
                 Choose a different one in Settings, or capture from the tray icon menu."
            ),
        ),
        (_, ErrorKind::SaveFailed(e)) => {
            Message::new("Could not save", format!("The PNG was not saved: {e}"))
        }
        (_, ErrorKind::ClipboardFailed(e)) => Message::new(
            "Could not copy",
            format!("The image was not copied to the clipboard: {e}"),
        ),
        (_, ErrorKind::SettingsWarning(w)) => Message::new("Settings", w.clone()),
        (_, ErrorKind::TrayFailed(e)) => Message::new(
            "Tray icon unavailable",
            format!("The tray icon could not be created: {e}"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_capture_errors_explain_screen_recording() {
        for kind in [
            ErrorKind::CapturePermission,
            ErrorKind::CaptureFailed("boom".into()),
        ] {
            let m = message(Platform::MacOs, &kind);
            assert!(m.title.contains("Screen Recording"));
            assert!(m.body.contains("Screen Recording"));
            assert!(
                m.body
                    .contains("System Settings > Privacy & Security > Screen Recording")
            );
            assert!(m.body.contains(APP_NAME));
            assert!(m.body.contains("quit and reopen"));
        }
    }

    #[test]
    fn wayland_messages() {
        let hk = message(Platform::LinuxWayland, &ErrorKind::HotkeyUnavailable);
        assert!(hk.title.contains("Hotkey unavailable on Wayland"));
        assert!(hk.body.contains("tray"));
        let cap = message(
            Platform::LinuxWayland,
            &ErrorKind::CaptureFailed("portal said no".into()),
        );
        assert!(cap.title.contains("Wayland"));
        assert!(cap.body.contains("portal said no"));
        assert!(cap.body.contains("X11"));
    }

    #[test]
    fn other_errors_show_their_text() {
        let m = message(
            Platform::Windows,
            &ErrorKind::CaptureFailed("no GPU".into()),
        );
        assert!(m.body.contains("no GPU"));
        let m = message(
            Platform::LinuxX11,
            &ErrorKind::SaveFailed("disk full".into()),
        );
        assert!(m.body.contains("disk full"));
        let m = message(Platform::MacOs, &ErrorKind::ClipboardFailed("busy".into()));
        assert!(m.body.contains("busy"));
        let m = message(
            Platform::Windows,
            &ErrorKind::HotkeyFailed {
                hotkey: "Ctrl+Shift+2".into(),
                error: "taken".into(),
            },
        );
        assert!(m.body.contains("Ctrl+Shift+2") && m.body.contains("taken"));
    }

    #[test]
    fn tray_failure_is_reported_as_such_on_every_platform() {
        for platform in [
            Platform::MacOs,
            Platform::Windows,
            Platform::LinuxX11,
            Platform::LinuxWayland,
        ] {
            let m = message(platform, &ErrorKind::TrayFailed("no status bar".into()));
            assert_eq!(m.title, "Tray icon unavailable");
            assert!(m.body.contains("tray icon could not be created"));
            assert!(m.body.contains("no status bar"));
        }
    }

    #[test]
    fn platform_detection_follows_the_session() {
        if cfg!(target_os = "linux") {
            assert_eq!(Platform::detect(true), Platform::LinuxWayland);
            assert_eq!(Platform::detect(false), Platform::LinuxX11);
        }
    }
}
