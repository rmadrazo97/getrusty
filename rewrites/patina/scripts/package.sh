#!/usr/bin/env bash
# Package Patina for one target (contract: rewrites/README.md).
#
#   VERSION=0.2.0 bash scripts/package.sh <rust-target> <out-dir>
#
# Builds `cargo build --release --locked --target <rust-target>` and writes into <out-dir>:
#   x86_64-unknown-linux-gnu  patina-<version>-linux-x86_64.tar.gz and .deb
#   aarch64-apple-darwin      patina-<version>-macos-arm64.dmg and .zip    (disk image, zipped .app)
#   x86_64-apple-darwin       patina-<version>-macos-x86_64.dmg and .zip   (disk image, zipped .app)
#   x86_64-pc-windows-msvc    patina-<version>-windows-x86_64.zip (.exe)
#
# Uses bash, coreutils and tar; on Linux dpkg-deb for the .deb (skipped with a warning when
# missing); on macOS codesign, ditto, iconutil, hdiutil, tiffutil and osascript (Finder layout
# of the dmg window; a plain dmg is built if it fails); on Windows 7z or
# PowerShell. No network access beyond crates.io, no secrets. Files are staged under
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

# ---- macOS disk image -------------------------------------------------------------------
# make_dmg <signed.app> <dmg-path> <work-dir> <background-writer...>
# Writes a compressed, ad-hoc signed dmg holding the app and an Applications link. When the
# Finder layout works the window is branded: dark rust background (rendered by the app from
# assets/dmg-background.svg via `<background-writer> --write-dmg-background <png> <scale>`),
# the app on the glow and Applications in the lower right. If the Finder script fails or times
# out (it can wait forever for Automation permission on a build machine) the dmg is plain.
DMG_MOUNTS=()
dmg_detach() { # <mount-point>: detach, retrying while Finder still holds the volume
  local i
  for i in 1 2 3 4 5; do
    hdiutil detach "$1" -quiet && return 0
    sleep "$i"
  done
  hdiutil detach "$1" -force -quiet
}
dmg_cleanup() {
  local m
  for m in "${DMG_MOUNTS[@]+"${DMG_MOUNTS[@]}"}"; do
    [ -d "$m" ] && mount | grep -qF " on $m " && hdiutil detach "$m" -force -quiet || true
  done
}
dmg_attach() { # <image> <mount-point> <extra hdiutil options...>
  local image="$1" mnt="$2"
  shift 2
  mkdir -p "$mnt"
  hdiutil attach "$image" -nobrowse -noautoopen -mountpoint "$mnt" "$@" > /dev/null || return 1
  DMG_MOUNTS+=("$mnt")
}
run_with_timeout() { # <seconds> <command...>: exit status of the command, 124 on timeout
  local secs="$1" waited=0 pid
  shift
  "$@" &
  pid=$!
  while kill -0 "$pid" 2> /dev/null; do
    if [ "$waited" -ge "$secs" ]; then
      kill "$pid" 2> /dev/null || true
      wait "$pid" 2> /dev/null || true
      return 124
    fi
    sleep 1
    waited=$((waited + 1))
  done
  wait "$pid"
}
dmg_layout() { # <mount-point> <app file name> <background file name>
  osascript - "$1" "$2" "$3" <<'APPLESCRIPT'
on run argv
  set mountPath to item 1 of argv
  set appFile to item 2 of argv
  set backgroundFile to item 3 of argv
  tell application "Finder"
    set theFolder to (POSIX file mountPath) as alias
    open theFolder
    set theWindow to container window of theFolder
    set current view of theWindow to icon view
    set toolbar visible of theWindow to false
    set statusbar visible of theWindow to false
    -- 640 x 400 of content below the title bar.
    set bounds of theWindow to {200, 120, 840, 548}
    set viewOptions to icon view options of theWindow
    set arrangement of viewOptions to not arranged
    set icon size of viewOptions to 128
    set text size of viewOptions to 13
    set background picture of viewOptions to file (".background:" & backgroundFile) of theFolder
    -- The app on the glow, Applications out of the way in the lower right.
    set position of item appFile of theFolder to {320, 160}
    set position of item "Applications" of theFolder to {560, 300}
    close theWindow
    open theFolder
    update theFolder without registering applications
    delay 2
    close container window of theFolder
  end tell
end run
APPLESCRIPT
}
make_dmg() {
  local app="$1" dmg="$2" work="$3"
  shift 3
  local app_file vol src plain rw mnt check size bg
  app_file="$(basename "$app")"
  vol="${app_file%.app}"
  src="$work/src"
  plain="$work/plain"
  rw="$work/rw.dmg"
  mnt="$work/mnt"
  check="$work/check"
  rm -rf "$work" "$dmg"
  mkdir -p "$src/.background" "$plain"

  ditto "$app" "$src/$app_file"
  ln -s /Applications "$src/Applications"
  ditto "$app" "$plain/$app_file"
  ln -s /Applications "$plain/Applications"

  "$@" --write-dmg-background "$src/.background/background.png" 1 \
    || die "cannot write the dmg background"
  "$@" --write-dmg-background "$src/.background/background@2x.png" 2 \
    || die "cannot write the 2x dmg background"
  bg=background.png
  if tiffutil -cathidpicheck "$src/.background/background.png" \
    "$src/.background/background@2x.png" -out "$src/.background/background.tiff" \
    > /dev/null 2>&1; then
    bg=background.tiff
  fi

  # Room for the app plus Finder's .DS_Store.
  size=$(($(du -sm "$src" | cut -f1) + 20))
  hdiutil create -quiet -srcfolder "$src" -volname "$vol" -fs HFS+ -format UDRW \
    -size "${size}m" -ov "$rw" || die "cannot create $rw"
  dmg_attach "$rw" "$mnt" -readwrite || die "cannot attach $rw"
  if run_with_timeout 60 dmg_layout "$mnt" "$app_file" "$bg"; then
    chmod -Rf go-w "$mnt" || true
    sync
    dmg_detach "$mnt" || die "cannot detach $mnt"
  else
    echo "package.sh: Finder layout failed, building a plain dmg" >&2
    dmg_detach "$mnt" || die "cannot detach $mnt"
    rm -rf "$rw"
    size=$(($(du -sm "$plain" | cut -f1) + 20))
    hdiutil create -quiet -srcfolder "$plain" -volname "$vol" -fs HFS+ -format UDRW \
      -size "${size}m" -ov "$rw" || die "cannot create $rw"
    sync
  fi

  hdiutil convert "$rw" -quiet -format UDZO -imagekey zlib-level=9 -o "$dmg" \
    || die "cannot convert $rw"
  codesign --force --sign - --timestamp=none "$dmg" || die "cannot sign $dmg"
  hdiutil verify "$dmg" || die "hdiutil verify failed for $dmg"

  # The copy a user opens must hold a verified app and the Applications link.
  dmg_attach "$dmg" "$check" -readonly || die "cannot attach $dmg"
  local ok=1
  codesign --verify --deep --strict --verbose=2 "$check/$app_file" || ok=0
  if [ ! -L "$check/Applications" ] || [ "$(readlink "$check/Applications")" != /Applications ]; then
    echo "package.sh: the dmg has no Applications link" >&2
    ok=0
  fi
  dmg_detach "$check" || die "cannot detach $check"
  [ "$ok" = 1 ] || die "the app in $dmg does not verify"
  rm -rf "$work"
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

    trap dmg_cleanup EXIT
    DMG="$OUT/$NAME.dmg"
    make_dmg "$APP" "$DMG" "$STAGE/dmg" "$ICON_BIN"
    echo "package.sh: wrote $DMG"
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
