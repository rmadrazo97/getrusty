// Release builds on Windows use the windows subsystem, so no console window opens.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::ffi::OsString;

fn main() -> eframe::Result {
    if let Some(code) = command(std::env::args_os()) {
        std::process::exit(code);
    }
    rusty_shot::app::run()
}

/// Runs a command-line option before any UI starts and returns its exit code; `None` starts the
/// app. `--write-iconset <dir>.iconset` writes Rusty's icon for `iconutil` and
/// `--write-dmg-background <path.png> <scale>` the disk image's background (scripts/package.sh).
fn command(args: impl Iterator<Item = OsString>) -> Option<i32> {
    let args: Vec<OsString> = args.skip(1).collect();
    let option = args.first()?;
    if option == "--write-dmg-background" {
        return Some(write_dmg_background(&args[1..]));
    }
    if option != "--write-iconset" {
        return None;
    }
    Some(match rusty_shot::icon::run_iconset(args.into_iter()) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("rusty-shot: {e}");
            2
        }
    })
}

/// Writes the dmg background at scale 1 or 2: 0 on success, 2 for bad arguments, 1 when the
/// picture cannot be written.
fn write_dmg_background(args: &[OsString]) -> i32 {
    let [path, scale] = args else {
        eprintln!("usage: rusty-shot --write-dmg-background <path.png> <scale>");
        return 2;
    };
    let scale = match scale.to_str() {
        Some("1") => 1,
        Some("2") => 2,
        _ => {
            eprintln!("rusty-shot: the background scale must be 1 or 2");
            return 2;
        }
    };
    match rusty_shot::dmg::write(std::path::Path::new(path), scale) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("rusty-shot: {e}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::command;
    use std::ffi::OsString;

    fn args(list: &[&str]) -> impl Iterator<Item = OsString> {
        list.iter()
            .map(OsString::from)
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn binary_links_the_app_under_its_approved_name() {
        assert_eq!(rusty_shot::messages::APP_NAME, "Rusty Shot");
        assert!(!rusty_shot::version().is_empty());
    }

    #[test]
    fn without_an_option_the_app_starts() {
        assert_eq!(command(args(&["rusty-shot"])), None);
        assert_eq!(command(args(&["rusty-shot", "--other"])), None);
    }

    #[test]
    fn write_iconset_writes_the_folder_it_is_given() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("AppIcon.iconset");
        let code = command(args(&[
            "rusty-shot",
            "--write-iconset",
            dir.to_str().unwrap(),
        ]));
        assert_eq!(code, Some(0));
        assert!(dir.join("icon_16x16.png").is_file());
        assert!(dir.join("icon_512x512@2x.png").is_file());
    }

    #[test]
    fn write_iconset_without_a_folder_fails() {
        assert_eq!(command(args(&["rusty-shot", "--write-iconset"])), Some(2));
    }

    #[test]
    fn write_dmg_background_writes_both_scales() {
        let tmp = tempfile::tempdir().unwrap();
        for (scale, size) in [("1", (640, 400)), ("2", (1280, 800))] {
            let path = tmp.path().join(format!("background-{scale}.png"));
            let code = command(args(&[
                "rusty-shot",
                "--write-dmg-background",
                path.to_str().unwrap(),
                scale,
            ]));
            assert_eq!(code, Some(0));
            let img = image::open(&path).unwrap();
            assert_eq!((img.width(), img.height()), size);
        }
    }

    #[test]
    fn write_dmg_background_rejects_bad_arguments() {
        let bad: [&[&str]; 6] = [
            &[],
            &["bg.png"],
            &["bg.png", "1", "extra"],
            &["bg.png", "0"],
            &["bg.png", "3"],
            &["bg.png", "big"],
        ];
        for rest in bad {
            let mut list = vec!["rusty-shot", "--write-dmg-background"];
            list.extend_from_slice(rest);
            assert_eq!(command(args(&list)), Some(2), "{rest:?}");
        }
    }

    #[test]
    fn write_dmg_background_reports_a_write_failure() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("no-such-folder").join("bg.png");
        let code = command(args(&[
            "rusty-shot",
            "--write-dmg-background",
            path.to_str().unwrap(),
            "1",
        ]));
        assert_eq!(code, Some(1));
    }
}
