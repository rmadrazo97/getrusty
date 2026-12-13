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
/// `--write-ico <path.ico>` writes it for the Windows installer (scripts/package.sh).
fn command(args: impl Iterator<Item = OsString>) -> Option<i32> {
    let args: Vec<OsString> = args.skip(1).collect();
    let first = args.first()?;
    let result = if first == "--write-iconset" {
        rusty_shot::icon::run_iconset(args.into_iter())
    } else if first == "--write-ico" {
        rusty_shot::icon::run_ico(args.into_iter())
    } else {
        return None;
    };
    Some(match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("rusty-shot: {e}");
            2
        }
    })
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
    fn write_ico_writes_the_file_it_is_given() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("rusty-shot.ico");
        let code = command(args(&["rusty-shot", "--write-ico", path.to_str().unwrap()]));
        assert_eq!(code, Some(0));
        assert_eq!(&std::fs::read(&path).unwrap()[..4], &[0, 0, 1, 0]);
        assert_eq!(command(args(&["rusty-shot", "--write-ico"])), Some(2));
    }
}
