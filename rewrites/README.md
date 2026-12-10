# Rewrites

Each Rust rewrite lives in its own folder here, `rewrites/<slug>/`, with the same slug as its catalogue entry in `public/catalog/apps.json`. The first one, `maccy-alternative/` (a clipboard manager, an alternative to Maccy), exists; see its README.

A rewrite starts as an accepted app request in the factory (a Spec or Program route). When it ships, its catalogue entry moves from `placeholder` or `planned` to `beta`, and its `downloads` list GitHub Releases assets.

The first one requested is `maccy-alternative` (a clipboard manager; credit: Maccy, MIT). If a rewrite reuses code or assets from the project it credits, it keeps that project's licence notice; it never uses the other app's logo.

## Build, test and release

- **CI** (`.github/workflows/ci.yml`, `scripts/ci-rust.sh`): every `rewrites/<slug>/Cargo.toml` is built, tested and linted (`cargo clippy -D warnings`) on Linux, macOS and Windows on every push and pull request. Commit `Cargo.lock`: CI uses `--locked`.
- **Release** (`.github/workflows/release.yml`): a person pushes a tag `<slug>-v<version>` (for example `maccy-alternative-v0.1.0`). The workflow creates a draft release, builds on four targets (`aarch64-apple-darwin`, `x86_64-apple-darwin`, `x86_64-pc-windows-msvc`, `x86_64-unknown-linux-gnu`), uploads the assets and publishes the release. The repository is public, so anyone can download them.
- **Each rewrite provides `rewrites/<slug>/scripts/package.sh <rust-target> <out-dir>`.** It runs under bash on every OS, reads `VERSION` from the environment, builds with `cargo build --release --locked --target <rust-target>`, and writes finished assets named `<slug>-<version>-<platform>.<ext>` into `<out-dir>`: a `.dmg` or zipped `.app` for macOS, a `.zip` with the `.exe` for Windows (optionally also a per-user `-setup.exe` installer), and a `.tar.gz` (optionally also a `.deb` or an AppImage) for Linux. It must not need network access beyond crates.io or any secret.
- Factory runs cannot change `.github/**`: CI and release workflows are changed by people only.
