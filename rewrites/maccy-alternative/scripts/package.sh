#!/usr/bin/env bash
# Package Maccy alternative for one target (contract: rewrites/README.md).
#
#   VERSION=0.1.0 bash scripts/package.sh <rust-target> <out-dir>
#
# Builds `cargo build --release --locked --target <rust-target>` and writes into <out-dir>:
#   x86_64-unknown-linux-gnu  maccy-alternative-<version>-linux-x86_64.tar.gz
#   aarch64-apple-darwin      maccy-alternative-<version>-macos-arm64.zip    (zipped .app)
#   x86_64-apple-darwin       maccy-alternative-<version>-macos-x86_64.zip   (zipped .app)
#   x86_64-pc-windows-msvc    maccy-alternative-<version>-windows-x86_64.zip (.exe)
#
# Uses bash, coreutils and tar; on macOS codesign, ditto and iconutil; on Windows 7z or
# PowerShell. No network access beyond crates.io, no secrets. Files are staged under
# target/package/ only.
set -euo pipefail

SLUG=maccy-alternative
APP_NAME="Maccy alternative"
BUNDLE_ID=app.getrusty.maccy-alternative

die() {
  echo "package.sh: $*" >&2
  exit 1
}

[ $# -eq 2 ] || die "usage: VERSION=<version> package.sh <rust-target> <out-dir>"
TARGET="$1"
OUT_ARG="$2"
[ -n "$TARGET" ] || die "the rust target is empty"
[ -n "$OUT_ARG" ] || die "the out dir is empty"
[ -n "${VERSION:-}" ] || die "VERSION is not set (for example VERSION=0.1.0)"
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
    ;;
esac

[ -f "$ASSET" ] || die "did not write $ASSET"
echo "package.sh: wrote $ASSET"
