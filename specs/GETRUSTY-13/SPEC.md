# Explain and Send Screenshots alternative v0.1.0 (native Rust)

## Goal

Rusty users get a native desktop app for macOS, Windows and Linux that captures a screenshot (full screen under the cursor or a dragged region), lets them mark it up (arrow, rectangle, text, highlighter, blur/pixelate, crop, with undo/redo, colour and stroke width) and send it on (copy to clipboard or save a PNG). v0.1.0 ships as one self-contained crate under `rewrites/explain-and-send-screenshots-alternative/`, built and released by the existing shared CI and release workflow without changing them. Later features are follow-ups.

## Today

The base commit already contains a complete draft of the crate at `rewrites/explain-and-send-screenshots-alternative/`:

- `Cargo.toml` (edition 2024, `rust-version = "1.91"`, MIT, lib `esa` plus binary of the same name as the slug) and a committed `Cargo.lock`. Dependencies: `eframe` 0.33 (glow, no webview), `tray-icon`, `global-hotkey`, `xcap` pinned to 0.4.1 with `vendored`, `arboard`, `image` (png), `resvg` (icon), `ab_glyph`, `directories`, `toml`, `serde`, `chrono`; on Linux `gtk`, `x11rb`, `winit`; on Windows `windows-sys`.
- Pure, unit-tested modules: `src/annotate.rs` (tools, shapes, document, undo/redo history, crop), `src/geometry.rs` (drag to pixel rect, clamping, HiDPI view mapping, arrow head), `src/export.rs` (render, pixelate, PNG encode, timestamped unique file names, save), `src/settings.rs` (TOML load/save, defaults, hotkey parser), `src/actions.rs` (key to editor action: Enter, Cmd/Ctrl+C, Cmd/Ctrl+S, undo/redo), `src/messages.rs` (per-platform error texts: macOS Screen Recording, Wayland).
- OS/UI modules: `src/capture.rs` (xcap; monitor under cursor, primary as fallback; on macOS any failure maps to a permission error), `src/hotkey.rs` (Wayland detection, registration), `src/tray.rs` (menu: Capture region, Capture full screen, Settings..., Quit; a disabled "Hotkey unavailable on Wayland" line on Wayland), `src/clipboard.rs`, `src/icon.rs` (Rusty icon rasterised from SVG), `src/app.rs` (eframe app: hidden window while idle, woken by `request_repaint` from tray/hotkey events), `src/main.rs`.
- `scripts/package.sh <rust-target> <out-dir>`: builds `--release --locked --target`, writes `<slug>-<version>-<platform>` as a zipped `.app` (macOS, icon via `examples/iconset.rs` and `iconutil`), a `.zip` (Windows) or a `.tar.gz` (Linux). Unsupported targets exit 1.
- `README.md` (features, install of unsigned builds including macOS 15+ Open Anyway, permissions and platform limits, build, MIT licence and font notice) and `LICENSE` (MIT).

Shared infrastructure, which stays unchanged: `scripts/ci-rust.sh` runs `cargo build/test/clippy --all-targets -D warnings --locked` for every `rewrites/*/Cargo.toml` on Linux, macOS and Windows; `.github/workflows/release.yml` calls the crate's `package.sh` for `aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`. `rewrites/README.md` sets the per-rewrite contract. No clipboard-manager rewrite exists in the checkout; its conventions are taken from `rewrites/README.md`.

## Change

The build step completes and verifies the existing crate against the acceptance criteria; it does not start over. Behaviour after the change:

**Capture**
- Tray "Capture region" or the global hotkey (default `CmdOrCtrl+Shift+2`): the monitor under the cursor is captured and shown frozen; dragging selects a region, a click or Enter takes the whole screen, Esc cancels. Tray "Capture full screen" opens the editor on the whole monitor.
- Capture uses `xcap` (maintained, cross-platform). On macOS, missing Screen Recording access or any capture failure shows a message that names System Settings > Privacy & Security > Screen Recording and asks to reopen the app.
- Linux X11: hotkey, tray and region capture all work. Linux Wayland: the hotkey is not registered; a message at start and a disabled tray line say so; tray capture still runs (through the portal when xcap uses it); a direct-capture failure shows a message suggesting allowing the prompt or an X11 session.

**Editor**
- Tools: arrow, rectangle, text, highlighter (translucent), blur/pixelate, crop. Colour presets plus picker; stroke width 1 to 20. Undo Cmd/Ctrl+Z, redo Cmd/Ctrl+Shift+Z or Ctrl+Y; crop and text edits are undoable; a new action clears redo.
- Pixelate replaces each block with its average colour in the exported pixels, applied to what is drawn below it, so the original pixels are not in the PNG.

**Send**
- Enter copies the annotated (and cropped) image to the clipboard and closes the editor; while typing text, Enter first finishes the text.
- Cmd/Ctrl+C copies and keeps the editor open. Cmd/Ctrl+S saves `Screenshot YYYY-MM-DD at HH.MM.SS.png` into the save folder (created if missing, suffix ` (2)` etc. on collision). Errors from clipboard or save are shown, not swallowed.

**Settings and idle**
- `settings.toml` in the platform config folder (`directories`), with `hotkey` and `save_folder`. Missing file gives defaults; a malformed file or invalid hotkey gives defaults plus a warning; unknown keys are ignored. Defaults: `CmdOrCtrl+Shift+2` and Pictures/Screenshots (home/Pictures/Screenshots when no Pictures folder is known).
- Idle: the window is hidden and the event loop only wakes on tray, hotkey or UI events (no continuous repaint).

**Packaging and docs**
- `package.sh` as above for the four targets. README as above, using only the name "Explain and Send Screenshots alternative" and Rusty's own icon.

Files likely to change: anything under `rewrites/explain-and-send-screenshots-alternative/` (source, tests, `Cargo.lock`, README, `package.sh`). Nothing else.

## Decisions

- Build on the crate already in the base commit instead of rewriting it: it already matches the brief's structure, and the build step only has to close gaps the criteria reveal. Reason: smaller, reviewable diff.
- Follow `rewrites/README.md` as the convention source, since the clipboard-manager rewrite the brief mentions is not in the checkout (assumption: its conventions are those documented there).
- Keep `xcap` pinned to 0.4.1 with `vendored`: newer versions need PipeWire headers that the release workflow does not install, and the workflow must not change.
- macOS: treat every capture failure as a Screen Recording permission problem. Reason: that is by far the common cause and the brief asks for that message.
- Wayland: detect via `WAYLAND_DISPLAY` / `XDG_SESSION_TYPE`; skip hotkey registration there; keep the eframe window on XWayland when available so hide/show and the region overlay work.
- Save file format and name: PNG, timestamped, never overwrite. Reason: matches common screenshot tools' behaviour and avoids data loss.
- `rewrites/README.md` ("None exists yet") and the catalogue entry in `public/catalog/apps.json` are left as they are: the brief keeps shared files unchanged, and the catalogue moves to beta when a person releases.

## Out of scope

- Code signing, notarisation, installers (.dmg, .msi), AppImage.
- Upload/sharing to any service, history of captures, window capture, screen recording, OCR.
- Changes to `scripts/`, `.github/`, the root package, `rewrites/README.md` or the catalogue.
- Settings UI for anything other than the hotkey and save folder.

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

- Spec: this file at `specs/GETRUSTY-13/SPEC.md`.
- CI: `bash scripts/ci-rust.sh` from the repository root (CI runs it on all three OSes), plus `cargo fmt --check --manifest-path rewrites/explain-and-send-screenshots-alternative/Cargo.toml`.
- Packaging: `VERSION=0.1.0 bash rewrites/explain-and-send-screenshots-alternative/scripts/package.sh <target> dist` on each matching OS (the release workflow does this on tag push); on Linux it must write `explain-and-send-screenshots-alternative-0.1.0-linux-x86_64.tar.gz`.
- Pixelate: `export.rs` tests `pixelate_destroys_the_original_pixels` (region pixels differ from originals and equal block averages) and `pixelate_runs_on_what_is_drawn_below_it`, on the PNG-decoded output.
- Model/geometry/export/settings: `annotate.rs` (add/undo/redo, redo cleared, crop set/replace/undo/clip, text edit undo), `geometry.rs` (drag normalising, clamping, HiDPI mapping, crop intersection), `export.rs` (cropped PNG size, shapes draw pixels, unique names), `settings.rs` (defaults when missing, default folder Pictures/Screenshots, round trip, malformed file, invalid hotkey, parser), `hotkey.rs` (default maps to CmdOrCtrl+Shift+2).
- Send keys: `actions.rs` tests map Enter to copy-and-close (not while editing text), Cmd/Ctrl+C to copy, Cmd/Ctrl+S to save; `app.rs` wires these actions to the clipboard and `export::save_png`. Manual check on one desktop.
- Platform messages: `messages.rs` and `capture.rs` tests (macOS failure gives the Screen Recording message; Wayland messages), `tray.rs` test (Wayland menu keeps capture items and shows the note).
- Guardrails: `git diff --name-only main` lists only `specs/GETRUSTY-13/` and `rewrites/explain-and-send-screenshots-alternative/`; `Cargo.lock` contains no `wry`/`webview2` crate.
- README: review of the README sections listed in the criteria.

## Risks

- Cross-platform builds can only be fully proven by CI on macOS and Windows; reviewers should check the CI run, not just a Linux build.
- `xcap` behaviour on Wayland depends on the desktop's portal; tray capture may prompt or fail on some compositors. Look at `src/capture.rs` and `src/messages.rs`.
- HiDPI coordinate mapping between egui points and captured pixels (`src/geometry.rs`, `src/capture.rs` `monitor_points`) is easy to get wrong on mixed-DPI multi-monitor setups.
- Idle CPU depends on `app.rs` never calling `request_repaint` in a loop while hidden; check `request_repaint_after` use around line 809.
- `package.sh` on Windows depends on 7z, zip or PowerShell being present in Git Bash.
