#!/usr/bin/env bash
# Builds and packages Rusty Shot for one Rust target.
# Usage: package.sh <rust-target> <out-dir>   (VERSION from the environment, else Cargo.toml)
# Writes <slug>-<version>-<platform>.<ext> into <out-dir>: for macOS a .dmg and a zipped .app (the
# dmg's Finder layout uses osascript; a plain dmg is built if that fails), on Linux a .tar.gz and,
# when dpkg-deb is available, a .deb. Runs under bash on macOS, Windows (Git Bash) and Linux;
# needs no network beyond crates.io and no secrets.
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
die() {
  echo "package.sh: $*" >&2
  exit 1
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
trap 'dmg_cleanup; rm -rf "$stage"' EXIT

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
    dmg="$out/$slug-$version-$platform.dmg"
    make_dmg "$bundle" "$dmg" "$stage/dmg" cargo run --release --locked --quiet --
    echo "wrote $dmg"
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
