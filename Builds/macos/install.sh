#!/bin/zsh
# Builds CeiboCap.app and installs it in ~/Applications (Launchpad and Spotlight find it there).
# A fixed install path keeps macOS permissions stable. Sign with a stable identity
# (see Builds/macos/setup-signing.sh) so permissions survive reinstalls:
#   CEIBO_SIGN_IDENTITY='Ceibo Local Signing' CEIBO_KEYCHAIN=... ./Builds/macos/install.sh
set -euo pipefail
cd "$(dirname "$0")/../.."
./Builds/macos/build.sh
DEST="$HOME/Applications"
mkdir -p "$DEST"
if pgrep -x ceibo >/dev/null; then
  osascript -e 'tell application id "dev.fcireza.ceibo" to quit' || true
  for _ in {1..20}; do pgrep -x ceibo >/dev/null || break; sleep 0.5; done
  pgrep -x ceibo >/dev/null && { echo "Ceibo Cap is still running (recording?). Quit it and retry." >&2; exit 1; }
fi
# Older installs used the name Ceibo.app with the SAME bundle id: leave no duplicate behind.
# It goes to the Trash (recoverable) instead of being deleted.
if [ -d "$DEST/Ceibo.app" ]; then
  mv "$DEST/Ceibo.app" "$HOME/.Trash/Ceibo.app.$(date +%s)"
  echo "Moved the old Ceibo.app to the Trash."
fi
rm -rf "$DEST/CeiboCap.app"
cp -R Builds/out/macos/CeiboCap.app "$DEST/CeiboCap.app"
echo "Installed $DEST/CeiboCap.app"
open "$DEST/CeiboCap.app"
