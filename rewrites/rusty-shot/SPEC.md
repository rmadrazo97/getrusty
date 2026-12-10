# Rusty Shot 0.2.0

Rusty Shot is an original Rusty app: a small native screenshot tool for macOS, Windows and
Linux. It captures the screen or a region, lets you mark the image up, and sends it on by
copying it to the clipboard or saving a PNG. It is written in Rust with an egui interface (no
webview), lives in the tray and stays idle until called. `README.md` is the user guide; this
file states what the crate must do.

## Identity

- Package and binary: `rusty-shot`, version 0.2.0; library crate `rusty_shot`.
- Name shown everywhere (window titles, tray tooltip, dialogs, the About line in Settings):
  **Rusty Shot** (`messages::APP_NAME`).
- macOS bundle: `Rusty Shot.app`, `CFBundleName` and `CFBundleDisplayName` "Rusty Shot",
  `CFBundleIdentifier` `app.getrusty.rusty-shot`, ad-hoc signed.
- Artwork: only Rusty's own icon, `public/brand/rusty.svg`, embedded at build time.
- Licence: MIT (`LICENSE`).

## Behaviour

- **Capture**: tray "Capture region" or the global hotkey (default `CmdOrCtrl+Shift+2`) freezes
  the monitor under the cursor; drag a region, click or press Enter for the whole screen, Esc
  cancels. Tray "Capture full screen" opens the editor on the whole monitor.
- **Editor tools**: Arrow, Rectangle, Text, Highlighter, Pixelate and Crop, with colour presets,
  a colour picker, stroke width 1 to 20, and undo/redo. Pixelate replaces every pixel of the
  area with its block's average colour, so no original pixel of the area is exported.
- **Send**: Enter copies and closes, Cmd/Ctrl+C copies, Cmd/Ctrl+S saves a timestamped PNG in
  the save folder, Esc closes. Starting a new capture over unsaved markup asks first.
- **Settings**: the hotkey and the save folder, in `settings.toml` in the platform config
  folder for `app.getrusty.rusty-shot` (`settings::config_path`).
- **Settings migration**: on start, if the new config folder has no `settings.toml` and the
  folder used by version 0.1.0 has one, it is copied across (`settings::migrate_settings`).
  Existing settings are never overwritten and the earlier folder is left in place. A failed
  copy shows a warning and the defaults are used.

## Install and permissions

- Release assets are `rusty-shot-<version>-<platform>.<ext>`: a zipped `Rusty Shot.app` for
  `macos-aarch64` and `macos-x86_64`, a `.zip` for `windows-x86_64` and a `.tar.gz` for
  `linux-x86_64`, written by `scripts/package.sh <rust-target> <out-dir>`. The install steps for
  each system, including opening an unsigned build, are in `README.md`.
- **macOS Screen Recording**: macOS asks on the first capture; if capture fails, a message
  points to System Settings > Privacy & Security > Screen Recording and asks to reopen the app.
  After the update to 0.2.0, macOS asks for Screen Recording permission again.
- **Linux on Wayland**: no global hotkey; a start message and a disabled tray line say so, and
  tray capture still works.

## Checks

`cargo build`, `cargo test` and `cargo clippy --all-targets -- -D warnings`, all `--locked`.
Unit tests cover the pure modules, the tool labels and the settings migration.
