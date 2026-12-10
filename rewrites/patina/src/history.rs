//! Clipboard history and the rules for what gets captured.
//!
//! Display order: pinned items first, in the order they were pinned (earliest pin on top), then
//! unpinned items, most recently copied first. `History` keeps its items in that order at all
//! times, so `items()` is ready to show.

use std::cmp::Reverse;

use serde::{Deserialize, Serialize};

use crate::settings::{Settings, DEFAULT_HISTORY_LIMIT};

/// Text larger than this (1 MiB) is not captured.
pub const MAX_TEXT_BYTES: usize = 1024 * 1024;

/// One entry of the history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// Unique id within the history.
    pub id: u64,
    /// The copied text.
    pub text: String,
    /// Pin sequence number; `None` when the item is not pinned. Lower numbers were pinned first.
    #[serde(default)]
    pub pinned_at: Option<u64>,
    /// When the text was first copied (Unix seconds).
    pub first_copied: u64,
    /// When the text was last copied or picked (Unix seconds).
    pub last_copied: u64,
}

impl Item {
    pub fn is_pinned(&self) -> bool {
        self.pinned_at.is_some()
    }
}

/// Clipboard text offered to the history, with the markers the platform reported.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Offer {
    pub text: String,
    /// The source marked the data as transient (for example, a temporary value).
    pub transient: bool,
    /// The source marked the data as concealed (for example, a password).
    pub concealed: bool,
}

impl Offer {
    /// Plain text with no markers.
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }
}

/// Why an offer was not stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ignored {
    Paused,
    Transient,
    Concealed,
    Blank,
    TooLarge,
}

/// What `History::offer` did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferResult {
    /// New text, stored as the newest unpinned item.
    Added(u64),
    /// Text already in the history; the item moved to the top (or, if pinned, kept its place).
    Moved(u64),
    /// Nothing stored.
    Ignored(Ignored),
}

/// The clipboard history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    items: Vec<Item>,
    limit: usize,
    paused: bool,
    next_id: u64,
    next_pin: u64,
}

impl Default for History {
    fn default() -> Self {
        Self::new(DEFAULT_HISTORY_LIMIT)
    }
}

impl History {
    /// An empty history that keeps at most `limit` unpinned items.
    pub fn new(limit: usize) -> Self {
        Self {
            items: Vec::new(),
            limit: Settings::clamp_limit(limit),
            paused: false,
            next_id: 1,
            next_pin: 1,
        }
    }

    /// Build a history from saved items. Items are put in display order, duplicate ids and
    /// duplicate texts are dropped, and the limit is applied.
    pub fn from_items(items: Vec<Item>, limit: usize) -> Self {
        let mut seen_ids = std::collections::HashSet::new();
        let mut seen_text = std::collections::HashSet::new();
        let mut pinned = Vec::new();
        let mut unpinned = Vec::new();
        for item in items {
            if !seen_ids.insert(item.id) || !seen_text.insert(item.text.clone()) {
                continue;
            }
            if item.is_pinned() {
                pinned.push(item);
            } else {
                unpinned.push(item);
            }
        }
        pinned.sort_by_key(|i| i.pinned_at);
        // Stable sort keeps the saved order for equal timestamps.
        unpinned.sort_by_key(|i| Reverse(i.last_copied));
        let next_id = pinned
            .iter()
            .chain(unpinned.iter())
            .map(|i| i.id)
            .max()
            .unwrap_or(0)
            + 1;
        let next_pin = pinned.iter().filter_map(|i| i.pinned_at).max().unwrap_or(0) + 1;
        pinned.extend(unpinned);
        let mut history = Self {
            items: pinned,
            limit: Settings::clamp_limit(limit),
            paused: false,
            next_id,
            next_pin,
        };
        history.trim();
        history
    }

    /// Merge items loaded late (after a failed first load) into this history. Saved items keep
    /// their ids and pins; items captured since start are renumbered after them. Text in both
    /// keeps the saved item, with the later `last_copied`. Paused state and the limit stay.
    pub fn merge_saved(&mut self, saved: Vec<Item>) {
        let id_base = saved.iter().map(|i| i.id).max().unwrap_or(0);
        let pin_base = saved.iter().filter_map(|i| i.pinned_at).max().unwrap_or(0);
        let mut merged = saved;
        for mut item in std::mem::take(&mut self.items) {
            if let Some(old) = merged.iter_mut().find(|o| o.text == item.text) {
                old.last_copied = old.last_copied.max(item.last_copied);
                if old.pinned_at.is_none() {
                    old.pinned_at = item.pinned_at.map(|p| p + pin_base);
                }
                continue;
            }
            item.id += id_base;
            item.pinned_at = item.pinned_at.map(|p| p + pin_base);
            merged.push(item);
        }
        let paused = self.paused;
        *self = Self::from_items(merged, self.limit);
        self.paused = paused;
    }

    /// All items in display order.
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn get(&self, id: u64) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Change the limit (clamped to 1..=10,000). Lowering it trims at once.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = Settings::clamp_limit(limit);
        self.trim();
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// While paused, every offer is ignored.
    pub fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// Offer clipboard text to the history at time `now` (Unix seconds).
    pub fn offer(&mut self, offer: Offer, now: u64) -> OfferResult {
        if self.paused {
            return OfferResult::Ignored(Ignored::Paused);
        }
        if offer.transient {
            return OfferResult::Ignored(Ignored::Transient);
        }
        if offer.concealed {
            return OfferResult::Ignored(Ignored::Concealed);
        }
        if offer.text.trim().is_empty() {
            return OfferResult::Ignored(Ignored::Blank);
        }
        if offer.text.len() > MAX_TEXT_BYTES {
            return OfferResult::Ignored(Ignored::TooLarge);
        }
        if let Some(pos) = self.items.iter().position(|i| i.text == offer.text) {
            let id = self.items[pos].id;
            self.touch_at(pos, now);
            return OfferResult::Moved(id);
        }
        let id = self.next_id;
        self.next_id += 1;
        let item = Item {
            id,
            text: offer.text,
            pinned_at: None,
            first_copied: now,
            last_copied: now,
        };
        let at = self.first_unpinned();
        self.items.insert(at, item);
        self.trim();
        OfferResult::Added(id)
    }

    /// Mark an item as copied again at `now`, as picking it does: an unpinned item moves to
    /// the top of the unpinned items; a pinned item keeps its place. Works while paused, since
    /// picking is an explicit user action. Returns false if the id is unknown.
    pub fn touch(&mut self, id: u64, now: u64) -> bool {
        match self.position(id) {
            Some(pos) => {
                self.touch_at(pos, now);
                true
            }
            None => false,
        }
    }

    /// Pin an item. It goes to the end of the pinned items. Returns false if the id is unknown
    /// or the item is already pinned.
    pub fn pin(&mut self, id: u64) -> bool {
        let Some(pos) = self.position(id) else {
            return false;
        };
        if self.items[pos].is_pinned() {
            return false;
        }
        let mut item = self.items.remove(pos);
        item.pinned_at = Some(self.next_pin);
        self.next_pin += 1;
        let at = self.first_unpinned();
        self.items.insert(at, item);
        true
    }

    /// Unpin an item. It returns to the unpinned items by its `last_copied`. Returns false if
    /// the id is unknown or the item is not pinned.
    pub fn unpin(&mut self, id: u64) -> bool {
        let Some(pos) = self.position(id) else {
            return false;
        };
        if !self.items[pos].is_pinned() {
            return false;
        }
        let mut item = self.items.remove(pos);
        item.pinned_at = None;
        let start = self.first_unpinned();
        let at = self.items[start..]
            .iter()
            .position(|i| i.last_copied < item.last_copied)
            .map_or(self.items.len(), |p| start + p);
        self.items.insert(at, item);
        self.trim();
        true
    }

    /// Pin an unpinned item or unpin a pinned one. Returns false if the id is unknown.
    pub fn toggle_pin(&mut self, id: u64) -> bool {
        match self.get(id).map(Item::is_pinned) {
            Some(true) => self.unpin(id),
            Some(false) => self.pin(id),
            None => false,
        }
    }

    /// Delete one item. Returns false if the id is unknown.
    pub fn delete(&mut self, id: u64) -> bool {
        match self.position(id) {
            Some(pos) => {
                self.items.remove(pos);
                true
            }
            None => false,
        }
    }

    /// Remove every unpinned item. Pinned items stay.
    pub fn clear(&mut self) {
        self.items.retain(Item::is_pinned);
    }

    fn position(&self, id: u64) -> Option<usize> {
        self.items.iter().position(|i| i.id == id)
    }

    fn first_unpinned(&self) -> usize {
        self.items
            .iter()
            .position(|i| !i.is_pinned())
            .unwrap_or(self.items.len())
    }

    fn touch_at(&mut self, pos: usize, now: u64) {
        self.items[pos].last_copied = now.max(self.items[pos].last_copied);
        if !self.items[pos].is_pinned() {
            let item = self.items.remove(pos);
            let at = self.first_unpinned();
            self.items.insert(at, item);
        }
    }

    /// Drop the oldest unpinned items beyond the limit.
    fn trim(&mut self) {
        let start = self.first_unpinned();
        let keep = start + self.limit;
        if self.items.len() > keep {
            self.items.truncate(keep);
        }
    }
}

/// Tracks the last clipboard text seen, so an unchanged clipboard is offered only once.
///
/// The watcher sees every change, also while capture is paused; the history ignores offers made
/// while paused. So text copied during a pause is not captured after resuming.
#[derive(Debug, Clone, Default)]
pub struct Watcher {
    last: Option<String>,
}

impl Watcher {
    pub fn new() -> Self {
        Self::default()
    }

    /// Report the current clipboard text and its markers. Returns an offer when the text
    /// differs from the last text seen.
    pub fn observe(&mut self, text: &str, transient: bool, concealed: bool) -> Option<Offer> {
        if self.last.as_deref() == Some(text) {
            return None;
        }
        self.last = Some(text.to_owned());
        Some(Offer {
            text: text.to_owned(),
            transient,
            concealed,
        })
    }

    /// Record text the app itself wrote to the clipboard, so it is not offered again.
    pub fn remember(&mut self, text: &str) {
        self.last = Some(text.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(h: &History) -> Vec<&str> {
        h.items().iter().map(|i| i.text.as_str()).collect()
    }

    fn add(h: &mut History, text: &str, now: u64) -> u64 {
        match h.offer(Offer::text(text), now) {
            OfferResult::Added(id) | OfferResult::Moved(id) => id,
            other => panic!("offer of {text:?} was {other:?}"),
        }
    }

    #[test]
    fn new_text_goes_on_top() {
        let mut h = History::new(10);
        add(&mut h, "a", 1);
        add(&mut h, "b", 2);
        add(&mut h, "c", 3);
        assert_eq!(texts(&h), ["c", "b", "a"]);
    }

    #[test]
    fn default_limit_is_200() {
        let mut h = History::default();
        assert_eq!(h.limit(), 200);
        for n in 0..250 {
            add(&mut h, &format!("item {n}"), n);
        }
        assert_eq!(h.len(), 200);
        assert_eq!(h.items()[0].text, "item 249");
        assert_eq!(h.items()[199].text, "item 50");
    }

    #[test]
    fn limit_evicts_oldest_unpinned() {
        let mut h = History::new(3);
        add(&mut h, "a", 1);
        add(&mut h, "b", 2);
        add(&mut h, "c", 3);
        add(&mut h, "d", 4);
        assert_eq!(texts(&h), ["d", "c", "b"]);
    }

    #[test]
    fn pinned_items_do_not_count_and_are_never_evicted() {
        let mut h = History::new(2);
        let a = add(&mut h, "a", 1);
        assert!(h.pin(a));
        add(&mut h, "b", 2);
        add(&mut h, "c", 3);
        add(&mut h, "d", 4);
        assert_eq!(texts(&h), ["a", "d", "c"]);
    }

    #[test]
    fn lowering_the_limit_trims_at_once() {
        let mut h = History::new(10);
        for (n, t) in ["a", "b", "c", "d", "e"].iter().enumerate() {
            add(&mut h, t, n as u64);
        }
        h.set_limit(2);
        assert_eq!(texts(&h), ["e", "d"]);
        h.set_limit(0);
        assert_eq!(h.limit(), 1);
        assert_eq!(texts(&h), ["e"]);
    }

    #[test]
    fn unpinned_duplicate_moves_to_top() {
        let mut h = History::new(10);
        let a = add(&mut h, "a", 1);
        add(&mut h, "b", 2);
        add(&mut h, "c", 3);
        assert_eq!(h.offer(Offer::text("a"), 4), OfferResult::Moved(a));
        assert_eq!(texts(&h), ["a", "c", "b"]);
        assert_eq!(h.len(), 3);
        let item = h.get(a).unwrap();
        assert_eq!(item.first_copied, 1);
        assert_eq!(item.last_copied, 4);
    }

    #[test]
    fn pinned_duplicate_stays_in_place() {
        let mut h = History::new(10);
        let a = add(&mut h, "a", 1);
        let b = add(&mut h, "b", 2);
        h.pin(a);
        h.pin(b);
        add(&mut h, "c", 3);
        assert_eq!(h.offer(Offer::text("a"), 4), OfferResult::Moved(a));
        assert_eq!(texts(&h), ["a", "b", "c"]);
        assert_eq!(h.get(a).unwrap().last_copied, 4);
        assert!(h.get(a).unwrap().is_pinned());
    }

    #[test]
    fn pinned_items_come_first_in_pin_order() {
        let mut h = History::new(10);
        let a = add(&mut h, "a", 1);
        let b = add(&mut h, "b", 2);
        let c = add(&mut h, "c", 3);
        add(&mut h, "d", 4);
        h.pin(b);
        h.pin(a);
        h.pin(c);
        assert_eq!(texts(&h), ["b", "a", "c", "d"]);
        // Re-pinning puts the item at the end of the pinned items.
        h.unpin(b);
        h.pin(b);
        assert_eq!(texts(&h), ["a", "c", "b", "d"]);
        assert!(!h.pin(b), "already pinned");
    }

    #[test]
    fn unpin_returns_item_by_last_copied() {
        let mut h = History::new(10);
        add(&mut h, "a", 1);
        let b = add(&mut h, "b", 2);
        add(&mut h, "c", 3);
        h.pin(b);
        assert_eq!(texts(&h), ["b", "c", "a"]);
        assert!(h.unpin(b));
        assert_eq!(texts(&h), ["c", "b", "a"]);
        assert!(!h.unpin(b), "not pinned");
        assert!(h.toggle_pin(b));
        assert!(h.get(b).unwrap().is_pinned());
        assert!(h.toggle_pin(b));
        assert!(!h.get(b).unwrap().is_pinned());
    }

    #[test]
    fn clear_keeps_pinned_items() {
        let mut h = History::new(10);
        let a = add(&mut h, "a", 1);
        add(&mut h, "b", 2);
        let c = add(&mut h, "c", 3);
        h.pin(c);
        h.pin(a);
        h.clear();
        assert_eq!(texts(&h), ["c", "a"]);
        assert!(h.items().iter().all(Item::is_pinned));
    }

    #[test]
    fn delete_one_item() {
        let mut h = History::new(10);
        add(&mut h, "a", 1);
        let b = add(&mut h, "b", 2);
        add(&mut h, "c", 3);
        assert!(h.delete(b));
        assert_eq!(texts(&h), ["c", "a"]);
        assert!(!h.delete(b), "already gone");
        assert!(h.get(b).is_none());
    }

    #[test]
    fn ids_are_unique() {
        let mut h = History::new(10);
        let a = add(&mut h, "a", 1);
        h.delete(a);
        let b = add(&mut h, "b", 2);
        assert_ne!(a, b);
    }

    #[test]
    fn paused_offers_are_ignored() {
        let mut h = History::new(10);
        h.set_paused(true);
        assert!(h.is_paused());
        assert_eq!(
            h.offer(Offer::text("secret"), 1),
            OfferResult::Ignored(Ignored::Paused)
        );
        assert!(h.is_empty());
        h.set_paused(false);
        add(&mut h, "after", 2);
        assert_eq!(texts(&h), ["after"]);
    }

    #[test]
    fn paused_duplicate_does_not_move() {
        let mut h = History::new(10);
        add(&mut h, "a", 1);
        add(&mut h, "b", 2);
        h.set_paused(true);
        h.offer(Offer::text("a"), 3);
        assert_eq!(texts(&h), ["b", "a"]);
    }

    #[test]
    fn transient_and_concealed_offers_are_ignored() {
        let mut h = History::new(10);
        let transient = Offer {
            text: "one-time code".into(),
            transient: true,
            concealed: false,
        };
        let concealed = Offer {
            text: "password".into(),
            transient: false,
            concealed: true,
        };
        assert_eq!(
            h.offer(transient, 1),
            OfferResult::Ignored(Ignored::Transient)
        );
        assert_eq!(
            h.offer(concealed, 2),
            OfferResult::Ignored(Ignored::Concealed)
        );
        assert!(h.is_empty());
    }

    #[test]
    fn concealed_duplicate_does_not_move() {
        let mut h = History::new(10);
        add(&mut h, "a", 1);
        add(&mut h, "b", 2);
        let concealed = Offer {
            text: "a".into(),
            transient: false,
            concealed: true,
        };
        h.offer(concealed, 3);
        assert_eq!(texts(&h), ["b", "a"]);
    }

    #[test]
    fn blank_and_huge_text_are_ignored() {
        let mut h = History::new(10);
        assert_eq!(
            h.offer(Offer::text(""), 1),
            OfferResult::Ignored(Ignored::Blank)
        );
        assert_eq!(
            h.offer(Offer::text("  \n\t "), 1),
            OfferResult::Ignored(Ignored::Blank)
        );
        let huge = "x".repeat(MAX_TEXT_BYTES + 1);
        assert_eq!(
            h.offer(Offer::text(huge), 1),
            OfferResult::Ignored(Ignored::TooLarge)
        );
        let max = "x".repeat(MAX_TEXT_BYTES);
        assert!(matches!(
            h.offer(Offer::text(max), 1),
            OfferResult::Added(_)
        ));
        assert_eq!(h.len(), 1);
    }

    #[test]
    fn touch_moves_item_to_top_even_when_paused() {
        let mut h = History::new(10);
        let a = add(&mut h, "a", 1);
        add(&mut h, "b", 2);
        h.set_paused(true);
        assert!(h.touch(a, 5));
        assert_eq!(texts(&h), ["a", "b"]);
        assert_eq!(h.get(a).unwrap().last_copied, 5);
        assert!(!h.touch(999, 5));
    }

    #[test]
    fn from_items_restores_display_order() {
        let item = |id, text: &str, pinned_at, last| Item {
            id,
            text: text.into(),
            pinned_at,
            first_copied: 0,
            last_copied: last,
        };
        let h = History::from_items(
            vec![
                item(1, "old", None, 1),
                item(2, "p2", Some(7), 2),
                item(3, "new", None, 9),
                item(4, "p1", Some(3), 3),
                item(5, "new", None, 10), // duplicate text is dropped
            ],
            10,
        );
        assert_eq!(texts(&h), ["p1", "p2", "new", "old"]);
        let mut h = h;
        let id = add(&mut h, "fresh", 11);
        assert!(id > 4, "new ids do not reuse kept ids");
        let old = h.items().iter().find(|i| i.text == "old").unwrap().id;
        h.pin(old);
        assert_eq!(h.get(old).unwrap().pinned_at, Some(8));
    }

    #[test]
    fn merge_saved_keeps_saved_and_new_items() {
        let mut saved = History::new(10);
        add(&mut saved, "old", 1);
        let p = add(&mut saved, "pinned", 2);
        add(&mut saved, "both", 3);
        saved.pin(p);

        let mut h = History::new(10);
        add(&mut h, "both", 8);
        add(&mut h, "fresh", 9);
        h.set_paused(true);
        h.merge_saved(saved.items().to_vec());

        assert_eq!(texts(&h), ["pinned", "fresh", "both", "old"]);
        assert_eq!(h.items()[2].last_copied, 8);
        assert!(h.is_paused());
        let mut ids: Vec<_> = h.items().iter().map(|i| i.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 4, "ids stay unique");
    }

    #[test]
    fn watcher_offers_only_changes() {
        let mut w = Watcher::new();
        assert_eq!(w.observe("a", false, false), Some(Offer::text("a")));
        assert_eq!(w.observe("a", false, false), None);
        assert!(w.observe("b", false, false).is_some());
        w.remember("c");
        assert_eq!(w.observe("c", false, false), None);
    }

    #[test]
    fn watcher_passes_markers_through() {
        let mut w = Watcher::new();
        let offer = w.observe("pw", false, true).unwrap();
        assert!(offer.concealed);
        let mut h = History::new(10);
        assert_eq!(h.offer(offer, 1), OfferResult::Ignored(Ignored::Concealed));
        assert!(h.is_empty());
    }

    #[test]
    fn text_copied_during_pause_is_not_captured_after_resume() {
        let mut w = Watcher::new();
        let mut h = History::new(10);
        if let Some(o) = w.observe("before", false, false) {
            h.offer(o, 1);
        }
        h.set_paused(true);
        if let Some(o) = w.observe("during pause", false, false) {
            assert_eq!(h.offer(o, 2), OfferResult::Ignored(Ignored::Paused));
        }
        h.set_paused(false);
        // The clipboard still holds the text copied during the pause.
        assert_eq!(w.observe("during pause", false, false), None);
        assert_eq!(texts(&h), ["before"]);
        // A new copy after resuming is captured.
        if let Some(o) = w.observe("after", false, false) {
            h.offer(o, 3);
        }
        assert_eq!(texts(&h), ["after", "before"]);
    }
}
