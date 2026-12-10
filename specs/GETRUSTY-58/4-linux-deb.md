# Linux .deb package for Patina and Rusty Shot

## Goal

Linux users on Debian, Ubuntu and their relatives can install Patina and Rusty Shot with their package manager, getting a menu entry with the app icon, instead of copying files from a tarball by hand. The tar.gz stays for other distributions.

## Today

- The `linux-*` branch of `rewrites/patina/scripts/package.sh` writes `patina`, `patina.png` (256 px, via `--write-icon`), `patina.desktop`, `LICENSE` and `README.md` into `patina-<version>-linux-x86_64.tar.gz`.
- `rewrites/rusty-shot/scripts/package.sh` puts only the binary, `README.md` and `LICENSE` into `rusty-shot-<version>-linux-x86_64.tar.gz`; it has no desktop file or icon. Its binary can write icons with `--write-iconset <dir>` (`src/icon.rs`).
- Both READMEs describe extracting the tarball and copying files by hand.

## Change

1. **package.sh (Linux only)**, after the tar.gz is written, builds `<slug>-<version>-linux-x86_64.deb` with `dpkg-deb --build --root-owner-group` from a staging tree:
   - `/usr/bin/<slug>` (mode 755);
   - `/usr/share/applications/<slug>.desktop`: `Type=Application`, `Name=<App name>`, a one-line `Comment`, `Exec=<slug>`, `Icon=<slug>`, `Terminal=false`, `Categories=Utility;` (Rusty Shot also `Graphics;`);
   - `/usr/share/icons/hicolor/256x256/apps/<slug>.png` (Patina from `--write-icon <path> 256`, Rusty Shot from the 256 px file of `--write-iconset`);
   - `/usr/share/doc/<slug>/copyright` from `LICENSE`;
   - `DEBIAN/control`: `Package: <slug>`, `Version:` from `VERSION` (a `-` is turned into `~` so Debian does not read it as a revision), `Architecture: amd64`, `Section: utils`, `Priority: optional`, a generic project `Maintainer` (no personal data), `Depends: libgtk-3-0, libayatana-appindicator3-1, libxdo3`, and the crate description.
   - If `dpkg-deb` is missing, print `package.sh: warning: dpkg-deb not found, skipping the .deb` and finish with the tar.gz only. A failing `dpkg-deb` run is an error.
2. **Rusty Shot's tar.gz** also gains the `.desktop` file and the 256 px icon, so both tarballs match (contents otherwise unchanged).
3. **READMEs**: both Linux sections lead with `sudo apt install ./<slug>-<version>-linux-x86_64.deb` and removal with `sudo apt remove <slug>`, keeping the tar.gz steps as the alternative for other distributions.

## Decisions

- Install under `/usr` (system package convention); the `.deb` is installed with admin rights through apt.
- Missing `dpkg-deb` is a warning, matching how the Windows change treats a missing `iscc`, so packaging still works on non-Debian machines.
- `Depends` lists the runtime libraries the READMEs already name, so apt pulls them in.
- Assumption: only `x86_64` (`amd64`) is built, since it is the only Linux release target.

## Out of scope

- RPM, AppImage, Flatpak or an apt repository; signing the package.
- Changes under `.github/`, top-level `scripts/`, `public/`, and version numbers.

## Acceptance criteria

- On Linux, package.sh produces <slug>-<version>-linux-x86_64.deb that contains a .desktop file and the icon, and the tar.gz is still produced.
- The .deb installs with apt, puts the app in the desktop menu with its icon, and declares its runtime library dependencies.
- cargo test and cargo clippy pass for both the Patina and Rusty Shot crates.
- No files change under .github/, the top-level scripts/ or public/, and no version numbers change.
- Each README's Linux install steps describe the .deb.

## Tests

- `VERSION=0.2.0 bash rewrites/<slug>/scripts/package.sh x86_64-unknown-linux-gnu /tmp/out` for both crates; `dpkg-deb -c` lists `/usr/bin/<slug>`, the `.desktop` file and the icon; `dpkg-deb -I` shows the control fields; `desktop-file-validate` on the extracted `.desktop` passes; `tar -tzf` on the tar.gz still lists the binary.
- `sudo apt install ./<deb>` on Ubuntu, then the app appears in the menu; `sudo apt remove <slug>` removes it.
- With `dpkg-deb` hidden from `PATH`: warning printed, exit code 0, tar.gz written.
- `cargo test` and `cargo clippy --all-targets -- -D warnings` in both crates.

## Risks

- File ownership and modes in the `.deb` (use `--root-owner-group`, set 755 and 644 explicitly).
- Debian version rules for unusual `VERSION` values; review the conversion.
