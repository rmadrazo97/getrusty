//! Package-time helper: writes Rusty's icon as the PNG sizes of a macOS `.iconset` folder, for
//! `iconutil`. Usage: `cargo run --example iconset -- <dir>.iconset`. All of the work is in
//! the library (`esa::icon`), where it is unit-tested; this example is only its entry point.

pub use esa::icon::iconset_main as main;
