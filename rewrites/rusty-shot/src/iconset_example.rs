//! The `iconset` example (`[[example]]` in `Cargo.toml`): writes Rusty's icon as the PNG sizes
//! of a macOS `.iconset` folder, for `iconutil`. Usage:
//! `cargo run --example iconset -- <dir>.iconset`. All of the work is in the library
//! (`rusty_shot::icon`), where it is unit-tested; this file is only its entry point. It lives
//! under `src/`, with `test = true`, so `cargo test` runs its tests and coverage tools measure it
//! (cargo-llvm-cov leaves `examples/` and `tests/` out of its report by default).

use std::ffi::OsString;

fn main() -> Result<(), String> {
    run(std::env::args_os())
}

/// Hands the command line to the library.
fn run(args: impl Iterator<Item = OsString>) -> Result<(), String> {
    rusty_shot::icon::run_iconset(args)
}

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn example_writes_the_iconset_named_on_its_command_line() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("AppIcon.iconset");
        let args = ["iconset".into(), dir.clone().into_os_string()];
        run(args.into_iter()).unwrap();
        assert!(dir.join("icon_16x16.png").is_file());
        assert!(dir.join("icon_512x512@2x.png").is_file());
    }

    #[test]
    fn example_without_a_folder_prints_its_usage() {
        let err = run(["iconset".into()].into_iter()).unwrap_err();
        assert!(err.starts_with("usage:"), "{err}");
        // The entry point is the same function over the real command line.
        let _entry: fn() -> Result<(), String> = super::main;
    }
}
