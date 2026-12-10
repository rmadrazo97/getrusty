// No console window for release builds on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! Patina: a small clipboard manager for macOS, Windows and Linux.

mod app;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match command(&args) {
        Some(code) => code,
        None => {
            self_install();
            app::run()
        }
    }
}

/// macOS: from the dmg (or anywhere outside Applications), install and relaunch from there.
/// Returns when there is nothing to do, or after telling the user the copy failed.
fn self_install() {
    patina::self_install::at_launch(patina::APP_NAME, patina::VERSION);
}

/// Run a command-line option, before any UI or display starts. `None`: start the app.
fn command(args: &[String]) -> Option<ExitCode> {
    match args.first().map(String::as_str) {
        // Used by scripts/package.sh.
        Some("--write-icon") => Some(write_icon(&args[1..])),
        Some("--version") => {
            println!("{}", patina::name_and_version());
            Some(ExitCode::SUCCESS)
        }
        _ => None,
    }
}

/// `--write-icon <path.png> <size>`: write Rusty's icon as a PNG and exit.
fn write_icon(args: &[String]) -> ExitCode {
    let (Some(path), Some(size)) = (args.first(), args.get(1)) else {
        eprintln!("usage: patina --write-icon <path.png> <size>");
        return ExitCode::from(2);
    };
    let size: u32 = match size.parse() {
        Ok(n) if (1..=4096).contains(&n) => n,
        _ => {
            eprintln!("patina: icon size must be a number from 1 to 4096");
            return ExitCode::from(2);
        }
    };
    let bytes = match patina::icon::png(size) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("patina: cannot encode icon: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(e) = std::fs::write(path, bytes) {
        eprintln!("patina: cannot write {path}: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::{command, self_install, write_icon};
    use std::process::ExitCode;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("patina-main-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn version_and_write_icon_run_before_the_app() {
        assert_eq!(command(&args(&["--version"])), Some(ExitCode::SUCCESS));
        assert_eq!(command(&args(&["--write-icon"])), Some(ExitCode::from(2)));
        assert_eq!(command(&args(&[])), None);
        assert_eq!(command(&args(&["--other"])), None);
    }

    #[test]
    fn self_install_returns_when_not_run_from_a_bundle() {
        // Tests never run from a .app bundle: the app must go on starting, not exit.
        self_install();
    }

    #[test]
    fn write_icon_needs_a_path_and_a_size() {
        assert_eq!(write_icon(&args(&[])), ExitCode::from(2));
        assert_eq!(write_icon(&args(&["icon.png"])), ExitCode::from(2));
    }

    #[test]
    fn write_icon_rejects_bad_sizes() {
        for size in ["0", "4097", "big", "-1"] {
            assert_eq!(write_icon(&args(&["icon.png", size])), ExitCode::from(2));
        }
    }

    #[test]
    fn write_icon_writes_a_png() {
        let dir = temp_dir("png");
        let path = dir.join("icon.png");
        let code = write_icon(&args(&[path.to_str().unwrap(), "32"]));
        assert_eq!(code, ExitCode::SUCCESS);
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn write_icon_reports_a_write_failure() {
        let dir = temp_dir("missing");
        let path = dir.join("no-such-folder").join("icon.png");
        let code = write_icon(&args(&[path.to_str().unwrap(), "16"]));
        assert_eq!(code, ExitCode::FAILURE);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
