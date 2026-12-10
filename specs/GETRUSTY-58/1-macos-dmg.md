# Branded macOS dmg for Patina and Rusty Shot

## Goal

macOS users of Patina and Rusty Shot get a proper disk image instead of a bare zip: they open the dmg, see a dark rust branded window with the app on a glow and a short instruction, and start the app from there. This is the first of four changes that give both rewrites real installers on every platform. The zip stays, so nothing that links to it breaks.

## Today

- `rewrites/patina/scripts/package.sh` and `rewrites/rusty-shot/scripts/package.sh` build the `.app`, ad-hoc sign it, zip it with `ditto` and check the unzipped copy with `codesign --verify`. Patina's platform names are `macos-arm64` and `macos-x86_64`; Rusty Shot's are `macos-aarch64` and `macos-x86_64`.
- Icons come from the app binary itself: Patina has `--write-icon <path.png> <size>` (`rewrites/patina/src/main.rs`, `src/icon.rs`, drawn in code); Rusty Shot has `--write-iconset <dir>` (`rewrites/rusty-shot/src/main.rs`, `src/icon.rs`, rendered with `resvg` from `public/brand/rusty.svg`). When cross-building for the other Mac architecture, Patina builds a host binary for this; Rusty Shot uses `cargo run --release` on the host.
- The release workflow runs `package.sh <target> dist` and uploads every file in `dist/` (`rewrites/README.md`, contract allows a `.dmg`).
- No SVG artwork is kept in either crate today.

## Change

1. **Background artwork in each crate.** Add `rewrites/<slug>/assets/dmg-background.svg` (640 x 400 user units): a dark rust background (near-black brown to deep rust, Rusty's palette: accent `#b7410e`), a soft radial glow centred where Finder will place the app icon, and two lines of text under the glow: `Double-click Patina to open` (or `Double-click Rusty Shot to open`) and `Installs automatically to Applications`. The app icon itself is not drawn into the SVG: Finder places the real app icon on the glow.
2. **Rendering the SVG with the app binary.** Add a package-time option to each app, `--write-dmg-background <path.png> <scale>` (scale 1 or 2), handled in `main.rs` next to the existing icon options, with the rendering in a small module (for example `src/dmg.rs`). It embeds the SVG with `include_bytes!`, renders it with `resvg` at 640x400 times the scale and writes a PNG. Text is rendered with `resvg`'s `text` feature using a font embedded in the binary (from `epaint_default_fonts`), never system fonts, so the output is the same on every machine. Patina gains `resvg` (and an explicit `epaint_default_fonts` matching its `eframe` version) as dependencies; Rusty Shot turns on `resvg`'s `text` feature. `Cargo.lock` is updated. Bad arguments exit with code 2 and a usage line, a write failure exits non-zero, as the icon options do.
3. **dmg in package.sh (macOS only, after the zip is written and checked).**
   - Stage a folder holding a `ditto` copy of the signed `.app`, a symlink `Applications -> /Applications` and `.background/background.png` (1x) plus a 2x copy; combine them into `.background/background.tiff` with `tiffutil -cathidpicheck` when that works, else use the 1x PNG.
   - Create a read-write image from the folder with `hdiutil create` (volume name = the app name, HFS+), attach it with `-nobrowse -noautoopen` at a mount point under the staging folder, and run an `osascript` Finder script that sets icon view, hides toolbar and status bar, sets the window to 640x400, icon size 128, the background picture, the app icon centred on the glow and the Applications link smaller-weighted in the lower right. The `osascript` call runs under a time limit (it can hang waiting for Automation permission on build machines).
   - **Fallback:** if `osascript` fails or times out, print `package.sh: Finder layout failed, building a plain dmg` to stderr, detach, and build the dmg from a staging folder holding only the app and the Applications link. This is a warning, not an error.
   - `sync`, detach (retry a few times), convert to the final compressed read-only image `<slug>-<version>-macos-<arch>.dmg` with `hdiutil convert -format UDZO`, ad-hoc sign the dmg with `codesign --force --sign - --timestamp=none`, run `hdiutil verify`, then attach it read-only and run `codesign --verify --deep --strict` on the app inside and check the `Applications` link exists; detach. Any failure in these checks stops the script with `die`.
   - `<arch>` keeps each script's existing platform name (`arm64` for Patina, `aarch64` for Rusty Shot), so the dmg sits next to the zip with the same name stem.
   - Everything is staged under the existing staging folder and cleaned up; a stale dmg in the out dir is replaced.
4. **READMEs.** Both `rewrites/<slug>/README.md` macOS install steps lead with the dmg: open the dmg, double-click (or drag to Applications), with the existing Gatekeeper steps kept; the zip is mentioned as an alternative. The build-from-source sections mention that `package.sh` writes a `.dmg` and a zipped `.app` for macOS.

## Decisions

- The SVG is rendered by the app's own binary with `resvg`, like Rusty Shot's icon, because macOS has no built-in SVG-to-PNG tool that works reliably in scripts and the contract forbids network installs. Fonts are embedded so the result does not depend on the build machine.
- The real app icon is placed on the glow by Finder rather than baked into the picture, so the icon is not drawn twice and the user double-clicks exactly what they see.
- Keep the existing per-crate `<arch>` naming (`arm64` vs `aarch64`) rather than unify it: renaming assets would break existing download links and is not asked for.
- The background text says the app installs itself, which becomes true with change 2 (self-install). Assumption: the two ship in the same release.
- The fallback is triggered by `osascript` failure or timeout only; every other `hdiutil` or `codesign` failure still stops packaging, because a broken dmg must not be uploaded.

## Out of scope

- Self-install on first launch (change 2), Windows installer (change 3), Linux deb (change 4).
- Developer ID signing or notarisation; a custom volume icon.
- Changes under `.github/`, top-level `scripts/`, `public/` (including the catalogue's download lists), and any version number.

## Acceptance criteria

- On macOS, running package.sh for each rewrite produces <slug>-<version>-macos-<arch>.dmg plus the existing zip, and hdiutil verify passes on the dmg.
- The app inside the dmg passes codesign -v, and the dmg holds the app, an Applications link and, when osascript layout works, the branded background made from the SVG in the crate.
- When osascript layout fails, package.sh still produces a plain dmg with an Applications link, not an error.
- cargo test and cargo clippy pass for both the Patina and Rusty Shot crates.
- No files change under .github/, the top-level scripts/ or public/, and no version numbers change.
- Each README's macOS install steps describe opening the dmg.

## Tests

- Unit tests in each crate for `--write-dmg-background`: writes a PNG of 640x400 at scale 1 and 1280x800 at scale 2; the pixels are mostly dark with rust tones; some light text pixels appear in the lower half; missing or bad arguments return exit code 2; an unwritable path returns a failure code.
- On a Mac: `VERSION=0.2.0 bash rewrites/<slug>/scripts/package.sh aarch64-apple-darwin /tmp/out` for both crates, then `hdiutil verify` on the dmg, attach it and `codesign -v` the app, `ls -la` shows `Applications -> /Applications` and `.background`.
- Fallback: run with `osascript` made to fail (for example a `PATH` with a stub `osascript` that exits 1) and check a dmg is still written with the app and the Applications link.
- `cargo test` and `cargo clippy --all-targets -- -D warnings` in both crates; `git diff --stat` shows no paths under `.github/`, `scripts/`, `public/` and no `version =` change.

## Risks

- `osascript` Finder scripting can hang or be denied on CI runners; the time limit and fallback must be checked by a reviewer.
- `hdiutil detach` can fail with "resource busy" right after Finder touches the volume; retries are needed.
- Adding `resvg` with `text` to Patina grows the binary and `Cargo.lock`; check clippy and the release size.
- The 2x background TIFF path differs between macOS versions; the 1x PNG fallback covers it.
