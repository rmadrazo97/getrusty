# macOS apps move themselves to Applications on first launch

## Goal

A macOS user who double-clicks Patina or Rusty Shot inside the dmg (or anywhere outside an Applications folder) ends up with the app installed in Applications and running from there, with the dmg ejected, without dragging anything. This makes the dmg's "Installs automatically to Applications" line true. Failures are the only thing the user is told about.

## Today

- Both apps start straight into their UI: `rewrites/patina/src/main.rs` (`command` then `app::run`) and `rewrites/rusty-shot/src/main.rs` (`command` then `rusty_shot::app::run`). Neither checks where it runs from.
- The bundles carry `CFBundleShortVersionString` = the package version in `Contents/Info.plist` (written by each `scripts/package.sh`). The crate version is `0.2.0` in both `Cargo.toml` files.
- Change 1 ships the dmg with volume name equal to the app name.

## Change

1. **Pure decision module in each crate** (for example `src/self_install.rs`, compiled on every OS so it is tested in CI everywhere). A function takes plain data and returns a decision, with no file system or process access:
   - inputs: the running bundle path (or none when not running from a `.app`), the home folder, whether `/Applications` is writable, the installed copy found in `/Applications` and in `~/Applications` (each: path plus version text, or none), and the app's own version (`CARGO_PKG_VERSION`);
   - outputs: `Stay` (no action), `OpenInstalled(path)` (an equal or newer copy is already installed), or `Install { dest, replace }`.
   - Rules: not in a `.app` bundle -> `Stay`. The bundle is anywhere under `/Applications` or `~/Applications` (subfolders included) -> `Stay`. An installed copy with a version equal to or newer than ours -> `OpenInstalled`, never replace. An installed copy with a version that cannot be parsed -> `Stay` (it may be newer). An older installed copy -> `Install` over that copy's location. No installed copy -> `Install` into `/Applications/<App>.app` when `/Applications` is writable, else `~/Applications/<App>.app`.
   - Versions compare as dotted numbers (`0.10.0` > `0.9.1`; a pre-release suffix such as `-beta` sorts before the plain release).
2. **macOS-only effects** (`#[cfg(target_os = "macos")]`), run at the very start of the app, before any window or tray:
   - gather the inputs: the bundle path from the executable path; writability by creating and removing a temporary file in `/Applications`; installed versions read from each candidate's `Info.plist` with `plutil -extract CFBundleShortVersionString raw`;
   - `Install`: copy with `ditto` to a temporary name in the destination folder (creating `~/Applications` if needed), then swap it into place (remove the old bundle only after the copy succeeded); relaunch with `open -n <dest> --args --eject-volume <volume>`, and exit;
   - `OpenInstalled`: `open` that copy with the same eject argument and exit;
   - the source volume is the `/Volumes/<name>` that holds the running bundle; when macOS runs the app from a translocated (randomised read-only) path, the volume is `/Volumes/<App name>` if it holds `<App name>.app`; otherwise no eject is requested;
   - the relaunched app sees `--eject-volume <path>`, ejects it with `hdiutil detach` (retrying for a few seconds while the old process exits), ignores the argument otherwise, and starts normally. Only paths under `/Volumes/` are accepted.
   - on any failure (copy, swap, relaunch) the app shows one native alert (`osascript` `display alert`) naming what failed and that the app will keep running from where it is, then starts normally. Eject failure is silent.
3. **READMEs**: both macOS install sections say that opening the app from the dmg installs it into Applications (or `~/Applications` without admin rights) and ejects the dmg, and that an equal or newer installed copy is never replaced.

## Decisions

- Equal installed version: open the installed copy instead of copying again; same outcome for the user, no needless overwrite.
- Unparseable installed version: do nothing, because the brief forbids replacing a newer copy and we cannot rule that out.
- An older copy is replaced where it is (either Applications folder), so the user never ends up with two copies.
- The new instance ejects the dmg, because the old instance's executable lives on the volume and blocks the detach until it exits.
- Quarantine and signature attributes are kept by `ditto`; the app does not strip them (Gatekeeper approval stays the user's choice).
- Assumption: the decision logic and its tests live in each crate separately; there is no shared crate between the rewrites today.

## Out of scope

- Windows and Linux self-install; updating an installed copy from the network.
- Asking the user before moving (the brief asks for silent success).
- Changes under `.github/`, top-level `scripts/`, `public/`, and version numbers.

## Acceptance criteria

- Unit tests cover the self-install decision: already in /Applications or ~/Applications means no action, otherwise copy to /Applications, or to ~/Applications if that is not writable, and never replace a newer installed version.
- Launching the app from the mounted dmg on macOS leaves it installed in /Applications (or ~/Applications), running from there, with the dmg ejected and no message shown.
- When the copy fails, the app shows one message and keeps running from where it was started.
- cargo test and cargo clippy pass for both the Patina and Rusty Shot crates.
- No files change under .github/, the top-level scripts/ or public/, and no version numbers change.
- Each README's macOS install steps describe the automatic move to Applications.

## Tests

- Unit tests per crate: inside `/Applications/X.app`, `/Applications/Sub/X.app` and `~/Applications/X.app` -> `Stay`; not in a bundle -> `Stay`; from `/Volumes/X/X.app` with writable `/Applications` -> `Install` to `/Applications`; not writable -> `~/Applications`; installed newer or equal -> `OpenInstalled`; installed older -> `Install` with `replace` at that path; installed unparseable -> `Stay`; version comparison cases; `--eject-volume` parsing accepts only `/Volumes/...`.
- Manual on a Mac: build the dmg (change 1), open it, double-click the app: it appears in Applications, runs, the dmg disappears. Repeat with a newer copy installed: the newer copy opens and is unchanged.
- `cargo test`, `cargo clippy --all-targets -- -D warnings` in both crates on Linux, macOS and Windows (CI).

## Risks

- Removing an old bundle is destructive: the swap must only remove it after the new copy is complete. Review this path closely.
- App Translocation hides the real source path; the volume guess by name can miss renamed volumes (then the dmg simply stays mounted).
- Must not trigger during `cargo run` or tests: only act from inside a `.app` bundle.
