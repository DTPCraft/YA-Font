#!/bin/sh
# YA! Font for iPad and iPhone (ARM64, iPadOS 15 or later), from a Mac: the app package
# target/dist/YA-Font-<version>-iPadOS.ipa (and YA-Font-Fonts.mobileconfig, the font profile).
#
#   packaging/ipados/build-ipa.sh             builds it first
#   packaging/ipados/build-ipa.sh --no-build  uses the program already built
#
# It carries an ad-hoc signature: AltStore, Sideloadly or TrollStore install it on an iPad, and
# Xcode or Apple Configurator (Devices › install app) with an Apple account; the App Store needs
# Apple's developer account.
set -e
APP="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$APP"
export PATH="$HOME/.cargo/bin:$PATH"
command -v cargo >/dev/null 2>&1 || { echo "No encuentro Rust (cargo). Instálalo desde https://rustup.rs"; exit 1; }
# The version and build (Cargo.toml and BUILD.txt), as YA! Font's About window shows them.
. packaging/version.sh
BIN=ipados/target/aarch64-apple-ios/release/YAFont

if [ "${1:-}" != "--no-build" ]; then
  rustup target add aarch64-apple-ios >/dev/null 2>&1 || true
  (cd ipados && cargo build --release --target aarch64-apple-ios)
fi
[ -f "$BIN" ] || { echo "Falta $BIN: compílalo primero (sin --no-build)."; exit 1; }

STAGE="$(mktemp -d "${TMPDIR:-/tmp}/yafont-ipa.XXXXXX")"
trap 'rm -rf "$STAGE"' EXIT
BUNDLE="$STAGE/Payload/YA! Font.app"
mkdir -p "$BUNDLE"
cp "$BIN" "$BUNDLE/YAFont"
chmod 755 "$BUNDLE/YAFont"
cp packaging/ipados/Info.plist "$BUNDLE/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $SHORT" "$BUNDLE/Info.plist" 2>/dev/null || true
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $BUILD_NUMBER" "$BUNDLE/Info.plist" 2>/dev/null || true
plutil -lint "$BUNDLE/Info.plist" >/dev/null
printf "APPL????" > "$BUNDLE/PkgInfo"
for L in en es fr de it pt nl sv da nb fi pl cs tr ro hu el ru uk id vi zh-Hans zh-Hant ja ko; do
  mkdir -p "$BUNDLE/$L.lproj"
  printf '"CFBundleDisplayName" = "YA! Font";\n"CFBundleName" = "YA! Font";\n' > "$BUNDLE/$L.lproj/InfoPlist.strings"
done
# The app's icon at the sizes its Info.plist names (iPhone 60 pt, iPad 76 and 83.5 pt, at 2x),
# scaled by macOS from YA! Font's iPhone and iPad icon: the plate filling the whole square (iOS
# rounds the corners itself and would show transparent corners black).
for spec in "120 AppIcon60x60@2x.png" "152 AppIcon76x76@2x~ipad.png" "167 AppIcon83.5x83.5@2x~ipad.png"; do
  set -- $spec
  sips -z "$1" "$1" assets/icons/png/yafont-ios-1024.png --out "$BUNDLE/$2" >/dev/null
done
# The library icon (.yfl files in Files), at the sizes iOS shows documents.
for spec in "64 LibraryIcon@2x.png" "96 LibraryIcon@3x.png" "640 LibraryIcon-320@2x.png"; do
  set -- $spec
  sips -z "$1" "$1" assets/icons/png/yafont-library-1024.png --out "$BUNDLE/$2" >/dev/null
done
# The layered icon (assets/icons/YAFont.icon): iOS and iPadOS 26 make its dark, tinted and clear
# looks from it, as macOS does. Compiled by Xcode 26's actool into Assets.car (the default Xcode,
# else an Xcode 26 beside it, as on GitHub's macOS 15 Macs); without one, the PNGs above.
ACT="$STAGE/actool"
mkdir -p "$ACT"
LAYERED=0
for DEV in "" /Applications/Xcode_26*.app/Contents/Developer /Applications/Xcode-26*.app/Contents/Developer; do
  if [ -n "$DEV" ]; then
    [ -d "$DEV" ] || continue
    DEVELOPER_DIR="$DEV"
    export DEVELOPER_DIR
  fi
  if xcrun --find actool >/dev/null 2>&1 && xcrun actool --compile "$ACT" --platform iphoneos --minimum-deployment-target 15.0 --app-icon YAFont \
      --target-device iphone --target-device ipad --output-partial-info-plist "$ACT/partial.plist" assets/icons/YAFont.icon >"$ACT/actool.log" 2>&1 && [ -f "$ACT/Assets.car" ]; then
    LAYERED=1
  fi
  unset DEVELOPER_DIR
  [ "$LAYERED" = 1 ] && break
done
if [ "$LAYERED" = 1 ]; then
  cp "$ACT/Assets.car" "$BUNDLE/Assets.car"
  for key in CFBundleIcons CFBundleIcons~ipad; do
    /usr/libexec/PlistBuddy -c "Set :$key:CFBundlePrimaryIcon:CFBundleIconName YAFont" "$BUNDLE/Info.plist" 2>/dev/null || true
  done
  echo "Icono por capas: claro, oscuro y tintado (iPadOS 26)."
else
  echo "Ningún actool pudo compilar el icono por capas; quedan los PNG ($(tail -n 1 "$ACT/actool.log" 2>/dev/null))."
fi

# The font profile (Settings › Profile downloaded), as earlier builds made it.
UUID_PAYLOAD="B8D97D2E-73E5-4E89-B0F3-$(date +%s | cut -c1-12)"
UUID_PROFILE="C3A19F84-29E1-4C5D-97D8-$(date +%s | cut -c1-12)"
cat > "$STAGE/YA-Font-Fonts.mobileconfig" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>PayloadDisplayName</key>
	<string>YA! Font Fonts Installer</string>
	<key>PayloadDescription</key>
	<string>Instalador de fuentes para iPadOS de YA! Font para Procreate, Canva, Affinity, Pages y suites de diseño.</string>
	<key>PayloadIdentifier</key>
	<string>app.yafont.fonts.profile</string>
	<key>PayloadOrganization</key>
	<string>YA! Font</string>
	<key>PayloadRemovalDisallowed</key>
	<false/>
	<key>PayloadType</key>
	<string>Configuration</string>
	<key>PayloadUUID</key>
	<string>$UUID_PROFILE</string>
	<key>PayloadVersion</key>
	<integer>1</integer>
	<key>PayloadContent</key>
	<array>
		<dict>
			<key>PayloadType</key>
			<string>com.apple.font</string>
			<key>PayloadVersion</key>
			<integer>1</integer>
			<key>PayloadIdentifier</key>
			<string>app.yafont.font.payload</string>
			<key>PayloadUUID</key>
			<string>$UUID_PAYLOAD</string>
			<key>PayloadDisplayName</key>
			<string>YA! Font Managed Fonts</string>
		</dict>
	</array>
</dict>
</plist>
EOF
codesign --force -s - "$BUNDLE" >/dev/null 2>&1 || true

mkdir -p target/dist
IPA="$APP/target/dist/YA-Font-$TAG-iPadOS.ipa"
rm -f "$IPA"
(cd "$STAGE" && zip -qry "$IPA" Payload)
cp "$STAGE/YA-Font-Fonts.mobileconfig" target/dist/YA-Font-Fonts.mobileconfig
echo "Listo: $IPA y target/dist/YA-Font-Fonts.mobileconfig"
