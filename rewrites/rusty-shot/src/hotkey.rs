//! The global capture hotkey (`global-hotkey`). On Wayland it is not registered and reports
//! [`HotkeyError::Unavailable`].

use crate::settings::{HotkeyKey, HotkeySpec, parse_hotkey};
use global_hotkey::GlobalHotKeyManager;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};

/// True for a Wayland session, from `WAYLAND_DISPLAY` and `XDG_SESSION_TYPE`.
pub fn is_wayland_env(wayland_display: Option<&str>, session_type: Option<&str>) -> bool {
    wayland_display.is_some_and(|d| !d.trim().is_empty())
        || session_type.is_some_and(|t| t.trim().eq_ignore_ascii_case("wayland"))
}

/// True when this process runs in a Linux Wayland session.
pub fn is_wayland() -> bool {
    if !cfg!(target_os = "linux") {
        return false;
    }
    let display = std::env::var("WAYLAND_DISPLAY").ok();
    let session = std::env::var("XDG_SESSION_TYPE").ok();
    is_wayland_env(display.as_deref(), session.as_deref())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotkeyError {
    /// Wayland: global hotkeys are not available.
    Unavailable,
    /// The text is not a valid hotkey.
    Invalid(String),
    /// The OS refused the registration (for example, it is taken).
    Failed(String),
}

/// The `global-hotkey` form of a parsed hotkey.
pub fn to_hotkey(spec: &HotkeySpec) -> HotKey {
    let mut mods = Modifiers::empty();
    if spec.cmd_or_ctrl {
        mods |= if cfg!(target_os = "macos") {
            Modifiers::SUPER
        } else {
            Modifiers::CONTROL
        };
    }
    if spec.cmd {
        mods |= Modifiers::SUPER;
    }
    if spec.ctrl {
        mods |= Modifiers::CONTROL;
    }
    if spec.alt {
        mods |= Modifiers::ALT;
    }
    if spec.shift {
        mods |= Modifiers::SHIFT;
    }
    HotKey::new(Some(mods), code(spec.key))
}

fn code(key: HotkeyKey) -> Code {
    const LETTERS: [Code; 26] = [
        Code::KeyA,
        Code::KeyB,
        Code::KeyC,
        Code::KeyD,
        Code::KeyE,
        Code::KeyF,
        Code::KeyG,
        Code::KeyH,
        Code::KeyI,
        Code::KeyJ,
        Code::KeyK,
        Code::KeyL,
        Code::KeyM,
        Code::KeyN,
        Code::KeyO,
        Code::KeyP,
        Code::KeyQ,
        Code::KeyR,
        Code::KeyS,
        Code::KeyT,
        Code::KeyU,
        Code::KeyV,
        Code::KeyW,
        Code::KeyX,
        Code::KeyY,
        Code::KeyZ,
    ];
    const DIGITS: [Code; 10] = [
        Code::Digit0,
        Code::Digit1,
        Code::Digit2,
        Code::Digit3,
        Code::Digit4,
        Code::Digit5,
        Code::Digit6,
        Code::Digit7,
        Code::Digit8,
        Code::Digit9,
    ];
    const FKEYS: [Code; 12] = [
        Code::F1,
        Code::F2,
        Code::F3,
        Code::F4,
        Code::F5,
        Code::F6,
        Code::F7,
        Code::F8,
        Code::F9,
        Code::F10,
        Code::F11,
        Code::F12,
    ];
    match key {
        HotkeyKey::Letter(c) => LETTERS[(c as u8 - b'A') as usize],
        HotkeyKey::Digit(d) => DIGITS[d as usize],
        HotkeyKey::F(n) => FKEYS[(n - 1) as usize],
    }
}

/// Owns the hotkey manager and the registered hotkey.
pub struct Hotkeys {
    manager: Option<GlobalHotKeyManager>,
    current: Option<HotKey>,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self::new()
    }
}

impl Hotkeys {
    /// Creates the manager, except on Wayland. On macOS, call on the main thread after the
    /// event loop started.
    pub fn new() -> Self {
        let manager = if is_wayland() {
            None
        } else {
            GlobalHotKeyManager::new().ok()
        };
        Self {
            manager,
            current: None,
        }
    }

    /// The id of the registered hotkey, as reported in `GlobalHotKeyEvent::id`.
    pub fn current_id(&self) -> Option<u32> {
        self.current.map(|h| h.id())
    }

    /// Registers `text` in place of the current hotkey. On failure the previous one stays.
    pub fn register(&mut self, text: &str) -> Result<u32, HotkeyError> {
        let spec = parse_hotkey(text).map_err(HotkeyError::Invalid)?;
        let Some(manager) = &self.manager else {
            return Err(if is_wayland() {
                HotkeyError::Unavailable
            } else {
                HotkeyError::Failed("the hotkey service could not start".into())
            });
        };
        let new = to_hotkey(&spec);
        if self.current == Some(new) {
            return Ok(new.id());
        }
        if let Some(old) = self.current.take() {
            let _ = manager.unregister(old);
            if let Err(e) = manager.register(new) {
                if manager.register(old).is_ok() {
                    self.current = Some(old);
                }
                return Err(HotkeyError::Failed(e.to_string()));
            }
        } else {
            manager
                .register(new)
                .map_err(|e| HotkeyError::Failed(e.to_string()))?;
        }
        self.current = Some(new);
        Ok(new.id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wayland_detection_from_environment() {
        assert!(is_wayland_env(Some("wayland-0"), None));
        assert!(is_wayland_env(None, Some("wayland")));
        assert!(is_wayland_env(None, Some("Wayland")));
        assert!(is_wayland_env(Some("wayland-1"), Some("x11")));
        assert!(!is_wayland_env(None, Some("x11")));
        assert!(!is_wayland_env(Some(""), Some("tty")));
        assert!(!is_wayland_env(None, None));
    }

    #[test]
    fn default_hotkey_maps_to_cmd_or_ctrl_shift_2() {
        let spec = parse_hotkey(crate::settings::DEFAULT_HOTKEY).unwrap();
        let primary = if cfg!(target_os = "macos") {
            Modifiers::SUPER
        } else {
            Modifiers::CONTROL
        };
        assert_eq!(
            to_hotkey(&spec),
            HotKey::new(Some(primary | Modifiers::SHIFT), Code::Digit2)
        );
        let f = parse_hotkey("Alt+F12").unwrap();
        assert_eq!(to_hotkey(&f), HotKey::new(Some(Modifiers::ALT), Code::F12));
        let z = parse_hotkey("Ctrl+z").unwrap();
        assert_eq!(
            to_hotkey(&z),
            HotKey::new(Some(Modifiers::CONTROL), Code::KeyZ)
        );
    }
}
