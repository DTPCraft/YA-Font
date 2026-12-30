#!/bin/bash
# Opens YA! Font's disk image read-only (without showing it in the Finder) and checks what a person
# would get: the universal app (Apple Silicon and Intel), its signature, version and icon, and the
# shortcut to Applications. It always closes the image again.
#
#   packaging/macos/check-dmg.sh [target/dist/YA-Font-<version>-macOS.dmg]
#
# Where disk images can't be opened (some sandboxes answer «Device not configured») it checks the
# folder that build-dmg.sh put into the image instead, and says so; with CHECK_DMG_STRICT=1 (the
# GitHub build) the image itself must open.
set -euo pipefail
APP="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$APP"
. packaging/version.sh
DMG="${1:-$(ls -t "$APP"/target/dist/YA-Font-*-macOS.dmg | head -n 1)}"
MNT="$APP/target/dist/macos/mnt"
mkdir -p "$MNT"
if hdiutil attach -readonly -nobrowse -noautoopen -mountpoint "$MNT" "$DMG" >/dev/null 2>"$APP/target/dist/macos/attach.log"; then
  trap 'hdiutil detach "$MNT" >/dev/null 2>&1 || hdiutil detach -force "$MNT" >/dev/null 2>&1' EXIT
  ROOT="$MNT"
  echo "Imagen abierta: $(basename "$DMG")"
elif [ "${CHECK_DMG_STRICT:-0}" = 1 ]; then
  echo "No se pudo abrir la imagen: $(tail -n 1 "$APP/target/dist/macos/attach.log")" >&2
  exit 1
else
  ROOT="$APP/target/dist/macos/dmg"
  echo "No se pudo abrir la imagen aquí ($(tail -n 1 "$APP/target/dist/macos/attach.log")): se comprueba la carpeta que se metió en ella."
fi
ok=1
check() { if eval "$2"; then echo "✓ $1"; else echo "✗ $1"; ok=0; fi; }
BUNDLE="$ROOT/YA! Font.app"
EXE="$(/usr/libexec/PlistBuddy -c "Print CFBundleExecutable" "$BUNDLE/Contents/Info.plist" 2>/dev/null || echo yafont)"
BIN="$BUNDLE/Contents/MacOS/$EXE"
check "la app está en la imagen" "[ -d '$BUNDLE' ]"
check "el programa se puede ejecutar" "[ -x '$BIN' ]"
check "lleva Apple Silicon e Intel ($(lipo -archs "$BIN" 2>/dev/null))" "lipo -archs '$BIN' | grep -q arm64 && lipo -archs '$BIN' | grep -q x86_64"
check "la firma es válida" "codesign --verify --strict '$BUNDLE' 2>/dev/null"
check "$("$BIN" --version 2>/dev/null) arranca en este Mac ($(uname -m))" "'$BIN' --version 2>/dev/null | grep -q '^YA! Font '"
check "versión $SHORT y Build $BUILD (BUILD.txt), también en el Info.plist" "'$BIN' --version 2>/dev/null | grep -qF '$SHORT (Build $BUILD)' && [ \"\$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' '$BUNDLE/Contents/Info.plist')\" = '$SHORT' ] && [ \"\$(/usr/libexec/PlistBuddy -c 'Print CFBundleVersion' '$BUNDLE/Contents/Info.plist')\" = '$BUILD_NUMBER' ]"
check "los iconos están (app y bibliotecas)" "[ -s '$BUNDLE/Contents/Resources/AppIcon.icns' ] && [ -s '$BUNDLE/Contents/Resources/yafont-library.icns' ]"
check "las bibliotecas .yfl son de YA! Font" "/usr/libexec/PlistBuddy -c 'Print :UTExportedTypeDeclarations:0:UTTypeTagSpecification:public.filename-extension:0' '$BUNDLE/Contents/Info.plist' | grep -qx yfl"
# Xcode's actool: named in the Info.plist, with its dark look inside.
if [ -f "$BUNDLE/Contents/Resources/Assets.car" ]; then
  check "icono por capas con su versión oscura" "/usr/libexec/PlistBuddy -c 'Print :CFBundleIconName' '$BUNDLE/Contents/Info.plist' | grep -q YAFont && assetutil --info '$BUNDLE/Contents/Resources/Assets.car' | grep -q NSAppearanceNameDarkAqua"
fi
check "el acceso a Aplicaciones apunta a /Applications" "[ \"\$(readlink '$ROOT/Aplicaciones')\" = /Applications ]"
if [ "$ok" = 1 ]; then echo "Todo bien."; else echo "Hay problemas."; exit 1; fi
