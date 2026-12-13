// Release builds on Windows use the windows subsystem, so no console window opens.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::ffi::OsString;

fn main() -> eframe::Result {
    if let Some(code) = command(std::env::args_os()) {
        std::process::exit(code);
    }
    self_install();
    rusty_shot::app::run()
}

/// macOS: from the dmg (or anywhere outside Applications), install and relaunch from there.
/// Returns when there is nothing to do, or after telling the user the copy failed.
fn self_install() {
    rusty_shot::self_install::at_launch(rusty_shot::messages::APP_NAME, rusty_shot::version());
}

/// Runs a command-line option before any UI starts and returns its exit code; `None` starts the
/// app. `--write-iconset <dir>.iconset` writes Rusty's icon for `iconutil` (scripts/package.sh).
fn command(args: impl Iterator<Item = OsString>) -> Option<i32> {
    let args: Vec<OsString> = args.skip(1).collect();
    if args.first()? != "--write-iconset" {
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

#[cfg(test)]
mod tests {
    use super::{command, self_install};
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
    fn self_install_returns_when_not_run_from_a_bundle() {
        // Tests never run from a .app bundle: the app must go on starting, not exit.
        self_install();
    }

    #[test]
    fn write_iconset_without_a_folder_fails() {
        assert_eq!(command(args(&["rusty-shot", "--write-iconset"])), Some(2));
    }
}
