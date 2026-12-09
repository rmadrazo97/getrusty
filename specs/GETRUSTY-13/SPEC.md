# Explain and Send Screenshots alternative v0.1.0 (native Rust)

One new crate, `rewrites/explain-and-send-screenshots-alternative/`, gives Rusty users a native tray app on macOS, Windows and Linux. It captures a screen or a region, marks it up and copies or saves it. Shared files outside the crate stay unchanged.

## Goal

Rusty users want a light native desktop tool to take a screenshot, annotate it (arrow, rectangle, text, highlighter, blur/pixelate, crop) and send it on: copy to the clipboard or save as PNG. v0.1.0 fits in one pull request. It is built independently of the closed-source original, with none of its code, art or text. It uses only the name "Explain and Send Screenshots alternative" and Rusty's own icon. Later features come as follow-ups.

## Today

- `rewrites/README.md` sets the rewrite contract. Each rewrite lives in `rewrites/<slug>/` with its own `Cargo.toml` and committed `Cargo.lock`. It also provides `rewrites/<slug>/scripts/package.sh <rust-target> <out-dir>`, which runs under bash on every OS, reads `VERSION` from the environment, builds with `cargo build --release --locked --target <rust-target>` and writes `<slug>-<version>-<platform>.<ext>` into `<out-dir>`.
- No rewrite exists yet. `rewrites/` holds only its README. The brief mentions an existing clipboard-manager rewrite, but the checkout has none: `maccy-alternative` is only a `requested` catalogue entry in `public/catalog/apps.json`. This crate is the first rewrite.
- `scripts/ci-rust.sh` runs `cargo build --locked`, `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings` for every `rewrites/*/Cargo.toml`. It does not run `cargo fmt`.
- `.github/workflows/ci.yml` runs that script on `ubuntu-22.04`, `macos-latest` and `windows-latest`. On Linux it installs only these system libraries: libxcb-render0, libxcb-shape0, libxcb-xfixes0, libxkbcommon, libx11, libxi, libxtst, libxdo, libgtk-3, libayatana-appindicator3, libwayland, libssl (dev packages) and pkg-config.
- `.github/workflows/release.yml` runs on a tag `<slug>-v<version>`. It calls `package.sh` for `aarch64-apple-darwin` and `x86_64-apple-darwin` (both on `macos-latest`, so x86_64 is cross-compiled), `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`, then uploads everything in `<out-dir>`.
- `scripts/guardrails.mjs` (run by `npm test`) walks the whole repository, skipping `target/`:
  - Image files (`.png`, `.svg`, `.ico`, `.icns` and so on) are allowed only in `public/brand/`.
  - Text files (`.md`, `.rs`, `.toml`, `.json`, `.yml`, ...) must not match its banned-phrase pattern (rule 3). That pattern is the two words "app" and "store" joined by optional space, dash or underscore, in any case, so ordinary prose like "the app" followed by "stores ..." also trips it.
- Rusty's icon is `public/brand/rusty.svg`.

## Change

### Crate layout

Slug and folder: `rewrites/explain-and-send-screenshots-alternative/`. The binary has the same name. Files:

- `Cargo.toml`:
  - edition 2024, `rust-version = "1.91"`, `license = "MIT"`, version `0.1.0`.
  - A release profile with `lto = "thin"` and `strip = true`.
- `Cargo.lock` (committed).
- `.gitignore` with `/target`.
- `LICENSE` (MIT, holder "Rusty contributors").
- `README.md`.
- `scripts/package.sh`.
- `src/`: the modules below.
- No image file is committed in the crate. The icon is embedded at compile time from `public/brand/rusty.svg` with `include_bytes!` and rasterised at runtime (`resvg`/`tiny-skia`) for the tray, the window icon and the packaged macOS icon.

Pure, unit-tested modules, with no UI or OS calls:

- `annotate`: the document model.
  - `Tool` (Arrow, Rect, Text, Highlighter, Pixelate, Crop), `Shape` (with colour, stroke width and geometry in image-pixel coordinates) and `Document` (base image size, ordered shapes, optional crop rect).
  - `History` with `apply`, `undo` and `redo`. A new action clears the redo stack. Undo and redo cover adding a shape, editing text, and setting or clearing the crop.
- `geometry`:
  - Normalising a drag (any direction) into a rect, and clamping to image bounds.
  - Minimum-size rules: drags under 3 px are ignored.
  - Converting between screen points and image pixels (scale factor, pan offset, zoom-to-fit).
  - Selecting a region on HiDPI monitors (logical points to physical pixels).
  - Crop rect intersection, and arrow-head geometry.
- `export`:
  - Renders a `Document` onto the base `RgbaImage` in z-order, then applies the crop, and encodes PNG bytes.
  - Drawing uses `tiny-skia` (anti-aliased strokes). Text uses `ab_glyph` with a font embedded in the binary, taken from egui's default fonts.
  - Pixelate replaces each block of the region (block size `max(8, shortest side / 12)` px) with that block's average colour. The pass runs on the composited pixels at its z position, so the original pixels are not in the output.
- `settings`:
  - `Settings { hotkey: String, save_folder: PathBuf }`, stored as TOML at `<platform config dir>/settings.toml`. The config dir comes from the `directories` crate: `~/Library/Application Support/...` on macOS, `%APPDATA%\...` on Windows, `$XDG_CONFIG_HOME/...` on Linux.
  - Defaults: hotkey `CmdOrCtrl+Shift+2`, which is Cmd on macOS and Ctrl elsewhere. Save folder `<Pictures>/Screenshots`, falling back to `<home>/Pictures/Screenshots` when the OS reports no Pictures folder.
  - A missing file gives the defaults. A malformed file gives the defaults plus a warning string the UI shows. Unknown keys are ignored.
  - Includes the hotkey string parser and validator: modifiers `CmdOrCtrl`, `Cmd`, `Ctrl`, `Alt`, `Shift`, plus one key such as a letter, digit or F1-F12.
- `actions`: maps a key plus modifiers, plus "is a text box being edited", to an editor action: CopyAndClose, Copy, Save, Undo, Redo, Cancel or None. Kept pure so the send shortcuts can be unit-tested.
- `messages`: the user-facing texts for platform limits and errors, chosen from a platform and an error kind: macOS Screen Recording permission, Wayland hotkey unavailable, Wayland capture failure, save failure and clipboard failure.

Platform and UI modules (thin, not unit-tested beyond what compiles):

- `capture`:
  - Uses a maintained cross-platform capture crate (`xcap` preferred) to capture the monitor under the cursor, falling back to the primary monitor when the cursor position is unknown, for example on Wayland.
  - On macOS it checks Screen Recording access first (`CGPreflightScreenCaptureAccess`; on the first denial it calls `CGRequestScreenCaptureAccess` once). It reports `PermissionDenied` when access is missing or capture fails.
- `hotkey`:
  - Registers the stored hotkey with `global-hotkey`, and re-registers when settings change.
  - On Wayland (`WAYLAND_DISPLAY` set or `XDG_SESSION_TYPE=wayland`) it does not register and reports `Unavailable`.
- `tray`:
  - A `tray-icon` menu with: Capture region, Capture full screen, Settings..., Quit.
  - On Wayland, when the hotkey is unavailable, the menu also shows the disabled item "Hotkey unavailable on Wayland".
  - On Linux the tray runs GTK on its own thread, as `tray-icon` requires.
- `clipboard`: one long-lived `arboard::Clipboard`, with the `wayland-data-control` feature, kept in app state so Linux clipboard contents survive while the app runs.
- `app`: the `eframe` app using the native egui renderer, no webview. It contains the region overlay, the editor window, the settings window and the message window.

### Behaviour

1. **Start.** The app starts with no visible window and puts a tray icon (Rusty's icon) with the tooltip "Explain and Send Screenshots alternative". macOS `Info.plist` sets `LSUIElement` so it has no Dock icon. Windows release builds use the windows subsystem, so no console window opens. It loads settings and registers the hotkey. When registration fails (Wayland, or the shortcut is taken), it shows a message window once with the text from `messages`.
2. **Capture.**
   - The hotkey and the tray item "Capture region" capture the monitor under the cursor. They show the frozen image in a borderless full-screen overlay where the user drags a rectangle:
     - Releasing the mouse opens the editor on that region.
     - Enter, or a click without dragging, takes the whole screen.
     - Esc cancels.
   - "Capture full screen" opens the editor on the whole monitor directly.
   - The app's own windows are hidden before capture.
3. **Capture failure.**
   - On macOS the app shows a message: Screen Recording permission is needed; open System Settings, Privacy and Security, Screen Recording; turn on "Explain and Send Screenshots alternative"; then quit and reopen the app.
   - On Wayland, when direct capture fails, the message says so and suggests allowing the desktop's screenshot prompt or using an X11 session.
   - Other errors show the error text.
4. **Editor.**
   - The editor window shows the image zoomed to fit.
   - Toolbar: Arrow, Rectangle, Text, Highlighter, Blur (pixelate), Crop; a colour picker with a few presets (red default); a stroke width slider from 1 to 20 (default 4); Undo, Redo, Copy, Save, Done.
   - Tool behaviour:
     - Arrow: drag from tail to head.
     - Rectangle: drag an outline.
     - Highlighter: a freehand stroke, semi-transparent (alpha about 40%) and three times the stroke width.
     - Text: click to place a box and type. The size follows the stroke width.
     - Blur: drag a rect that is pixelated in the preview and the export.
     - Crop: drag a rect. Setting a new crop replaces the old one, and the crop is undoable.
   - Shortcuts: Cmd/Ctrl+Z undoes. Cmd/Ctrl+Shift+Z and Ctrl+Y redo.
5. **Send.**
   - **Enter** copies the exported image to the clipboard and closes the editor. While a text box is being edited, Enter first finishes the text.
   - **Cmd/Ctrl+C** copies and keeps the editor open, with a short "Copied" notice.
   - **Cmd/Ctrl+S** saves a PNG named `Screenshot YYYY-MM-DD at HH.MM.SS.png` (local time) into the save folder. It creates the folder if missing and adds ` (2)`, ` (3)` and so on when the name exists. It then shows the saved path.
   - **Esc** closes without copying.
   - A clipboard or save error shows a message and keeps the editor open.
6. **Settings window** (tray, Settings...):
   - Holds a hotkey text field, validated by the `settings` parser, and a save-folder text field.
   - Save writes `settings.toml` and re-registers the hotkey. An invalid hotkey is rejected with a message and the old one is kept.
7. **Idle.**
   - No continuous repaint. The UI repaints only on input or on tray or hotkey events: their handlers send a message on a channel, then call `ctx.request_repaint()`, plus `ViewportCommand::Visible(true)` when a window must appear. The window hidden while idle must still react to those events.
   - Captured images are dropped when the editor closes.

### Packaging (`scripts/package.sh <rust-target> <out-dir>`)

- Uses bash with `set -euo pipefail`. `VERSION` comes from the environment and falls back to the version in `Cargo.toml`. The script runs `cargo build --release --locked --target <rust-target>` in the crate folder and works from any current directory.
- macOS targets: builds `Explain and Send Screenshots alternative.app` with:
  - `Info.plist`: bundle name, version, `LSUIElement`, minimum system version 11.0.
  - The binary.
  - `AppIcon.icns`, generated at package time from the embedded Rusty SVG: a small host-built helper (for example a cargo example) writes PNG sizes into a temporary iconset, then `iconutil` runs. Nothing is committed.
  - Zips it with `ditto -c -k --keepParent` into `<slug>-<version>-macos-aarch64.zip` or `-macos-x86_64.zip`.
- Windows: `<slug>-<version>-windows-x86_64.zip` with the `.exe`, `README.md` and `LICENSE`.
- Linux: `<slug>-<version>-linux-x86_64.tar.gz` with the binary, `README.md` and `LICENSE`.
- An unknown target exits non-zero with a message. The script needs no network beyond crates.io and no secrets.

### README (crate)

The README covers:

- What the app does: capture, tools, send shortcuts, tray, settings and where they are stored.
- Install of unsigned builds:
  - macOS: unzip and move to Applications. On first launch macOS 15+ blocks it: open System Settings, Privacy and Security, and choose Open Anyway. On older macOS: right-click, Open.
  - Windows: SmartScreen, More info, Run anyway.
  - Linux: extract and run. Notes X11 vs Wayland.
- Permissions: macOS Screen Recording. Linux Wayland limits (no global hotkey, capture through the tray and the desktop portal).
- The MIT licence, and the embedded font's licence notice.
- It uses only the name "Explain and Send Screenshots alternative" and states it is independent of, and contains nothing from, the original. It references only Rusty's icon, with no image files.

## Decisions

- **Slug `explain-and-send-screenshots-alternative`**: follows the `<app>-alternative` pattern of `maccy-alternative`. The tag is `explain-and-send-screenshots-alternative-v0.1.0`.
- **Follow `rewrites/README.md`, not a clipboard-manager crate**: the brief says to follow an existing clipboard-manager rewrite, but none exists in the checkout. Assumption: the README contract is the pattern meant.
- **One "Blur" tool that pixelates**: a real blur can sometimes be partly reversed. Averaging fixed blocks of at least 8 px removes the originals and is easy to prove in a test.
- **Crop is part of the undoable model and applied at export**: undo/redo works for crop, and annotation coordinates stay in original pixels.
- **The hotkey starts region capture; full screen is reachable from the overlay (Enter or click) and the tray**: one hotkey covers both modes without a second setting.
- **Esc closes the editor without copying**: a common convention, and it gives a way out of the editor.
- **Icon embedded from `public/brand/rusty.svg`, no committed images**: `scripts/guardrails.mjs` allows image files only in `public/brand/`.
- **No text in the crate may match the guardrails' banned-phrase pattern**, including identifiers and comments. For example, write "keeps settings" instead of "the app" followed by "stores settings". Otherwise `npm test` fails.
- **Linux system libraries limited to what CI installs**: CI cannot be changed. The capture crate's version and features must build with only those libraries. If `xcap`'s current release needs others (for example PipeWire development files), pin an older `xcap` that does not, or use an equivalent maintained crate. Record the choice in the README.
- **Text export font from egui's default fonts**: there is no extra asset, and its licence is noted in the README.
- **`cargo fmt --check`** is not in `ci-rust.sh`. The build step runs it locally, and the crate stays fmt-clean.
- **No catalogue entry in this change**: the brief scopes the crate only. Adding or updating `public/catalog/apps.json` comes when a release ships.

## Out of scope

- Changes to `scripts/`, `.github/`, the root `package.json` or lock file, `public/` and the catalogue.
- Code signing, notarisation, installers, AppImage, auto-update and launch at login.
- Window capture, scrolling capture, screen recording, capture history, upload or share links, and OCR.
- A Windows `.exe` file icon resource (the runtime window and tray icons are Rusty's).
- A shortcut recorder UI (the hotkey is typed as text) and a folder picker dialog.

## Acceptance criteria

- The spec exists at specs/<key>/SPEC.md and covers capture, editor tools, send actions, tray, settings and platform limits (macOS permission, Wayland fallback).
- The new crate builds and passes scripts/ci-rust.sh (build, test, clippy -D warnings) on Linux, macOS and Windows with stable Rust 1.91, and cargo fmt --check passes.
- The crate's package.sh <rust-target> <out-dir> produces a release asset for each of aarch64/x86_64 macOS, x86_64 Windows and x86_64 Linux when run on the matching OS.
- Unit tests show that exporting an image with a pixelate/blur region changes the pixels in that region, so the original pixels cannot be recovered from the PNG.
- Unit tests cover the annotation model with undo/redo, crop and region geometry, PNG export, and saving and loading settings (hotkey, save folder) with defaults Cmd/Ctrl+Shift+2 and Pictures/Screenshots.
- In the editor, Enter copies the annotated image to the clipboard and closes; Cmd/Ctrl+C copies without closing; Cmd/Ctrl+S saves a PNG.
- When capture fails on macOS, the app shows a message about the Screen Recording permission. On Wayland, the app shows a message when the hotkey or direct capture is unavailable, and capture from the tray still works.
- No files under scripts/, .github/ or the root package change, and the UI uses no webview.
- The crate README covers features, how to install unsigned builds (including macOS 15+ Open Anyway), required permissions and the MIT licence. It uses only the approved product name and Rusty's own icon.

## Tests

- Spec: this file exists at `specs/GETRUSTY-13/SPEC.md`.
- Build, lint and test: `bash scripts/ci-rust.sh` passes on the PR's three CI jobs (`rust-linux`, `rust-macos`, `rust-windows`). `cargo fmt --check --manifest-path rewrites/explain-and-send-screenshots-alternative/Cargo.toml` passes. Locally, `cargo +1.91 build --locked` confirms the minimum version.
- Packaging: run `bash rewrites/explain-and-send-screenshots-alternative/scripts/package.sh x86_64-unknown-linux-gnu "$PWD/dist"` on Linux and check that the `.tar.gz` contains the binary, README and LICENSE. The macOS and Windows assets are shown by a release dry run (a person pushes a pre-release tag), since CI cannot be changed.
- Pixelate: an `export` unit test builds a noisy gradient image in code, adds a Pixelate region, exports PNG bytes and decodes them. It then asserts that:
  - every block in the region is one uniform colour;
  - at least one pixel in each block differs from the original;
  - pixels outside the region are unchanged.
- Model and geometry:
  - `annotate` tests: add, undo, redo; the redo stack clears after a new action; crop set and undo.
  - `geometry` tests: drag normalisation in all four directions, clamping, HiDPI scaling, screen-to-image round trip, and crop intersection.
  - `export` tests: PNG decodes, has the cropped size, and a rect stroke colours the expected pixels.
- Settings tests use a temporary dir:
  - defaults when the file is missing (`CmdOrCtrl+Shift+2`, and a save folder ending in `Pictures/Screenshots`);
  - save then load round trip;
  - a malformed file gives the defaults and a warning;
  - the hotkey parser accepts and rejects strings correctly.
- Send actions: unit tests on `actions` map:
  - Enter to CopyAndClose, but to None (finish text) while editing text;
  - Cmd/Ctrl+C to Copy;
  - Cmd/Ctrl+S to Save;
  - Cmd/Ctrl+Z to Undo; Cmd/Ctrl+Shift+Z and Ctrl+Y to Redo; Esc to Cancel.
- The clipboard and close behaviour are checked by hand on each OS (noted in the PR).
- Platform messages:
  - `messages` unit tests: a macOS permission error yields text naming Screen Recording and the System Settings path. Wayland yields the hotkey-unavailable and capture-failed texts.
  - The `hotkey` module's Wayland detection is a pure function of environment values and is unit-tested.
  - Tray capture on Wayland is checked by hand.
- Untouched files: `git diff --name-only main` lists only `specs/GETRUSTY-13/` and `rewrites/explain-and-send-screenshots-alternative/`. `cargo tree` shows no `wry` or `webview` crate. `npm test` still passes (guardrails: no images outside `public/brand/`, no banned phrase).
- README: review it against the list in the README section, and check for the name and "Open Anyway".

## Risks

- **Linux system libraries**: the biggest risk. The capture crate, the tray (GTK/appindicator) and the clipboard must build with only the libraries CI installs. Review `Cargo.toml` features and the Linux CI log.
- **MSRV 1.91 vs latest crates**: the newest eframe, xcap or tray-icon releases may need a newer Rust. Pin versions that build on 1.91. CI uses latest stable, so new clippy lints must also pass.
- **Event loop integration**: on macOS, `tray-icon` and `global-hotkey` must be created on the main thread after the event loop starts. On Linux the tray needs its own GTK thread. A hidden eframe window may not call `update` on some platforms; review how tray and hotkey events wake the UI.
- **Idle CPU**: any `request_repaint()` in steady state defeats it. Look for repaint calls outside event handlers.
- **macOS Screen Recording detection**: newer macOS may return a wallpaper-only image instead of an error. The preflight check is the main signal.
- **Cross-compiling x86_64 macOS on an arm64 runner**: the icon helper must be built for the host, not the target.
- **Guardrails**: a committed image or the banned phrase anywhere in the crate fails `npm test` in CI.
- **Pixelate preview vs export**: the editor preview and the exported PNG must use the same block rule. Review that `export` is the single source.
