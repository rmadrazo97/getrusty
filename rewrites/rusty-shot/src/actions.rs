//! Maps editor key presses to actions, kept pure so the send shortcuts are unit-tested.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Enter,
    Escape,
    C,
    S,
    Z,
    Y,
    Other,
}

/// Modifier state. `command` is Cmd on macOS and Ctrl elsewhere; `ctrl` is the physical Ctrl
/// key on every platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods {
    pub command: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Mods {
    pub const NONE: Mods = Mods {
        command: false,
        ctrl: false,
        shift: false,
        alt: false,
    };

    fn any(&self) -> bool {
        self.command || self.ctrl || self.shift || self.alt
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorAction {
    /// Copy the exported image and close the editor (Enter).
    CopyAndClose,
    /// Copy and keep the editor open (Cmd/Ctrl+C).
    Copy,
    /// Save a PNG (Cmd/Ctrl+S).
    Save,
    Undo,
    Redo,
    /// Close without copying (Esc).
    Cancel,
    None,
}

/// The action for `key` with `mods`. While a text box is being edited, keys belong to the text
/// box: Enter finishes the text instead of copying, so this returns `None`.
pub fn map(key: Key, mods: Mods, editing_text: bool) -> EditorAction {
    if editing_text {
        return EditorAction::None;
    }
    let cmd = mods.command || mods.ctrl;
    match key {
        Key::Enter if !mods.any() => EditorAction::CopyAndClose,
        Key::Escape if !mods.any() => EditorAction::Cancel,
        Key::C if cmd && !mods.shift && !mods.alt => EditorAction::Copy,
        Key::S if cmd && !mods.shift && !mods.alt => EditorAction::Save,
        Key::Z if cmd && mods.shift => EditorAction::Redo,
        Key::Z if cmd => EditorAction::Undo,
        Key::Y if mods.ctrl || (mods.command && !cfg!(target_os = "macos")) => EditorAction::Redo,
        _ => EditorAction::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CMD: Mods = Mods {
        command: true,
        ctrl: !cfg!(target_os = "macos"),
        shift: false,
        alt: false,
    };
    const CMD_SHIFT: Mods = Mods { shift: true, ..CMD };
    const CTRL: Mods = Mods {
        command: !cfg!(target_os = "macos"),
        ctrl: true,
        shift: false,
        alt: false,
    };

    #[test]
    fn enter_copies_and_closes_unless_editing_text() {
        assert_eq!(
            map(Key::Enter, Mods::NONE, false),
            EditorAction::CopyAndClose
        );
        assert_eq!(map(Key::Enter, Mods::NONE, true), EditorAction::None);
    }

    #[test]
    fn send_shortcuts() {
        assert_eq!(map(Key::C, CMD, false), EditorAction::Copy);
        assert_eq!(map(Key::S, CMD, false), EditorAction::Save);
        assert_eq!(map(Key::C, Mods::NONE, false), EditorAction::None);
        assert_eq!(map(Key::S, Mods::NONE, false), EditorAction::None);
        assert_eq!(map(Key::Escape, Mods::NONE, false), EditorAction::Cancel);
    }

    #[test]
    fn undo_and_redo_shortcuts() {
        assert_eq!(map(Key::Z, CMD, false), EditorAction::Undo);
        assert_eq!(map(Key::Z, CMD_SHIFT, false), EditorAction::Redo);
        assert_eq!(map(Key::Y, CTRL, false), EditorAction::Redo);
        assert_eq!(map(Key::Z, Mods::NONE, false), EditorAction::None);
        assert_eq!(map(Key::Y, Mods::NONE, false), EditorAction::None);
    }

    #[test]
    fn other_keys_do_nothing() {
        assert_eq!(map(Key::Other, CMD, false), EditorAction::None);
        assert_eq!(map(Key::C, CMD, true), EditorAction::None);
    }
}
