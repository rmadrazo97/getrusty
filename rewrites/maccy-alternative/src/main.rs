// No console window for release builds on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! Maccy alternative: a small clipboard manager for macOS, Windows and Linux.

mod app;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--write-icon") {
        // Used by scripts/package.sh. Runs before any UI or display starts.
        return write_icon(&args[1..]);
    }
    app::run()
}

/// `--write-icon <path.png> <size>`: write Rusty's icon as a PNG and exit.
fn write_icon(args: &[String]) -> ExitCode {
    let (Some(path), Some(size)) = (args.first(), args.get(1)) else {
        eprintln!("usage: maccy-alternative --write-icon <path.png> <size>");
        return ExitCode::from(2);
    };
    let size: u32 = match size.parse() {
        Ok(n) if (1..=4096).contains(&n) => n,
        _ => {
            eprintln!("maccy-alternative: icon size must be a number from 1 to 4096");
            return ExitCode::from(2);
        }
    };
    let bytes = match maccy_alternative::icon::png(size) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("maccy-alternative: cannot encode icon: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = std::fs::write(path, bytes) {
        eprintln!("maccy-alternative: cannot write {path}: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
