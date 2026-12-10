# Rusty Shot

A small native desktop tool for macOS, Windows and Linux: take a screenshot, mark it up, and
send it on by copying it to the clipboard or saving a PNG. It is written in Rust with a native
egui interface (no webview), lives in the tray, and uses almost no CPU while idle.

Rusty Shot is an original Rusty app, part of [Rusty](../../README.md). Its only artwork is
Rusty's own icon (`public/brand/rusty.svg`), embedded at build time.

Version 0.2.0.

## What it does

- **Capture**
  - **Capture region** (tray menu or the global hotkey, default **Cmd+Shift+2** on macOS and
    **Ctrl+Shift+2** on Windows and Linux): the screen under the cursor freezes. Drag a
    rectangle to capture that region. Click without dragging, or press Enter, to take the whole
    screen. Esc cancels.
  - **Capture full screen** (tray menu): opens the editor on the whole screen under the cursor.
- **Mark up** in the editor:
  - Arrow, Rectangle, Text (click, type, Enter), Highlighter (translucent freehand), Pixelate
    and Crop.
  - Pixelate turns the area into square blocks of at least 16 points: 16 pixels on a 100%
    display, 32 on a 200% one, and larger for big areas. The blocks cover the whole area (the
    ones at the edges are stretched rather than left thin), and every pixel in a block is
    replaced by the block's average colour, so no original pixel of the area is left in the
    exported image.
  - Crop keeps only the dragged area; a new crop replaces the old one.
  - Colour presets plus a colour picker (red by default), and a stroke width from 1 to 20.
  - Undo with Cmd/Ctrl+Z; redo with Cmd/Ctrl+Shift+Z or Ctrl+Y. Crop and text edits are
    undoable too.
- **Send**
  - **Enter** copies the marked-up image to the clipboard and closes the editor (while you
    type a text box, Enter first finishes the text).
  - **Cmd/Ctrl+C** copies and keeps the editor open.
  - **Cmd/Ctrl+S** saves `Screenshot YYYY-MM-DD at HH.MM.SS.png` into the save folder
    (default `Pictures/Screenshots` in your home folder, created if missing; ` (2)`, ` (3)` ...
    are added if the name exists).
  - **Esc** closes the editor without copying. The toolbar has Copy, Save and Done buttons too.
  - If you start a new capture (hotkey or tray) while the editor has markup you have not
    copied or saved, the app asks **Discard this screenshot?** first. Discard starts the new
    capture; Cancel keeps your work and brings the editor to the front.
- **Tray menu**: Capture region, Capture full screen, Settings..., Quit.
- **Settings** (tray, Settings...): the capture hotkey, typed as text (for example
  `CmdOrCtrl+Shift+2`, `Ctrl+Alt+S`, `Alt+F9`: modifiers `CmdOrCtrl`, `Cmd`, `Ctrl`, `Alt`,
  `Shift`, plus one letter, digit or F1-F12), and the save folder. The save folder must be a
  full path; `~` at its start stands for your home folder (`~/Pictures/Screenshots`), and a
  relative path is refused with a message. They are kept in
  `settings.toml` in the platform config folder:
  - macOS: `~/Library/Application Support/app.getrusty.rusty-shot/`
  - Windows: `%APPDATA%\getrusty\rusty-shot\config\`
  - Linux: `$XDG_CONFIG_HOME/rusty-shot/` (usually `~/.config/rusty-shot/`)

  On the first start of version 0.2.0, settings saved by version 0.1.0 are copied into this
  folder if it has none yet. Settings already there are never replaced, and the earlier folder
  is left as it is.

## Install (unsigned builds)

Download the file for your system from the GitHub release named `rusty-shot-v0.2.0`. The builds are not signed with a developer
certificate or notarised yet (the macOS app is only ad-hoc signed), so your system warns you
the first time.

### macOS (11 or later; Apple silicon `macos-aarch64`, Intel `macos-x86_64`)

1. Unzip the download and move **Rusty Shot** to Applications.
2. Open it. macOS blocks it the first time.
   - **macOS 15 (Sequoia) and later**: open **System Settings > Privacy & Security**, scroll
     to Security, and click **Open Anyway** next to the message about the app. Confirm with
     your password, then open it again.
   - **Older macOS**: right-click (or Control-click) the app in Finder, choose **Open**, then
     **Open** again.
3. The app has no Dock icon; look for Rusty's icon in the menu bar.

### Windows 10 and 11 (`windows-x86_64`)

1. Download `rusty-shot-<version>-windows-x86_64-setup.exe` and run it. It installs for your
   user only, so it needs no administrator rights; the files go to
   `%LOCALAPPDATA%\Programs\Rusty Shot`.
2. If SmartScreen says "Windows protected your PC", click **More info**, then **Run anyway**.
3. Leave **Launch Rusty Shot** ticked on the last page to start it right away. Later, open it
   from the Start menu (**Rusty Shot**, with Rusty's icon).
4. The icon appears in the notification area (you may need the ^ arrow to see it).

To uninstall, quit Rusty Shot from its tray menu, then use Settings, Apps, Installed apps,
**Rusty Shot**, Uninstall (or Add or remove programs). Your settings are left in place.

If you prefer not to install, extract `rusty-shot-<version>-windows-x86_64.zip` instead and run
`rusty-shot.exe` from the extracted folder.

### Linux (`linux-x86_64`)

On Debian, Ubuntu and their relatives, install the `.deb` with apt:

```sh
sudo apt install ./rusty-shot-0.2.0-linux-x86_64.deb
```

Rusty Shot then appears in your desktop's app menu with its icon, and apt installs the
libraries it needs (GTK 3, libayatana-appindicator3 and libxdo). To remove it:
`sudo apt remove rusty-shot`.

On other distributions, use the `.tar.gz`:

1. Extract: `tar -xzf rusty-shot-0.2.0-linux-x86_64.tar.gz`
2. Run `./rusty-shot-0.2.0/rusty-shot`. For a menu entry, copy `rusty-shot.desktop` to
   `~/.local/share/applications/` and `rusty-shot.png` to
   `~/.local/share/icons/hicolor/256x256/apps/`, with the binary on your `PATH`.
3. It needs GTK 3 and an AppIndicator/StatusNotifier tray (libayatana-appindicator3), and
   libxdo.

On X11 everything works. On Wayland, see below.

## Permissions and platform limits

- **macOS: Screen Recording.** macOS asks for it on the first capture. If capture fails, the app
  explains it: open **System Settings > Privacy & Security > Screen Recording**, turn on
  "Rusty Shot", then quit and reopen the app. After the update to 0.2.0, macOS asks for Screen
  Recording permission again.
- **Linux on Wayland.** Wayland does not let apps register a global hotkey, so the hotkey is off
  and the tray menu shows "Hotkey unavailable on Wayland"; a message says so at start. Capture
  from the tray menu instead: the screenshot goes through the desktop's screenshot portal, which
  may ask for permission. If direct capture fails, a message suggests allowing that prompt or
  logging in with an X11 session. The app's own window uses XWayland when available.
- **Linux on X11**: full support (hotkey, tray, region capture).
- **Windows**: no special permission.

## Build from source

Rust 1.92 or later. On Linux, install the GTK 3, AppIndicator, xdo, xcb and xkbcommon
development packages (on Ubuntu: `libgtk-3-dev libayatana-appindicator3-dev libxdo-dev
libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libx11-dev libxi-dev
libxtst-dev libwayland-dev pkg-config`).

```sh
cargo run --release
cargo test
```

`scripts/package.sh <rust-target> <out-dir>` builds a release asset for
`aarch64-apple-darwin`, `x86_64-apple-darwin` (a zipped `.app`), `x86_64-pc-windows-msvc`
(a `.zip`, plus a `-setup.exe` installer from `scripts/installer.iss`) or
`x86_64-unknown-linux-gnu` (a `.tar.gz`, and a `.deb` when `dpkg-deb` is installed).
`VERSION` in the environment overrides the version.
The installer needs Inno Setup 6.3 or later (`iscc` on `PATH`, `ISCC` set to its path, or the
default install folder); without it the script prints a warning and writes only the zip.

Screen capture uses the `xcap` crate, pinned to 0.4.1 with its `vendored` feature: later
releases need the PipeWire development files on Linux, and this version builds with only the
libraries listed above.

## Licence

MIT; see [LICENSE](LICENSE). Copyright (c) 2026 Rusty contributors.

Text annotations use the Ubuntu Light font from egui's default fonts (the
`epaint_default_fonts` crate), embedded in the binary. It is licensed under the
[Ubuntu Font Licence 1.0](https://ubuntu.com/legal/font-licence). The other dependencies keep
their own licences (MIT or Apache-2.0 for most crates).
