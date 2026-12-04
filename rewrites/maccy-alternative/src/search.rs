//! Type-to-search filtering for the popup.

use crate::history::Item;

/// Items whose text contains `query` as a case-insensitive substring, in the order given
/// (display order). An empty or whitespace-only query returns every item.
pub fn search<'a>(items: &'a [Item], query: &str) -> Vec<&'a Item> {
    if query.trim().is_empty() {
        return items.iter().collect();
    }
    let needle = query.to_lowercase();
    items
        .iter()
        .filter(|i| i.text.to_lowercase().contains(&needle))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::{History, Offer};

    fn history(texts: &[&str]) -> History {
        let mut h = History::new(100);
        for (n, t) in texts.iter().enumerate() {
            h.offer(Offer::text(*t), n as u64);
        }
        h
    }

    fn found<'a>(items: &[&'a Item]) -> Vec<&'a str> {
        items.iter().map(|i| i.text.as_str()).collect()
    }

    #[test]
    fn case_insensitive_substring() {
        let h = history(&["Hello World", "say hello", "goodbye", "HELLO"]);
        assert_eq!(
            found(&search(h.items(), "hello")),
            ["HELLO", "say hello", "Hello World"]
        );
        assert_eq!(found(&search(h.items(), "LLO wo")), ["Hello World"]);
        assert_eq!(found(&search(h.items(), "dbye")), ["goodbye"]);
        assert!(search(h.items(), "missing").is_empty());
    }

    #[test]
    fn non_ascii_is_case_insensitive() {
        let h = history(&["Ärger", "straße"]);
        assert_eq!(found(&search(h.items(), "äR")), ["Ärger"]);
        assert_eq!(found(&search(h.items(), "STRAßE")), ["straße"]);
    }

    #[test]
    fn empty_query_returns_all_in_display_order() {
        let mut h = history(&["a", "b", "c"]);
        let a = h.items()[2].id;
        h.pin(a);
        assert_eq!(found(&search(h.items(), "")), ["a", "c", "b"]);
        assert_eq!(found(&search(h.items(), "   ")), ["a", "c", "b"]);
    }

    #[test]
    fn results_keep_pinned_first() {
        let mut h = history(&["cat one", "dog", "cat two"]);
        let one = h.items()[2].id;
        h.pin(one);
        assert_eq!(found(&search(h.items(), "cat")), ["cat one", "cat two"]);
    }
}
