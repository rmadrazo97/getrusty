// No console window for release builds on Windows.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! Patina: a small clipboard manager for macOS, Windows and Linux.

mod app;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match command(&args) {
        Some(code) => code,
        None => app::run(),
    }
}

/// Run a command-line option, before any UI or display starts. `None`: start the app.
fn command(args: &[String]) -> Option<ExitCode> {
    match args.first().map(String::as_str) {
        // Used by scripts/package.sh.
        Some("--write-icon") => Some(write_icon(&args[1..])),
        Some("--write-dmg-background") => Some(write_dmg_background(&args[1..])),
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

/// `--write-dmg-background <path.png> <scale>`: write the macOS disk image's background
/// picture at scale 1 or 2 (640x400 or 1280x800 pixels) and exit.
fn write_dmg_background(args: &[String]) -> ExitCode {
    let (Some(path), Some(scale), None) = (args.first(), args.get(1), args.get(2)) else {
        eprintln!("usage: patina --write-dmg-background <path.png> <scale>");
        return ExitCode::from(2);
    };
    let scale: u32 = match scale.as_str() {
        "1" => 1,
        "2" => 2,
        _ => {
            eprintln!("patina: the background scale must be 1 or 2");
            return ExitCode::from(2);
        }
    };
    if let Err(e) = patina::dmg::write(std::path::Path::new(path), scale) {
        eprintln!("patina: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::{command, write_dmg_background, write_icon};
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

    #[test]
    fn write_dmg_background_runs_before_the_app() {
        assert_eq!(
            command(&args(&["--write-dmg-background"])),
            Some(ExitCode::from(2))
        );
    }

    #[test]
    fn write_dmg_background_needs_a_path_and_a_scale() {
        assert_eq!(write_dmg_background(&args(&[])), ExitCode::from(2));
        assert_eq!(write_dmg_background(&args(&["bg.png"])), ExitCode::from(2));
        assert_eq!(
            write_dmg_background(&args(&["bg.png", "1", "extra"])),
            ExitCode::from(2)
        );
        for scale in ["0", "3", "big", "-1", "1.5"] {
            assert_eq!(
                write_dmg_background(&args(&["bg.png", scale])),
                ExitCode::from(2)
            );
        }
    }

    #[test]
    fn write_dmg_background_writes_both_scales() {
        let dir = temp_dir("dmg");
        for (scale, size) in [("1", (640, 400)), ("2", (1280, 800))] {
            let path = dir.join(format!("background-{scale}.png"));
            let code = write_dmg_background(&args(&[path.to_str().unwrap(), scale]));
            assert_eq!(code, ExitCode::SUCCESS);
            let bytes = std::fs::read(&path).unwrap();
            let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
            let reader = decoder.read_info().unwrap();
            let info = reader.info();
            assert_eq!((info.width, info.height), size);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn write_dmg_background_reports_a_write_failure() {
        let dir = temp_dir("dmg-missing");
        let path = dir.join("no-such-folder").join("bg.png");
        let code = write_dmg_background(&args(&[path.to_str().unwrap(), "1"]));
        assert_eq!(code, ExitCode::FAILURE);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
