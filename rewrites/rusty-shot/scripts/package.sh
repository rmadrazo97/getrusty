#!/usr/bin/env bash
# Builds and packages Rusty Shot for one Rust target.
# Usage: package.sh <rust-target> <out-dir>   (VERSION from the environment, else Cargo.toml)
# Writes <slug>-<version>-<platform>.<ext> into <out-dir> (on Linux a .tar.gz and, when dpkg-deb
# is available, a .deb). Runs under bash on macOS, Windows (Git Bash) and Linux; needs no
# network beyond crates.io and no secrets.
# On Windows it also writes <slug>-<version>-windows-x86_64-setup.exe, a per-user installer built
# from scripts/installer.iss with Inno Setup 6.3+ (iscc, or $ISCC). Without iscc it warns and
# writes only the zip.
set -euo pipefail

if [ $# -ne 2 ]; then
  echo "usage: $0 <rust-target> <out-dir>" >&2
  exit 2
fi
target="$1"
crate="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
slug="rusty-shot"
app_name="Rusty Shot"
bundle_id="app.getrusty.rusty-shot"
version="${VERSION:-$(sed -n 's/^version = "\(.*\)"$/\1/p' "$crate/Cargo.toml" | head -n1)}"

case "$target" in
  aarch64-apple-darwin) platform="macos-aarch64" ;;
  x86_64-apple-darwin) platform="macos-x86_64" ;;
  x86_64-pc-windows-msvc) platform="windows-x86_64" ;;
  x86_64-unknown-linux-gnu) platform="linux-x86_64" ;;
  *) echo "package.sh: unsupported target $target" >&2; exit 1 ;;
esac

mkdir -p "$2"
out="$(cd "$2" && pwd)"
cd "$crate"
cargo build --release --locked --target "$target"
bin_dir="${CARGO_TARGET_DIR:-$crate/target}/$target/release"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT

# Inno Setup's compiler: $ISCC if set, else iscc on PATH, else the default install folders.
find_iscc() {
  local c
  if [ -n "${ISCC:-}" ]; then
    [ -f "$ISCC" ] || command -v "$ISCC" >/dev/null 2>&1 || return 1
    echo "$ISCC"
    return 0
  fi
  for c in iscc ISCC.exe; do
    if command -v "$c" >/dev/null 2>&1; then
      command -v "$c"
      return 0
    fi
  done
  for c in "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" "/c/Program Files/Inno Setup 6/ISCC.exe"; do
    if [ -f "$c" ]; then
      echo "$c"
      return 0
    fi
  done
  return 1
}

case "$platform" in
  macos-*)
    bundle="$stage/$app_name.app"
    mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
    cp "$bin_dir/$slug" "$bundle/Contents/MacOS/$slug"
    # The icon is written by the app itself on the build machine, so build it for the host
    # (no --target).
    cargo run --release --locked -- --write-iconset "$stage/AppIcon.iconset"
    iconutil -c icns "$stage/AppIcon.iconset" -o "$bundle/Contents/Resources/AppIcon.icns"
    cat > "$bundle/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>$app_name</string>
  <key>CFBundleDisplayName</key><string>$app_name</string>
  <key>CFBundleIdentifier</key><string>$bundle_id</string>
  <key>CFBundleExecutable</key><string>$slug</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>LSUIElement</key><true/>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
    # Ad-hoc sign the finished bundle, now that Info.plist and the resources are in place, so
    # its signature covers them. Without this the linker's signature on the binary does not
    # match the bundle: a downloaded copy can show as damaged and Screen Recording access may
    # not stick. No certificate or secret is needed ("-" is the ad-hoc identity).
    codesign --force --sign - --timestamp=none "$bundle"
    codesign --verify --strict --verbose=2 "$bundle"
    asset="$out/$slug-$version-$platform.zip"
    rm -f "$asset"
    ditto -c -k --keepParent "$bundle" "$asset"
    # Check the packaged copy too: unzip it and verify the signature survived.
    check="$stage/check"
    mkdir -p "$check"
    ditto -x -k "$asset" "$check"
    codesign --verify --strict --verbose=2 "$check/$app_name.app"
    ;;
  windows-*)
    dir="$stage/$slug-$version"
    mkdir -p "$dir"
    cp "$bin_dir/$slug.exe" README.md LICENSE "$dir/"
    asset="$out/$slug-$version-$platform.zip"
    rm -f "$asset"
    if command -v 7z >/dev/null 2>&1; then
      (cd "$stage" && 7z a -tzip "$asset" "$slug-$version" >/dev/null)
    elif command -v zip >/dev/null 2>&1; then
      (cd "$stage" && zip -qr "$asset" "$slug-$version")
    else
      powershell.exe -NoProfile -Command \
        "Compress-Archive -Path '$(cygpath -w "$dir")' -DestinationPath '$(cygpath -w "$asset")'"
    fi
    echo "wrote $asset"

    # The setup installer (scripts/installer.iss), when Inno Setup's compiler is found.
    if iscc_bin="$(find_iscc)"; then
      setup_stage="$stage/setup"
      mkdir -p "$setup_stage"
      cp "$bin_dir/$slug.exe" README.md LICENSE "$setup_stage/"
      "$bin_dir/$slug.exe" --write-ico "$(cygpath -w "$setup_stage/$slug.ico")"
      setup_name="$slug-$version-$platform-setup"
      rm -f "$out/$setup_name.exe"
      echo "package.sh: building the installer with $iscc_bin"
      # Keep Git Bash from rewriting the /D options as paths.
      MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' "$iscc_bin" /Q \
        "/DAppVersion=$version" \
        "/DStageDir=$(cygpath -w "$setup_stage")" \
        "/DOutputDir=$(cygpath -w "$out")" \
        "/DOutputName=$setup_name" \
        "$(cygpath -w "$crate/scripts/installer.iss")"
      asset="$out/$setup_name.exe"
      [ -f "$asset" ] || { echo "package.sh: iscc did not write $asset" >&2; exit 1; }
    else
      echo "package.sh: warning: Inno Setup (iscc) not found; skipping the setup installer," \
        "writing only the zip" >&2
    fi
    ;;
  linux-*)
    dir="$stage/$slug-$version"
    mkdir -p "$dir"
    cp "$bin_dir/$slug" README.md LICENSE "$dir/"
    # The icon is written by the target binary, which runs on this Linux host.
    "$bin_dir/$slug" --write-iconset "$stage/icons.iconset"
    cp "$stage/icons.iconset/icon_256x256.png" "$dir/$slug.png"
    cat > "$dir/$slug.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=$app_name
Comment=Capture, mark up and send screenshots
Exec=$slug
Icon=$slug
Terminal=false
Categories=Utility;Graphics;
DESKTOP
    asset="$out/$slug-$version-$platform.tar.gz"
    tar -czf "$asset" -C "$stage" "$slug-$version"

    # The same files as a .deb for Debian, Ubuntu and their relatives, installed under /usr.
    if ! command -v dpkg-deb >/dev/null 2>&1; then
      echo "package.sh: warning: dpkg-deb not found, skipping the .deb" >&2
    else
      # Debian reads a '-' in the version as the start of a revision, so it becomes '~'.
      deb_version="${version//-/\~}"
      if [[ ! "$deb_version" =~ ^[0-9][0-9A-Za-z.+~]*$ ]]; then
        echo "package.sh: version '$version' is not usable as a Debian version" >&2
        exit 1
      fi
      root="$stage/deb"
      mkdir -p "$root/DEBIAN" "$root/usr/bin" "$root/usr/share/applications" \
        "$root/usr/share/icons/hicolor/256x256/apps" "$root/usr/share/doc/$slug"
      install -m 755 "$bin_dir/$slug" "$root/usr/bin/$slug"
      install -m 644 "$dir/$slug.desktop" "$root/usr/share/applications/$slug.desktop"
      install -m 644 "$dir/$slug.png" "$root/usr/share/icons/hicolor/256x256/apps/$slug.png"
      install -m 644 LICENSE "$root/usr/share/doc/$slug/copyright"
      cat > "$root/DEBIAN/control" <<CONTROL
Package: $slug
Version: $deb_version
Architecture: amd64
Section: utils
Priority: optional
Maintainer: Rusty contributors <noreply@getrusty.app>
Depends: libgtk-3-0, libayatana-appindicator3-1, libxdo3
Description: Rusty Shot: capture, mark up and send screenshots
 A small native screenshot tool: capture a region or the whole screen, mark it
 up, then copy it to the clipboard or save a PNG. Lives in the tray.
CONTROL
      chmod 644 "$root/DEBIAN/control"
      find "$root" -type d -exec chmod 755 {} +
      deb="$out/$slug-$version-$platform.deb"
      rm -f "$deb"
      dpkg-deb --build --root-owner-group "$root" "$deb"
      echo "wrote $deb"
    fi
    ;;
esac

echo "wrote $asset"
