//! User settings, saved as `settings.json`.

use serde::{Deserialize, Serialize};

use crate::history::History;

/// Default number of unpinned items kept.
pub const DEFAULT_HISTORY_LIMIT: usize = 200;
/// Smallest allowed history limit.
pub const MIN_HISTORY_LIMIT: usize = 1;
/// Largest allowed history limit.
pub const MAX_HISTORY_LIMIT: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// How many unpinned items are kept. Pinned items do not count.
    pub history_limit: usize,
    /// Send the paste keystroke after picking an item.
    pub auto_paste: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            history_limit: DEFAULT_HISTORY_LIMIT,
            auto_paste: false,
        }
    }
}

impl Settings {
    /// Clamp a history limit into the allowed range.
    pub fn clamp_limit(limit: usize) -> usize {
        limit.clamp(MIN_HISTORY_LIMIT, MAX_HISTORY_LIMIT)
    }

    /// The history limit, clamped into the allowed range.
    pub fn effective_limit(&self) -> usize {
        Self::clamp_limit(self.history_limit)
    }
}

/// A history limit being edited in Settings. A drag changes the value many times per second;
/// applying each value would trim the history on the way down and lose items for good, even if
/// the drag comes back up. So the value is held here and applied by `commit` only when the drag
/// ends, the field loses focus or Settings closes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LimitEdit {
    pending: Option<usize>,
}

impl LimitEdit {
    /// The value to show: the pending one, or the saved limit.
    pub fn value(&self, settings: &Settings) -> usize {
        self.pending.unwrap_or(settings.history_limit)
    }

    /// Hold a new value (clamped) without applying it.
    pub fn set(&mut self, limit: usize) {
        self.pending = Some(Settings::clamp_limit(limit));
    }

    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Apply the held value to the settings and the history. Returns true when the limit
    /// changed (the caller saves).
    pub fn commit(&mut self, settings: &mut Settings, history: &mut History) -> bool {
        match self.pending.take() {
            Some(limit) if limit != settings.history_limit => {
                settings.history_limit = limit;
                history.set_limit(limit);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults() {
        let s = Settings::default();
        assert_eq!(s.history_limit, 200);
        assert!(!s.auto_paste);
    }

    #[test]
    fn limit_is_clamped() {
        assert_eq!(Settings::clamp_limit(0), 1);
        assert_eq!(Settings::clamp_limit(50), 50);
        assert_eq!(Settings::clamp_limit(1_000_000), 10_000);
    }

    #[test]
    fn missing_fields_use_defaults() {
        let s: Settings = serde_json::from_str("{\"auto_paste\": true}").unwrap();
        assert_eq!(s.history_limit, 200);
        assert!(s.auto_paste);
    }

    fn history_of(n: u64) -> History {
        let mut h = History::new(200);
        for i in 0..n {
            h.offer(crate::Offer::text(format!("t{i}")), i);
        }
        h
    }

    #[test]
    fn dragging_the_limit_down_and_back_keeps_all_items() {
        let mut settings = Settings::default();
        let mut history = history_of(50);
        let mut edit = LimitEdit::default();
        // One drag: every frame sets a new value, down to 1 and back up to 200.
        for limit in (1..=200).rev().chain(1..=200) {
            edit.set(limit);
            assert_eq!(history.len(), 50, "nothing is trimmed during the drag");
        }
        assert_eq!(edit.value(&settings), 200);
        assert!(!edit.commit(&mut settings, &mut history));
        assert_eq!(history.len(), 50);
        assert_eq!(settings.history_limit, 200);
        assert!(!edit.is_pending());
    }

    #[test]
    fn committing_a_lower_limit_trims_once() {
        let mut settings = Settings::default();
        let mut history = history_of(50);
        let mut edit = LimitEdit::default();
        edit.set(30);
        edit.set(10);
        assert_eq!(edit.value(&settings), 10);
        assert_eq!(history.len(), 50);
        assert!(edit.commit(&mut settings, &mut history));
        assert_eq!(settings.history_limit, 10);
        assert_eq!(history.len(), 10);
        assert_eq!(edit.value(&settings), 10);
        assert!(
            !edit.commit(&mut settings, &mut history),
            "nothing left to apply"
        );
    }

    #[test]
    fn pending_limit_is_clamped() {
        let mut edit = LimitEdit::default();
        edit.set(0);
        assert_eq!(edit.value(&Settings::default()), 1);
        edit.set(1_000_000);
        assert_eq!(edit.value(&Settings::default()), 10_000);
    }
}
