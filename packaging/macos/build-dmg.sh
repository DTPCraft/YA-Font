#!/bin/bash
# YA! Font for the Mac: builds it for Apple Silicon and for Intel, joins both into one universal
# app (each Mac runs the half made for its processor by itself) and puts it in a disk image with a
# shortcut to Applications: target/dist/YA-Font-<version>-<build>-macOS.dmg, for example
# YA-Font-1.0-A20261229-1-macOS.dmg (and the app itself in target/dist/macos/YA! Font.app, to open
# it without installing). The version and build come from Cargo.toml and BUILD.txt
# (packaging/version.sh), as in YA! Font's About window.
#
#   packaging/macos/build-dmg.sh             builds both versions first
#   packaging/macos/build-dmg.sh --no-build  uses the ones already built
#
# The app is put together and signed by make-bundle.sh (see there for signing; macOS asks once
# before opening an app with an ad-hoc signature: README.md, «Instaladores»).
set -euo pipefail
APP="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$APP"
. packaging/version.sh
ARM=target/aarch64-apple-darwin/release/YAFont
INTEL=target/x86_64-apple-darwin/release/YAFont
# macOS 12 Monterey (2021) or newer, Intel and Apple Silicon (Info.plist: LSMinimumSystemVersion).
export MACOSX_DEPLOYMENT_TARGET=12.0

if [ "${1:-}" != "--no-build" ]; then
  for t in aarch64-apple-darwin x86_64-apple-darwin; do
    rustup target add "$t" >/dev/null 2>&1 || true
    cargo build --release --target "$t"
  done
fi
for b in "$ARM" "$INTEL"; do
  [ -x "$b" ] || { echo "Falta $b: compílalo primero (sin --no-build)." >&2; exit 1; }
done

WORK="$APP/target/dist/macos"
rm -rf "$WORK"
mkdir -p "$WORK"
# The app is put together and signed in a temporary folder: in a folder iCloud keeps (such as
# Documents) macOS adds Finder information to it while it is signed, which codesign refuses.
STAGE="$(mktemp -d "${TMPDIR:-/tmp}/yafont-dmg.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT
BUNDLE="$STAGE/YA! Font.app"
bash packaging/macos/make-bundle.sh "$BUNDLE" "$WORK" "$ARM" "$INTEL"

# The disk image: the app and a shortcut to Applications, to drag it there.
DMG_STAGE="$STAGE/dmg"
mkdir -p "$DMG_STAGE"
ditto "$BUNDLE" "$DMG_STAGE/YA! Font.app"
ln -s /Applications "$DMG_STAGE/Aplicaciones"
DMG="$APP/target/dist/YA-Font-$TAG-macOS.dmg"
rm -f "$DMG"
made=0
# hdiutil sometimes answers «Resource busy» for a moment (it happens on GitHub's Macs): retry.
for attempt in 1 2 3; do
  if hdiutil create -volname "YA! Font $SHORT" -srcfolder "$DMG_STAGE" -fs HFS+ -format UDZO -ov "$DMG" >/dev/null 2>"$WORK/hdiutil.log"; then
    made=1
    break
  fi
  sleep 3
done
if [ "$made" = 0 ]; then
  # Where disk images can't be attached (some sandboxes answer «Device not configured»): the file
  # system is written straight into an image, which is then compressed.
  echo "hdiutil create no pudo ($(tail -n 1 "$WORK/hdiutil.log")); se crea con makehybrid."
  hdiutil makehybrid -hfs -hfs-volume-name "YA! Font $SHORT" -default-volume-name "YA! Font $SHORT" -o "$STAGE/raw.dmg" "$DMG_STAGE" >/dev/null
  hdiutil convert "$STAGE/raw.dmg" -format UDZO -o "$DMG" >/dev/null
fi
# The app beside the image too (check-dmg.sh falls back to it where images can't be opened).
ditto "$DMG_STAGE" "$WORK/dmg"
ditto "$BUNDLE" "$WORK/YA! Font.app"
echo "Listo: $DMG ($(du -h "$DMG" | cut -f1))"
