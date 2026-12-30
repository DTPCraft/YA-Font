#!/bin/bash
# Puts YA! Font together as a Mac app: the program (one, or several joined into a universal one),
# the Info.plist with the version and build (packaging/version.sh), the icons (the .icns files and,
# with Xcode's actool, the layered icon macOS 26 makes its own looks from), a folder per language,
# and the signature. Used by build-dmg.sh (the disk image) and install-app.sh (Applications).
#
#   packaging/macos/make-bundle.sh <bundle to make> <work folder> <program> [<program>…]
#
# Signing: with APPLE_SIGNING_IDENTITY (a "Developer ID Application: …" certificate in the
# keychain) the app is signed with it; otherwise it gets an ad-hoc signature, which every Mac needs
# to open it at all. The ad-hoc signature names the app by its identifier, not by its code's hash,
# so macOS keeps the Accessibility and Automation permissions YA! Font was given when a new
# version replaces it. Make the bundle outside iCloud's folders (such as Documents): there macOS
# adds Finder information to it while it is signed, which codesign refuses.
set -euo pipefail
APP="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$APP"
BUNDLE="$1"
WORK="$2"
shift 2
. packaging/version.sh
mkdir -p "$BUNDLE/Contents/MacOS" "$BUNDLE/Contents/Resources" "$WORK"

# The program (its name is the Info.plist's CFBundleExecutable); several join into one universal
# program, each Mac running the part made for its processor.
EXE="$(/usr/libexec/PlistBuddy -c "Print CFBundleExecutable" packaging/macos/Info.plist)"
if [ "$#" -gt 1 ]; then
  lipo -create -output "$BUNDLE/Contents/MacOS/$EXE" "$@"
else
  cp "$1" "$BUNDLE/Contents/MacOS/$EXE"
fi
echo "Programa: $(lipo -archs "$BUNDLE/Contents/MacOS/$EXE")"

# Info.plist (YA! Font owns its libraries: the .yfl files, and the earlier .fcl folders shown as
# single documents, each with the library icon), with the version as people read it (1.0) and the
# build as macOS compares it (20261229.1 for A20261229-1).
cp packaging/macos/Info.plist "$BUNDLE/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $SHORT" "$BUNDLE/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $BUILD_NUMBER" "$BUNDLE/Contents/Info.plist"
cp assets/icons/yafont.icns "$BUNDLE/Contents/Resources/AppIcon.icns"
cp assets/icons/yafont.icns "$BUNDLE/Contents/Resources/yafont.icns"
cp assets/icons/yafont-library.icns "$BUNDLE/Contents/Resources/yafont-library.icns"
# The layered icon (assets/icons/YAFont.icon, as YA! Design's): from it macOS 26 makes the icon's
# dark, tinted and clear looks by itself. Compiled by Xcode 26's actool into Assets.car (an earlier
# Xcode doesn't know .icon files: GitHub's macOS 15 Macs have one as their default and Xcode 26
# beside it, so that one is tried too); older systems, and a Mac without Xcode 26, use
# AppIcon.icns above.
ACT="$WORK/actool"
mkdir -p "$ACT"
LAYERED=0
for DEV in "" /Applications/Xcode_26*.app/Contents/Developer /Applications/Xcode-26*.app/Contents/Developer; do
  if [ -n "$DEV" ]; then
    [ -d "$DEV" ] || continue
    export DEVELOPER_DIR="$DEV"
  fi
  if xcrun --find actool >/dev/null 2>&1 && xcrun actool --compile "$ACT" --platform macosx --minimum-deployment-target 10.15 --app-icon YAFont \
      --output-partial-info-plist "$ACT/partial.plist" assets/icons/YAFont.icon >"$ACT/actool.log" 2>&1 && [ -f "$ACT/Assets.car" ]; then
    LAYERED=1
  fi
  unset DEVELOPER_DIR
  [ "$LAYERED" = 1 ] && break
done
if [ "$LAYERED" = 1 ]; then
  cp "$ACT/Assets.car" "$BUNDLE/Contents/Resources/Assets.car"
  # The system reads the layered icon by its name in Assets.car.
  /usr/libexec/PlistBuddy -c "Set :CFBundleIconName YAFont" "$BUNDLE/Contents/Info.plist"
  echo "Icono por capas: claro, oscuro, tintado y transparente (macOS 26)."
else
  echo "Ningún actool pudo compilar el icono por capas; queda el .icns ($(tail -n 1 "$ACT/actool.log" 2>/dev/null))."
fi
plutil -lint "$BUNDLE/Contents/Info.plist" >/dev/null
# One .lproj folder for each language YA! Font speaks (CFBundleLocalizations): macOS gives its own
# panels (Print, Open, Save, fonts, colours) in the system's language only when the app says it has
# that language.
for L in $(/usr/libexec/PlistBuddy -c "Print CFBundleLocalizations" "$BUNDLE/Contents/Info.plist" | sed -e '1d' -e '$d' | tr -d ' '); do
  mkdir -p "$BUNDLE/Contents/Resources/$L.lproj"
  printf '"CFBundleDisplayName" = "YA! Font";\n"CFBundleName" = "YA! Font";\n' > "$BUNDLE/Contents/Resources/$L.lproj/InfoPlist.strings"
done
xattr -cr "$BUNDLE"

ID="$(/usr/libexec/PlistBuddy -c "Print CFBundleIdentifier" "$BUNDLE/Contents/Info.plist")"
if [ -n "${APPLE_SIGNING_IDENTITY:-}" ]; then
  codesign --force --options runtime --timestamp --sign "$APPLE_SIGNING_IDENTITY" "$BUNDLE"
  echo "Firmada con: $APPLE_SIGNING_IDENTITY"
else
  codesign --force --sign - -i "$ID" -r="designated => identifier \"$ID\"" "$BUNDLE"
  echo "Firma local (ad hoc): macOS preguntará una vez antes de abrirla."
fi
codesign --verify --strict "$BUNDLE"
echo "App: YA! Font $SHORT (Build $BUILD)"
