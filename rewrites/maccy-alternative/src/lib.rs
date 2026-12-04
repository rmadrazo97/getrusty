//! Core of the Maccy alternative clipboard manager: history, capture rules, search, storage,
//! settings and Rusty's icon. Nothing here needs a display or the system clipboard, so it is
//! fully covered by unit tests.

pub mod history;
pub mod icon;
pub mod search;
pub mod settings;
pub mod store;

pub use history::{History, Item, Offer, OfferResult, Watcher, MAX_TEXT_BYTES};
pub use search::search;
pub use settings::Settings;
