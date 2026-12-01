#!/bin/zsh
# Builds CeiboCap.app (menu-bar app). A real .app bundle is needed so macOS asks for
# screen/mic permissions for "Ceibo Cap" instead of attributing them to Terminal.
set -euo pipefail
# retry <command...>: runs it again once after CEIBO_RETRY_PAUSE seconds (default 20) if it fails (SwiftPM
# sometimes fails to download the Sparkle binary artifact from GitHub). A second failure keeps its exit code.
# The CI `Build` step mirrors this inline. Tests source this file with CEIBO_RETRY_ONLY=1 to get only the helper.
retry() {
  "$@" && return 0
  echo "warning: '$1 $2' failed; retrying once in ${CEIBO_RETRY_PAUSE:-20} s (transient package download errors)" >&2
  sleep "${CEIBO_RETRY_PAUSE:-20}"
  "$@"
}
if [ "${CEIBO_RETRY_ONLY:-}" = "1" ]; then return 0; fi
cd "$(dirname "$0")/../.."   # repo root
PKG=Source/macOS
OUT=Builds/out/macos
# CEIBO_UNIVERSAL=1 builds an arm64 + x86_64 binary (Apple Silicon and Intel); the default is the host architecture.
# Each architecture gets its own scratch path: SwiftPM writes both to the same product folder otherwise,
# and the second build would overwrite the first (and its object files, which the dSYM needs).
if [ "${CEIBO_UNIVERSAL:-}" = "1" ]; then
  mkdir -p "$PKG/.build/universal"
  for arch in arm64 x86_64; do
    retry swift build --package-path "$PKG" -c release --triple "$arch-apple-macosx15.0" --scratch-path "$PKG/.build/$arch"
    cp "$(swift build --package-path "$PKG" -c release --triple "$arch-apple-macosx15.0" --scratch-path "$PKG/.build/$arch" --show-bin-path)/ceibo" "$PKG/.build/universal/ceibo-$arch"
  done
  lipo -create "$PKG/.build/universal/ceibo-arm64" "$PKG/.build/universal/ceibo-x86_64" -output "$PKG/.build/universal/ceibo"
  archs=" $(lipo -archs "$PKG/.build/universal/ceibo") "
  [[ "$archs" == *" arm64 "* && "$archs" == *" x86_64 "* ]] || { echo "error: the universal binary is missing an architecture (has:$archs)" >&2; exit 1; }
  BIN="$PKG/.build/universal/ceibo"
  ARTIFACTS="$PKG/.build/arm64/artifacts"
else
  retry swift build --package-path "$PKG" -c release
  BIN="$PKG/.build/release/ceibo"
  ARTIFACTS="$PKG/.build/artifacts"
fi
APP="$OUT/CeiboCap.app"
rm -rf "$APP"; mkdir -p "$APP/Contents/MacOS"
cp "$BIN" "$APP/Contents/MacOS/ceibo"
cp "$PKG/Info.plist" "$APP/Contents/Info.plist"
# Sparkle.framework: from the CEIBO_SPARKLE_XCFRAMEWORK slice when set (offline/CLT builds), else from SwiftPM's artifacts.
if [ -n "${CEIBO_SPARKLE_XCFRAMEWORK:-}" ]; then
  SPARKLE_SRC="$CEIBO_SPARKLE_XCFRAMEWORK/macos-arm64_x86_64/Sparkle.framework"
else
  SPARKLE_SRC="$ARTIFACTS/sparkle/Sparkle/Sparkle.xcframework/macos-arm64_x86_64/Sparkle.framework"
fi
if [ ! -d "$SPARKLE_SRC" ]; then
  echo "error: Sparkle.framework not found at $SPARKLE_SRC (run swift build, or set CEIBO_SPARKLE_XCFRAMEWORK to an extracted Sparkle.xcframework)" >&2
  exit 1
fi
mkdir -p "$APP/Contents/Frameworks"
ditto "$SPARKLE_SRC" "$APP/Contents/Frameworks/Sparkle.framework"
# Sparkle's dialog follows the app's CFBundleLocalizations (es, en in Info.plist); English is its Base, Spanish needs es.lproj.
[ -d "$APP/Contents/Frameworks/Sparkle.framework/Resources/es.lproj" ] \
  || { echo "error: Sparkle.framework has no es.lproj; its update dialog would stay in English" >&2; exit 1; }
mkdir -p "$APP/Contents/Resources"
cp "$PKG/Resources/AppIcon.icns" "$APP/Contents/Resources/AppIcon.icns"
cp "$PKG"/Resources/MenuBar*.png "$PKG/Resources/Watermark.png" "$APP/Contents/Resources/"
# Release builds stamp the version (e.g. CEIBO_VERSION=1.2.3 CEIBO_BUILD=45).
if [ -n "${CEIBO_VERSION:-}" ]; then
  /usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $CEIBO_VERSION" "$APP/Contents/Info.plist"
  /usr/libexec/PlistBuddy -c "Add :CFBundleVersion string ${CEIBO_BUILD:-$CEIBO_VERSION}" "$APP/Contents/Info.plist"
fi
# macOS keeps the screen/audio permission by the app's designated requirement. A plain ad-hoc signature
# has one tied to the code hash, which changes on every build, so each update would ask again.
# The ad-hoc signature below carries a fixed requirement (the bundle id) instead, so every build and
# every release counts as the same app, with no certificate or secret to manage.
# A real identity (CEIBO_SIGN_IDENTITY, see Builds/macos/setup-signing.sh) still wins when given.
# Sign Sparkle inside-out (XPC services, helpers, framework) before the app; nested code must be signed first.
# Sparkle's own requirements stay default: only the app carries the fixed designated requirement.
sparkle_sign_args=(--force --options runtime)
FW="$APP/Contents/Frameworks/Sparkle.framework"
sparkle_identity="-"
[ -n "${CEIBO_SIGN_IDENTITY:-}" ] && sparkle_identity="$CEIBO_SIGN_IDENTITY"
sparkle_keychain=()
[ -n "${CEIBO_KEYCHAIN:-}" ] && [ -n "${CEIBO_SIGN_IDENTITY:-}" ] && sparkle_keychain=(--keychain "$CEIBO_KEYCHAIN")
for item in \
  "$FW/Versions/B/XPCServices/Installer.xpc" \
  "$FW/Versions/B/XPCServices/Downloader.xpc" \
  "$FW/Versions/B/Autoupdate" \
  "$FW/Versions/B/Updater.app" \
  "$FW"; do
  [ -e "$item" ] && codesign "${sparkle_sign_args[@]}" --sign "$sparkle_identity" "${sparkle_keychain[@]}" "$item"
done
BUNDLE_ID=$(/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier" "$APP/Contents/Info.plist")
if [ -n "${CEIBO_SIGN_IDENTITY:-}" ]; then
  keychain_args=()
  [ -n "${CEIBO_KEYCHAIN:-}" ] && keychain_args=(--keychain "$CEIBO_KEYCHAIN")
  codesign --force --sign "$CEIBO_SIGN_IDENTITY" "${keychain_args[@]}" "$APP"
else
  codesign --force --sign - -r="designated => identifier \"$BUNDLE_ID\"" "$APP"
fi
codesign --verify --deep --strict "$APP"
echo "Built $APP"
