# Maccy alternative v0.1.0: a small Rust clipboard manager

## Goal

getrusty issue #3 asks for the first rewrite in the catalogue: a small, cross-platform clipboard manager written in Rust. It is an alternative to Maccy for macOS, Windows and Linux. People get a local history of copied text, a global hotkey that opens a searchable popup, pinning, a tray or menu-bar icon, and downloads built by the existing release workflow. This spec and the build ship in one pull request, in `rewrites/maccy-alternative/`.

## Today

- `rewrites/` holds only `rewrites/README.md`. It sets the contract: one folder per slug, `Cargo.lock` committed, and `scripts/package.sh <rust-target> <out-dir>` reads `VERSION`, builds with `cargo build --release --locked --target <rust-target>` and writes `<slug>-<version>-<platform>.<ext>` into `<out-dir>`.
- `scripts/ci-rust.sh`, run by `.github/workflows/ci.yml` on ubuntu-22.04, macos-latest and windows-latest (bash), runs `cargo build --locked`, `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` for every `rewrites/*/Cargo.toml`. On Linux, CI installs the xcb, xkbcommon, x11, xi, xtst, xdo, gtk-3, ayatana-appindicator, wayland and ssl development libraries.
- `.github/workflows/release.yml` builds `aarch64-apple-darwin` and `x86_64-apple-darwin` on macos-latest, `x86_64-pc-windows-msvc` on windows-latest and `x86_64-unknown-linux-gnu` on ubuntu-22.04. It calls `package.sh` and uploads everything in the out dir.
- `scripts/guardrails.mjs` (run by `npm test`) walks the whole repo, skipping `.git`, `node_modules`, `target` and `.firebase`:
  - Any file ending in `.png`, `.svg`, `.ico`, `.icns` or another image extension outside `public/brand/` (and `public/favicon.svg`) fails the run.
  - A text file (`.md`, `.rs`, `.toml`, `.json`, `.yml`, `.txt` and others) that contains the banned marketplace phrase (rule 3 in that file: "app" and "store" joined by nothing, a space, `_` or `-`) fails the run. Identifiers built that way count too.
- `public/catalog/apps.json` lists `maccy-alternative` as `requested`, with credit Maccy, `https://github.com/p0deje/Maccy`, MIT. `public/js/catalog.js` shows credit on the site as "Credit: inspired by Maccy (MIT license). Independent project, not affiliated with Maccy."

## Change

### Crate layout

One crate, `rewrites/maccy-alternative/`, package name `maccy-alternative`, version `0.1.0`, `license = "MIT"`, edition 2021, with a library target and one binary `maccy-alternative`. It holds `Cargo.toml`, `Cargo.lock` (committed), `LICENSE` (MIT, copyright "Rusty contributors"), `README.md`, `.gitignore` (`/target`, `/dist`), `src/` and `scripts/package.sh`.

- **Library (`src/lib.rs` and modules), no display needed:**
  - `history`: `History`, `Item` and the capture rules below.
  - `search`: filtering.
  - `store`: load and save history and settings, given a directory path.
  - `settings`: the `Settings` struct.
  - `icon`: Rusty's icon, drawn in code as RGBA pixels at any square size.
  - Unit tests live here.
- **Binary (`src/main.rs` plus `src/app/` or similar):**
  - The eframe UI.
  - The clipboard watcher.
  - The tray and the hotkey.
  - Platform code behind `cfg(target_os = ...)`.
  - A hidden command-line flag `--write-icon <path.png> <size>` that writes the icon as a PNG and exits before any UI or display starts. Packaging uses it.

### Dependencies (few, each with a reason)

| Crate | Why |
|---|---|
| `eframe` (egui), default features trimmed to what is needed (glow renderer, default fonts, x11 and wayland) | Native Rust UI with no webview. Immediate mode keeps the popup and settings code small. Clean on all three OSes. |
| `arboard` | Reads and writes clipboard text on all three OSes. |
| `global-hotkey` | Registers the global hotkey (macOS, Windows, X11). |
| `tray-icon` | Tray or menu-bar icon and its menu. Uses the appindicator libraries CI already installs. |
| `directories` | Finds the OS data directory. |
| `serde`, `serde_json` | History and settings files. |
| `png` | Encodes the generated icon for `--write-icon`. It is already in the tree through eframe; check that it adds no new crates. |
| `enigo` | Sends the paste keystroke for optional auto-paste. |
| `gtk` (Linux only, the version tray-icon uses) | tray-icon needs a GTK main loop on Linux. |
| `objc2` and `objc2-app-kit` (macOS only), `windows-sys` (Windows only) | Read the pasteboard's marker types to skip transient or concealed items. Both are already pulled in by winit. |

No crate does network I/O. Do not add an HTTP client, telemetry or update checks.

### Core behaviour (library)

- **Item:** `id` (u64, unique), `text` (String), `pinned_at` (Option of a pin sequence number), `first_copied` and `last_copied` (Unix seconds).
- **Display order:** pinned items first, in the order they were pinned (earliest pin on top). Then unpinned items, most recently copied first.
- **Offering text:** `History::offer(offer, now)` takes an `Offer { text, transient, concealed }` and returns whether it was added, moved or ignored.
  - It is ignored when capture is paused, when `transient` or `concealed` is set, or when the text is empty or only whitespace.
  - It is also ignored when the text is larger than 1 MiB.
  - A duplicate (exact same text) is not stored twice. An unpinned duplicate moves to the top. A pinned duplicate keeps its pinned place and gets a new `last_copied`.
  - New text becomes the newest unpinned item.
- **Limit:** `Settings.history_limit`, default 200, allowed range 1 to 10,000. It caps unpinned items only; when the cap is passed, the oldest unpinned items are dropped. Pinned items never count toward it and are never evicted. Lowering the limit trims at once.
- **Commands:**
  - Pin and unpin. Unpinning returns the item to the unpinned list by its `last_copied`.
  - Delete one item by id.
  - `clear()` removes every unpinned item and keeps pinned ones.
- **Pause:** `set_paused(bool)`. Paused state is not saved: the app starts capturing.
- **Change detection:** the watcher tracks the last clipboard text it saw, through a core helper such as `Watcher::observe(text) -> Option<Offer>`. That text is updated while paused too. So resuming does not capture what was copied during the pause, and an unchanged clipboard is never offered twice.
- **Search:** `search(items, query)` returns items in display order whose text contains the query as a case-insensitive substring. It compares `to_lowercase()` of both sides. An empty or whitespace-only query returns all items.
- **Store:**
  - History is saved as `history.json` in the data directory as `{"version": 1, "items": [...]}`. Settings are saved in `settings.json`.
  - Writes are atomic: write a temp file in the same folder, then rename it.
  - A missing file means empty history or default settings.
  - A file that does not parse is renamed to `history.json.corrupt` (or `settings.json.corrupt`), and the app starts empty instead of crashing.
  - The binary saves after every change to history or settings, and on Quit.

### App behaviour (binary)

- **Start-up:**
  - The app starts with no visible window. Its data directory comes from `directories::ProjectDirs::from("app", "getrusty", "maccy-alternative")`.
  - On macOS the bundle has `LSUIElement`, so there is no Dock icon. When the binary runs outside a bundle, it sets the accessory activation policy if that is easy, and otherwise does nothing.
- **Clipboard watcher:**
  - A background thread polls the clipboard about every 500 ms and feeds the core through shared state. It wakes the UI with `ctx.request_repaint()`.
  - Only text is captured. Images and files are ignored.
- **Transient and concealed markers:**
  - macOS: the pasteboard type `org.nspasteboard.TransientType` sets transient. `org.nspasteboard.ConcealedType` and `org.nspasteboard.AutoGeneratedType` set concealed.
  - Windows: the registered clipboard formats `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory` (when its value is 0) and `Clipboard Viewer Ignore` set concealed.
  - Linux: arboard does not expose the offered MIME types, so markers are not detected in v0.1.0. The README says so.
- **Hotkey:**
  - Cmd+Shift+C on macOS, Ctrl+Shift+C on Windows and Linux. Fixed in v0.1.0.
  - Hotkey events, arriving through the crate's event handler, show the popup: `ViewportCommand::Visible(true)`, then focus, then repaint. They work from another thread through a cloned `egui::Context`.
  - If registration fails, the app logs it to stderr and keeps running. Open from the tray still works.
- **Popup:**
  - A small window of about 420×480, without decorations and always on top, centred on the primary screen.
  - It has a search field with keyboard focus and a scrolling list of matches. Each match shows one line, cut to about 80 characters, with a pin mark on pinned items. The first item is selected.
  - Typing filters as you type.
  - Up and Down move the selection.
  - Enter picks the selected item.
  - Esc hides the popup.
  - Cmd/Ctrl+P toggles pin on the selected item. Cmd/Ctrl+Delete (and Cmd+Backspace on macOS) deletes it.
  - Each row also has small pin and delete buttons. A mouse click on a row picks it.
  - Losing focus hides the popup (best effort).
  - The search text is cleared each time the popup opens.
- **Picking an item:** the app writes the item's text to the clipboard, moves the item to the top (as a duplicate offer would) and hides the popup. If `Settings.auto_paste` is on (default off), it waits about 100 ms after hiding, then sends Cmd+V (macOS) or Ctrl+V with enigo. If that fails, for example because macOS Accessibility permission is missing, the text stays copied and the error goes to stderr.
- **Tray or menu-bar icon:** the menu has these entries:
  - Open: shows the popup.
  - Pause capturing: while paused, the entry reads "Resume capturing".
  - Clear: keeps pinned items. There is no confirmation in v0.1.0.
  - Settings: shows the window in settings mode.
  - Quit: saves, then exits.

  Where the platform allows it, the tray tooltip says "Maccy alternative" and shows "(paused)" while paused. On Linux the tray runs in a thread that calls `gtk::init()` and `gtk::main()`. On macOS and Windows the tray is created on the main thread, inside eframe's creation callback.
- **Settings view:**
  - History limit: a number from 1 to 10,000.
  - Auto-paste: on or off, with a note about Accessibility permission on macOS.
  - The data folder path, read-only.
  - Changes apply and save at once.

### Icon

Rusty's own icon is drawn in `src/icon.rs` from simple shapes, in Rusty's palette: a rounded square with a clipboard shape. No image file is committed under `rewrites/`, because `npm test` rejects images outside `public/brand/`. The tray uses the RGBA pixels directly. `package.sh` writes PNGs from it with `--write-icon`. No Maccy code, logo, icons or artwork are used.

### Packaging: `scripts/package.sh <rust-target> <out-dir>`

- **Setup:**
  - Bash with `set -euo pipefail`.
  - It fails with a clear message when `VERSION` is unset, when an argument is missing, or when the target is not one of the four below.
  - It runs from the crate folder whatever the caller's working directory is, and creates `<out-dir>` if it does not exist.
  - It builds with `cargo build --release --locked --target <rust-target>`.
  - It stages files under `target/package/`, never in the repo tree outside `target/`.
- **Platform names:**
  - `aarch64-apple-darwin` → `macos-arm64`
  - `x86_64-apple-darwin` → `macos-x86_64`
  - `x86_64-pc-windows-msvc` → `windows-x86_64`
  - `x86_64-unknown-linux-gnu` → `linux-x86_64`
- **Icon PNGs:** they come from the target binary's `--write-icon` when it can run on the host, which it can for Linux, Windows and native macOS. Otherwise, for macOS cross-architecture, they come from a host build: `cargo run --release --locked -- --write-icon ...`.
- **Linux:** `maccy-alternative-<version>-linux-x86_64.tar.gz` holds one top-level folder with:
  - the binary
  - `maccy-alternative.desktop`: Name "Maccy alternative", `Exec=maccy-alternative`, `Icon=maccy-alternative`, `Categories=Utility;`
  - `maccy-alternative.png` (256 px)
  - `LICENSE` and `README.md`
- **macOS:** `maccy-alternative-<version>-<platform>.zip` holds `Maccy alternative.app`, which contains:
  - `Contents/MacOS/maccy-alternative`
  - `Contents/Resources/AppIcon.icns`, built with `iconutil` from an iconset of 16 to 1024 px PNGs
  - `Contents/Info.plist` with these keys: `CFBundleName`, `CFBundleDisplayName`, `CFBundleIdentifier` `app.getrusty.maccy-alternative`, `CFBundleExecutable`, `CFBundleIconFile`, `CFBundlePackageType` `APPL`, `CFBundleShortVersionString` and `CFBundleVersion` = `VERSION`, `LSMinimumSystemVersion`, `NSHighResolutionCapable`, and `LSUIElement` set to `<true/>`.

  The bundle is ad-hoc signed (`codesign --force --deep -s -`) and zipped with `ditto -c -k --keepParent`. Both tools ship with macOS runners.
- **Windows:** `maccy-alternative-<version>-windows-x86_64.zip` holds `maccy-alternative.exe`, `LICENSE` and `README.md`. The script zips with `7z` when it is available, which it is on windows-latest, and otherwise with PowerShell `Compress-Archive`. The release binary uses `#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]` so no console opens.
- **Network:** no network access beyond crates.io, and no secrets.

### README (`rewrites/maccy-alternative/README.md`)

- **Intro:** what the app is: a clipboard manager, an alternative to Maccy.
- **Install, macOS:** unzip, move the app to Applications, then right-click it and choose Open the first time, because the build is unsigned and not notarized. Also how to grant Accessibility permission for auto-paste.
- **Install, Windows:** unzip and run the exe.
- **Install, Linux:** untar, put the binary on PATH, and the .desktop file and icon in `~/.local/share/...`. It needs the appindicator and GTK runtime libraries. The hotkey works on X11 only.
- **Hotkeys and popup keys.**
- **Data location:** the exact folder on each OS, and a note that history never leaves the machine.
- **Building from source:** the Linux packages CI installs, `cargo build --release --locked`, and `scripts/package.sh`.
- **Licence:** MIT.
- **Credit line (exact text):** "Credit: inspired by Maccy (https://github.com/p0deje/Maccy, MIT license). Independent project, not affiliated with Maccy."

Also replace "None exists yet." in `rewrites/README.md` with a line that `maccy-alternative` exists. Leave `public/catalog/apps.json`, `.github/` and `AGENTS.md` unchanged.

## Decisions

- **UI: eframe/egui rather than iced.** It is the smaller immediate-mode UI, and documented patterns exist for combining it with tray-icon and global-hotkey. It needs no webview.
- **The icon is generated in code rather than committed as an image.** The guardrails reject image files outside `public/brand/`. Code is reviewable and shows the art is Rusty's own. Adding to `public/brand/` would mix app assets into the site.
- **The history limit caps unpinned items only.** Otherwise pinning many items could silently evict history, and pinned items must survive Clear anyway. Pin order is the order of pinning, so pinned items stay where the user put them.
- **A pinned duplicate stays pinned in place.** Pinning is an explicit user choice.
- **Paused state is not saved.** This avoids a surprise silent app after a restart.
- **Text larger than 1 MiB and whitespace-only text are skipped.** This keeps the history file and the popup fast.
- **Linux marker detection is a documented platform limit.** arboard does not expose MIME types, and adding a second clipboard stack would go against the few-dependencies goal. The brief allows "where the platform exposes that".
- **The hotkey is fixed in v0.1.0.** Ctrl+Shift+C collides with copy in many Linux terminals; the README notes this. A configurable hotkey is left for later.
- **Clear has no confirmation dialog.** Clear keeps pinned items, and the brief does not ask for one.
- **Assumption: the credit line.** The brief mentions a "given credit line" that is not in the step input. The README uses the site's wording above, built from the catalogue credit. The reviewer should replace it if issue #3 gives different text.
- **Assumption: the app's visible name is "Maccy alternative".** This follows the catalogue name and the product rule. The bundle id is `app.getrusty.maccy-alternative`.

## Out of scope

- Images, rich text and file items.
- Configurable hotkeys.
- Start at login.
- Single-instance enforcement.
- Code signing and notarization.
- An AppImage or .dmg.
- A Windows exe icon resource.
- Wayland global hotkeys.
- Sync or any network feature.
- Changing the catalogue entry to `beta` and adding downloads. That happens after a release, by a separate pull request.
- Changing CI or release workflows.

## Acceptance criteria

- A spec for the app exists at specs/<key>/SPEC.md and covers behaviour, crate choices with reasons, and platform limits.
- In rewrites/maccy-alternative, `cargo build --locked`, `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` all pass on Linux, and Cargo.lock is committed.
- Unit tests that need no display cover the history limit, moving duplicates to the top, pin order, pinned items surviving Clear, deleting one item, case-insensitive substring search, and saving then reloading history.
- Items offered while capture is paused, and items marked transient or concealed, are not added to history, and tests cover this through the core logic.
- With VERSION set, `scripts/package.sh x86_64-unknown-linux-gnu <out>` writes maccy-alternative-<version>-<platform>.tar.gz holding the binary, a .desktop file and the icon.
- package.sh supports the macOS targets (a zipped .app with an Info.plist where LSUIElement is true) and the Windows target (a .zip with the .exe), using bash and only tools available on GitHub runners.
- The README covers install for each OS (including right-click then Open for unsigned macOS builds), hotkeys, where data is stored, building from source, and the exact credit line.
- `npm test` still passes. No text says "Maccy in Rust", no Maccy artwork is included, and public/catalog/apps.json and .github/ are unchanged.
- The pull request's CI (build, test and clippy) passes on Linux, macOS and Windows.

## Tests

- **Spec:** this file.
- **Build, test and clippy:** run `cargo build --locked`, `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` in `rewrites/maccy-alternative` on Linux, with the CI apt packages installed. Check that `git ls-files rewrites/maccy-alternative/Cargo.lock` lists the file.
- **Core unit tests** in the library (`cargo test`), with no display or clipboard access:
  - Limit eviction of the oldest unpinned item, and trimming when the limit is lowered.
  - An unpinned duplicate moves to the top, and the count is unchanged.
  - A pinned duplicate stays in place.
  - Pinned items come first in pin order.
  - `clear()` keeps pinned items.
  - Delete by id.
  - Search is case-insensitive and matches substrings, and an empty query returns all items.
  - Save to a temp dir, then load gives equal items and settings.
  - A corrupt file loads as empty and is renamed.
  - The `icon` returns `size*size*4` bytes.
- **Capture rules** (core tests):
  - `offer` while paused adds nothing.
  - `transient` or `concealed` adds nothing.
  - Whitespace-only text adds nothing.
  - `Watcher` does not re-offer text first seen during a pause after resuming.
- **Linux package:** `VERSION=0.1.0 bash scripts/package.sh x86_64-unknown-linux-gnu /tmp/out`, then `tar -tzf /tmp/out/maccy-alternative-0.1.0-linux-x86_64.tar.gz` lists the binary, the `.desktop` file and the `.png`.
- **macOS and Windows packaging:** review the script; it uses only `codesign`, `ditto`, `iconutil`, `7z` or PowerShell, plus coreutils. The first tagged release proves it on runners. Also check that a wrong target or a missing `VERSION` exits non-zero.
- **README:** review it against the list above.
- **Guardrails:** run `npm test` from the repo root. Check that `git diff --stat main` shows no change under `public/` or `.github/`, and that a search for "Maccy in Rust" outside specs finds nothing.
- **CI:** the pull request's `rust-linux`, `rust-macos` and `rust-windows` jobs pass.

## Risks

- **Clippy `-D warnings` on three OSes:** `cfg`-gated code can be unused or warn on one OS only. Look at the platform modules.
- **Hidden-window wakeups:** eframe may not run `update` while the window is hidden. The hotkey and tray handlers must send the viewport commands themselves from their event handlers through a cloned `Context`. This is the most likely runtime bug; test by hand on each OS.
- **Linux tray and GTK threading:** this can deadlock or panic if GTK is initialised on two threads.
- **The banned phrase:** a variable name or a comment naming the macOS software marketplace fails `npm test`. Search `rewrites/` before committing.
- **Images in the tree:** any `.png`, `.icns` or `.ico` written outside `target/` (for example a `dist/` folder in the repo) fails `npm test` locally.
- **The x86_64 macOS package** builds a second, host binary for the icon, which adds build time within the 60-minute release timeout.
- **Linux dependency weight:** eframe, tray-icon (GTK) and enigo pull in many crates. Keep the feature flags trimmed and check that `cargo tree` has no webview crates.
