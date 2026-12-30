#!/bin/bash
# YA! Font installed on this Mac (asked for on 2026-12-29: every round of work ends with YA! Font
# in Applications, in place of the one there): the build moves on (packaging/next-build.sh), YA!
# Font is built for this Mac's processor, put together as the app (make-bundle.sh, as for the disk
# image) and copied over /Applications/YA! Font.app. A YA! Font open from there is asked to quit
# first (a program can't be replaced while it runs).
#
#   packaging/macos/install-app.sh          the next build, built and installed
#   packaging/macos/install-app.sh --same   the build BUILD.txt names now (to install it again)
set -euo pipefail
APP="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$APP"
[ "${1:-}" = "--same" ] || bash packaging/next-build.sh
. packaging/version.sh
export MACOSX_DEPLOYMENT_TARGET=12.0
cargo build --release
DEST="/Applications/YA! Font.app"

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/yafont-install.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT
bash packaging/macos/make-bundle.sh "$STAGE/YA! Font.app" "$STAGE/work" target/release/YAFont

# The YA! Font running from Applications quits first.
if pgrep -f "$DEST/Contents/MacOS/" >/dev/null 2>&1; then
  osascript -e 'tell application id "app.yafont" to quit' >/dev/null 2>&1 || true
  for _ in $(seq 1 20); do
    pgrep -f "$DEST/Contents/MacOS/" >/dev/null 2>&1 || break
    sleep 0.5
  done
fi
# Copied over the app there: every file of the new one replaces the old one's (the app keeps the
# same files from one build to the next, so nothing of the old one stays; the signature check
# below would say so).
ditto "$STAGE/YA! Font.app" "$DEST"
codesign --verify --strict "$DEST"
# The Finder and the Dock learn of the new icons and document types.
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$DEST" >/dev/null 2>&1 || true
touch "$DEST"
echo "Instalada: $DEST — $("$DEST/Contents/MacOS/$(/usr/libexec/PlistBuddy -c 'Print CFBundleExecutable' "$DEST/Contents/Info.plist")" --version)"
