#!/usr/bin/env bash
# Build, test and lint every Rust rewrite (rewrites/<slug>/Cargo.toml). Run by ci.yml on Linux,
# macOS and Windows (bash). Exits 0 when no rewrite exists yet.
#
# Cargo runs inside each rewrite's folder, so a rewrite's rust-toolchain.toml (a pinned
# compiler and clippy) applies; a rewrite without one uses stable.
set -euo pipefail
shopt -s nullglob
manifests=(rewrites/*/Cargo.toml)
if [ ${#manifests[@]} -eq 0 ]; then echo "no rewrite yet"; exit 0; fi
for m in "${manifests[@]}"; do
  dir="$(dirname "$m")"
  echo "::group::$m"
  (
    cd "$dir"
    if [ -f rust-toolchain.toml ] || [ -f rust-toolchain ]; then
      # Installs the toolchain, components and targets the file names.
      # (`rustup toolchain install` with no name needs rustup 1.28; older rustup installs on `show`.)
      rustup toolchain install || rustup show
    else
      rustup toolchain install stable --profile minimal --component clippy
    fi
    rustc --version
    cargo clippy --version
    cargo build --locked
    cargo test --locked
    cargo clippy --locked --all-targets -- -D warnings
  )
  echo "::endgroup::"
done
