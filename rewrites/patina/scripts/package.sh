#!/usr/bin/env bash
# Package Patina for one target (contract: rewrites/README.md).
#
#   VERSION=0.2.0 bash scripts/package.sh <rust-target> <out-dir>
#
# Builds `cargo build --release --locked --target <rust-target>` and writes into <out-dir>:
#   x86_64-unknown-linux-gnu  patina-<version>-linux-x86_64.tar.gz and .deb
#   aarch64-apple-darwin      patina-<version>-macos-arm64.zip    (zipped .app)
#   x86_64-apple-darwin       patina-<version>-macos-x86_64.zip   (zipped .app)
#   x86_64-pc-windows-msvc    patina-<version>-windows-x86_64.zip (.exe)
#                             patina-<version>-windows-x86_64-setup.exe (per-user installer)
#
# Uses bash, coreutils and tar; on Linux dpkg-deb for the .deb (skipped with a warning when
# missing); on macOS codesign, ditto and iconutil; on Windows 7z or PowerShell, and
# Inno Setup 6.3+ (iscc, or $ISCC) for the installer: without it the script warns and writes
# only the zip. No network access beyond crates.io, no secrets. Files are staged under
# target/package/ only.
set -euo pipefail

SLUG=patina
APP_NAME="Patina"
BUNDLE_ID=app.getrusty.patina

die() {
  echo "package.sh: $*" >&2
  exit 1
}

[ $# -eq 2 ] || die "usage: VERSION=<version> package.sh <rust-target> <out-dir>"
TARGET="$1"
OUT_ARG="$2"
[ -n "$TARGET" ] || die "the rust target is empty"
[ -n "$OUT_ARG" ] || die "the out dir is empty"
[ -n "${VERSION:-}" ] || die "VERSION is not set (for example VERSION=0.2.0)"
[[ "$VERSION" =~ ^[0-9A-Za-z.+-]+$ ]] || die "VERSION has unexpected characters: $VERSION"

case "$TARGET" in
  aarch64-apple-darwin) PLATFORM=macos-arm64 ;;
  x86_64-apple-darwin) PLATFORM=macos-x86_64 ;;
  x86_64-pc-windows-msvc) PLATFORM=windows-x86_64 ;;
  x86_64-unknown-linux-gnu) PLATFORM=linux-x86_64 ;;
  *) die "unsupported target '$TARGET' (aarch64-apple-darwin, x86_64-apple-darwin, x86_64-pc-windows-msvc, x86_64-unknown-linux-gnu)" ;;
esac

mkdir -p "$OUT_ARG"
OUT="$(cd "$OUT_ARG" && pwd)"
CRATE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$CRATE_DIR"

TARGET_DIR="${CARGO_TARGET_DIR:-$CRATE_DIR/target}"
NAME="$SLUG-$VERSION-$PLATFORM"
STAGE="$TARGET_DIR/package/$NAME"
rm -rf "$STAGE"
mkdir -p "$STAGE"

echo "package.sh: building $TARGET"
cargo build --release --locked --target "$TARGET"

EXE=""
case "$TARGET" in *windows*) EXE=.exe ;; esac
BIN="$TARGET_DIR/$TARGET/release/$SLUG$EXE"
[ -f "$BIN" ] || die "build did not produce $BIN"

# The program that writes icon PNGs: the target binary when it runs on this host, otherwise
# (macOS cross-architecture) a host build.
ICON_BIN="$BIN"
if [[ "$TARGET" == *apple-darwin ]]; then
  host_arch="$(uname -m)"
  case "$host_arch" in arm64) host_arch=aarch64 ;; esac
  if [[ "$TARGET" != "$host_arch"-* ]]; then
    echo "package.sh: building a host binary for the icon"
    cargo build --release --locked
    ICON_BIN="$TARGET_DIR/release/$SLUG"
  fi
fi

write_icon() { # <path.png> <size>
  "$ICON_BIN" --write-icon "$1" "$2"
}

# Inno Setup's compiler: $ISCC if set, else iscc on PATH, else the default install folders.
find_iscc() {
  local c
  if [ -n "${ISCC:-}" ]; then
    [ -f "$ISCC" ] || command -v "$ISCC" > /dev/null 2>&1 || return 1
    echo "$ISCC"
    return 0
  fi
  for c in iscc ISCC.exe; do
    if command -v "$c" > /dev/null 2>&1; then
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

case "$PLATFORM" in
  linux-*)
    DIR="$STAGE/$NAME"
    mkdir -p "$DIR"
    cp "$BIN" "$DIR/$SLUG"
    chmod 755 "$DIR/$SLUG"
    write_icon "$DIR/$SLUG.png" 256
    cat > "$DIR/$SLUG.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=$APP_NAME
Comment=Clipboard manager
Exec=$SLUG
Icon=$SLUG
Terminal=false
Categories=Utility;
EOF
    cp LICENSE README.md "$DIR/"
    ASSET="$OUT/$NAME.tar.gz"
    rm -f "$ASSET"
    tar -C "$STAGE" -czf "$ASSET" "$NAME"

    # The same files as a .deb for Debian, Ubuntu and their relatives, installed under /usr.
    if ! command -v dpkg-deb > /dev/null 2>&1; then
      echo "package.sh: warning: dpkg-deb not found, skipping the .deb" >&2
    else
      # Debian reads a '-' in the version as the start of a revision, so it becomes '~'.
      DEB_VERSION="${VERSION//-/\~}"
      [[ "$DEB_VERSION" =~ ^[0-9] ]] || die "VERSION must start with a digit for the .deb: $VERSION"
      ROOT="$STAGE/deb"
      mkdir -p "$ROOT/DEBIAN" "$ROOT/usr/bin" "$ROOT/usr/share/applications" \
        "$ROOT/usr/share/icons/hicolor/256x256/apps" "$ROOT/usr/share/doc/$SLUG"
      install -m 755 "$BIN" "$ROOT/usr/bin/$SLUG"
      install -m 644 "$DIR/$SLUG.desktop" "$ROOT/usr/share/applications/$SLUG.desktop"
      install -m 644 "$DIR/$SLUG.png" "$ROOT/usr/share/icons/hicolor/256x256/apps/$SLUG.png"
      install -m 644 LICENSE "$ROOT/usr/share/doc/$SLUG/copyright"
      cat > "$ROOT/DEBIAN/control" <<EOF
Package: $SLUG
Version: $DEB_VERSION
Architecture: amd64
Section: utils
Priority: optional
Maintainer: Rusty contributors <noreply@getrusty.app>
Depends: libgtk-3-0, libayatana-appindicator3-1, libxdo3
Description: Patina: a small clipboard manager for macOS, Windows and Linux
 Patina keeps a local history of the text you copy and opens a searchable
 popup with a global hotkey. History stays on your machine.
EOF
      chmod 644 "$ROOT/DEBIAN/control"
      find "$ROOT" -type d -exec chmod 755 {} +
      DEB="$OUT/$NAME.deb"
      rm -f "$DEB"
      dpkg-deb --build --root-owner-group "$ROOT" "$DEB" || die "dpkg-deb failed for $DEB"
      echo "package.sh: wrote $DEB"
    fi
    ;;

  macos-*)
    APP="$STAGE/$APP_NAME.app"
    mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
    cp "$BIN" "$APP/Contents/MacOS/$SLUG"
    chmod 755 "$APP/Contents/MacOS/$SLUG"

    ICONSET="$STAGE/AppIcon.iconset"
    mkdir -p "$ICONSET"
    for size in 16 32 128 256 512; do
      write_icon "$ICONSET/icon_${size}x${size}.png" "$size"
      write_icon "$ICONSET/icon_${size}x${size}@2x.png" "$((size * 2))"
    done
    iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/AppIcon.icns"

    cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key>
  <string>$APP_NAME</string>
  <key>CFBundleDisplayName</key>
  <string>$APP_NAME</string>
  <key>CFBundleIdentifier</key>
  <string>$BUNDLE_ID</string>
  <key>CFBundleExecutable</key>
  <string>$SLUG</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>$VERSION</string>
  <key>CFBundleVersion</key>
  <string>$VERSION</string>
  <key>LSMinimumSystemVersion</key>
  <string>11.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>LSUIElement</key>
  <true/>
</dict>
</plist>
EOF
    cp LICENSE README.md "$APP/Contents/Resources/"
    # Ad-hoc sign the whole bundle now that Info.plist and every resource are in place, and stop
    # if it does not verify (a bundle that fails shows as damaged once downloaded). Extended
    # attributes can break the seal, so they are cleared first.
    xattr -cr "$APP"
    codesign --force --deep --sign - --timestamp=none "$APP" || die "cannot sign $APP"
    codesign --verify --deep --strict --verbose=2 "$APP" || die "signature verification failed for $APP"
    ASSET="$OUT/$NAME.zip"
    rm -f "$ASSET"
    ditto -c -k --keepParent "$APP" "$ASSET"
    # The copy a user downloads must verify too.
    CHECK="$STAGE/verify"
    rm -rf "$CHECK"
    mkdir -p "$CHECK"
    ditto -x -k "$ASSET" "$CHECK"
    codesign --verify --deep --strict --verbose=2 "$CHECK/$APP_NAME.app" \
      || die "signature verification failed for the zipped $APP_NAME.app"
    rm -rf "$CHECK"
    ;;

  windows-*)
    cp "$BIN" "$STAGE/$SLUG.exe"
    cp LICENSE README.md "$STAGE/"
    ASSET="$OUT/$NAME.zip"
    rm -f "$ASSET"
    to_win() { if command -v cygpath > /dev/null 2>&1; then cygpath -w "$1"; else echo "$1"; fi; }
    if command -v 7z > /dev/null 2>&1; then
      (cd "$STAGE" && 7z a -tzip "$(to_win "$ASSET")" "$SLUG.exe" LICENSE README.md > /dev/null)
    else
      powershell.exe -NoProfile -NonInteractive -Command \
        "Compress-Archive -Path '$(to_win "$STAGE")\\*' -DestinationPath '$(to_win "$ASSET")' -Force"
    fi

    # The setup installer (scripts/installer.iss), when Inno Setup's compiler is found.
    if ISCC_BIN="$(find_iscc)"; then
      SETUP_STAGE="$STAGE-setup"
      rm -rf "$SETUP_STAGE"
      mkdir -p "$SETUP_STAGE"
      cp "$BIN" "$SETUP_STAGE/$SLUG.exe"
      cp LICENSE README.md "$SETUP_STAGE/"
      "$BIN" --write-ico "$(to_win "$SETUP_STAGE/$SLUG.ico")" || die "cannot write $SLUG.ico"
      SETUP="$OUT/$NAME-setup.exe"
      rm -f "$SETUP"
      echo "package.sh: building the installer with $ISCC_BIN"
      # Keep Git Bash from rewriting the /D options as paths.
      MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' "$ISCC_BIN" /Q \
        "/DAppVersion=$VERSION" \
        "/DStageDir=$(to_win "$SETUP_STAGE")" \
        "/DOutputDir=$(to_win "$OUT")" \
        "/DOutputName=$NAME-setup" \
        "$(to_win "$CRATE_DIR/scripts/installer.iss")" || die "iscc failed"
      [ -f "$SETUP" ] || die "did not write $SETUP"
      echo "package.sh: wrote $SETUP"
    else
      echo "package.sh: warning: Inno Setup (iscc) not found; skipping the setup installer," \
        "writing only the zip" >&2
    fi
    ;;
esac

[ -f "$ASSET" ] || die "did not write $ASSET"
echo "package.sh: wrote $ASSET"
