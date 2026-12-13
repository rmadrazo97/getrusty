# Patina

Patina is a small clipboard manager for macOS, Windows and Linux, written in Rust. It keeps a local history of the text you copy and opens a searchable popup with a global hotkey.

- History of copied text, 200 items by default (1 to 10,000, in Settings). Copying the same text again moves it to the top instead of storing it twice.
- Global hotkey opens a small popup with type-to-search (case-insensitive substring match).
- Pin items to keep them on top; pinned items survive Clear and do not count toward the limit.
- Tray or menu-bar icon: Open, Pause capturing, Clear, Settings, Quit.
- Nothing is captured while capturing is paused. Items marked transient or concealed (for example by password managers) are skipped where the platform exposes that (macOS and Windows).
- Optional auto-paste after picking an item (off by default).
- History is stored on your machine only. The app makes no network connections.

Version 0.2.0. Only text is captured; images and files are ignored.

## Install

Download the file for your system from the GitHub Releases page. The downloads are ready to run: you do not need Rust to use the app, only to build it from source.

### macOS

1. Unzip `patina-<version>-macos-arm64.zip` (Apple silicon) or `patina-<version>-macos-x86_64.zip` (Intel).
2. Move `Patina.app` to Applications.
3. The build is not signed or notarized, so macOS blocks it the first time. After the first launch it starts normally.
   - macOS 14 and earlier: **right-click the app and choose Open**, then confirm Open.
   - macOS 15 and later (right-click Open no longer offers the bypass): open the app once and dismiss the warning, then go to System Settings, **Privacy & Security**, scroll down to Security and click **Open Anyway** next to the message about Patina, and confirm. Or remove the download quarantine in Terminal: `xattr -dr com.apple.quarantine "/Applications/Patina.app"`.

The app needs macOS 11 or later.

The app has no Dock icon; look for the clipboard icon in the menu bar.

Auto-paste needs Accessibility permission: open System Settings, Privacy & Security, Accessibility, and turn on Patina (add it with + if it is not listed). Without it, picking an item still copies it; you paste with Cmd+V yourself.

### Windows

1. Download `patina-<version>-windows-x86_64-setup.exe` and run it. It installs for your user only, so it needs no administrator rights; the files go to `%LOCALAPPDATA%\Programs\Patina`.
2. The installer is not signed, so SmartScreen may warn about an unknown publisher: choose More info, then Run anyway.
3. Leave **Launch Patina** ticked on the last page to start it right away. Later, open it from the Start menu (**Patina**, with the clipboard icon).
4. The icon appears in the notification area (it may be under the ^ arrow).

To uninstall, quit Patina from its tray menu, then use Settings, Apps, Installed apps, **Patina**, Uninstall (or Add or remove programs). Your history and settings are left in place; see below to delete them.

If you prefer not to install, unzip `patina-<version>-windows-x86_64.zip` instead and run `patina.exe` from wherever you put it.

### Linux

On Debian, Ubuntu and their relatives, install the `.deb` with apt:

```sh
sudo apt install ./patina-<version>-linux-x86_64.deb
```

Patina then appears in your desktop's app menu with its icon. apt also installs the runtime libraries it needs (GTK 3, Ayatana AppIndicator and libxdo). To remove it: `sudo apt remove patina`.

On other distributions, use the `.tar.gz`:

```sh
tar -xzf patina-<version>-linux-x86_64.tar.gz
cd patina-<version>-linux-x86_64
install -Dm755 patina ~/.local/bin/patina
install -Dm644 patina.desktop ~/.local/share/applications/patina.desktop
install -Dm644 patina.png ~/.local/share/icons/hicolor/256x256/apps/patina.png
```

Make sure `~/.local/bin` is on your `PATH`, and install the GTK 3, Ayatana AppIndicator and libxdo runtime libraries with your package manager. The global hotkey works on X11 only; on Wayland, open the popup from the tray icon.

In Wayland sessions the app runs through XWayland (it is built for X11 only), because on native Wayland an app cannot hide, centre or keep its popup on top. GNOME needs the AppIndicator extension to show tray icons.

## Hotkeys

| Keys | Action |
|---|---|
| Cmd+Shift+C (macOS), Ctrl+Shift+C (Windows, Linux) | Open the popup |
| Type | Filter the history |
| Up, Down | Move the selection |
| Enter | Copy the selected item and close the popup (and paste, if auto-paste is on) |
| Esc | Close the popup |
| Cmd+P (macOS), Ctrl+P (Windows, Linux) | Pin or unpin the selected item |
| Cmd+Delete or Cmd+Backspace (macOS), Ctrl+Delete (Windows, Linux) | Delete the selected item |

A click on a row also picks it; each row has small Pin and delete buttons. The hotkey is fixed in this version. Ctrl+Shift+C is also "copy" in many Linux terminals; while the app runs, the hotkey takes it.

## Where data is stored

History is saved in `history.json` and settings in `settings.json`, in:

| OS | Folder |
|---|---|
| macOS | `~/Library/Application Support/app.getrusty.patina/` |
| Windows | `%APPDATA%\getrusty\patina\data\` |
| Linux | `$XDG_DATA_HOME/patina/` (usually `~/.local/share/patina/`) |

The Settings window shows the exact folder. History never leaves your machine: there is no sync, telemetry or update check. To start over, quit the app and delete the folder. If a file does not parse, it is renamed to `history.json.corrupt` (or `settings.json.corrupt`; an existing backup is kept and the next one gets `.corrupt.1`, `.corrupt.2`, ...) and the app starts empty. If `history.json` exists but cannot be read (for example, a permissions problem), it is left untouched and history is not saved until it can be read again; the app retries on every save and then keeps both the old and the new items. On macOS and Linux the data folder is private to your user (mode 0700) and the files are written with mode 0600.

Upgrading from 0.1.0: version 0.1.0 kept its data in a folder with a different name. On first start, if the folder above has no `history.json` and the 0.1.0 folder has one, Patina copies `history.json` and `settings.json` across. It never overwrites a file that is already there, and it leaves the 0.1.0 folder as it is; delete it yourself once you no longer need it.

Your history and settings from the previous version are copied to the new data folder on first start. Because the app identity changed, macOS asks again for permissions, such as Accessibility for auto-paste.

## Platform limits

- Transient or concealed items are detected on macOS (`org.nspasteboard.TransientType`, `ConcealedType`, `AutoGeneratedType`) and Windows (`ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory` set to 0, `Clipboard Viewer Ignore`). On Linux the clipboard library does not expose these markers, so they are not detected in 0.2.0; pause capturing before copying secrets.
- The global hotkey does not work on Wayland. If the hotkey cannot be registered (for example, another app holds it), the tray menu and tooltip say so; Open in the tray still works.
- Auto-paste on macOS needs Accessibility permission.

## Building from source
You need Rust (stable). On Linux, install the desktop libraries CI uses:

```sh
sudo apt-get install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libx11-dev libxi-dev libxtst-dev libxdo-dev libgtk-3-dev \
  libayatana-appindicator3-dev libwayland-dev libssl-dev pkg-config
```

Then, in `rewrites/patina`:

```sh
cargo build --release --locked      # binary in target/release/
cargo test --locked                 # core tests, no display needed
cargo clippy --locked --all-targets -- -D warnings
```

To build a release asset like the release workflow does:

```sh
VERSION=0.2.0 bash scripts/package.sh x86_64-unknown-linux-gnu /tmp/out
```

Targets: `x86_64-unknown-linux-gnu` (`.tar.gz`, and a `.deb` when `dpkg-deb` is installed), `aarch64-apple-darwin` and `x86_64-apple-darwin` (zipped `.app`), `x86_64-pc-windows-msvc` (`.zip`, plus `-setup.exe` when Inno Setup 6.3 or later is installed: `iscc` on `PATH`, `ISCC` set to its path, or the default install folder; without it the script prints a warning and writes only the zip). The installer is defined in `scripts/installer.iss`. Assets are named `patina-<version>-<platform>.<ext>`.

## Licence

MIT. See [LICENSE](LICENSE). The icon is Rusty's own, drawn in code (`src/icon.rs`).
