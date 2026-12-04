//! User settings, saved as `settings.json`.

use serde::{Deserialize, Serialize};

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
}
