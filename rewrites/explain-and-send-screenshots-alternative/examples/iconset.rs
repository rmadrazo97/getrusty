//! Package-time helper: writes Rusty's icon as the PNG sizes of a macOS `.iconset` folder, for
//! `iconutil`. Usage: `cargo run --example iconset -- <dir>.iconset`. All of the work is in
//! the library (`esa::icon`), where it is unit-tested; this example is only its entry point.
//! `tests/iconset_example.rs` compiles this file and runs [`run`].

use std::ffi::OsString;

pub fn main() -> Result<(), String> {
    run(std::env::args_os())
}

/// Hands the command line to the library.
pub fn run(args: impl Iterator<Item = OsString>) -> Result<(), String> {
    esa::icon::run_iconset(args)
}
