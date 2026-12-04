#!/usr/bin/env bash
# Build, test and lint every Rust rewrite (rewrites/<slug>/Cargo.toml). Run by ci.yml on Linux,
# macOS and Windows (bash). Exits 0 when no rewrite exists yet.
set -euo pipefail
shopt -s nullglob
manifests=(rewrites/*/Cargo.toml)
if [ ${#manifests[@]} -eq 0 ]; then echo "no rewrite yet"; exit 0; fi
rustup toolchain install stable --profile minimal --component clippy
for m in "${manifests[@]}"; do
  echo "::group::$m"
  cargo build --locked --manifest-path "$m"
  cargo test --locked --manifest-path "$m"
  cargo clippy --locked --manifest-path "$m" --all-targets -- -D warnings
  echo "::endgroup::"
done
