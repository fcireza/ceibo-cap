#!/bin/zsh
# Builds CeiboCap.app and installs it in ~/Applications (Launchpad and Spotlight find it there).
# A fixed install path keeps macOS permissions stable. Sign with a stable identity
# (see scripts/setup-signing.sh) so permissions survive reinstalls:
#   CEIBO_SIGN_IDENTITY='Ceibo Local Signing' CEIBO_KEYCHAIN=... ./scripts/install.sh
set -euo pipefail
cd "$(dirname "$0")/.."
./build.sh
DEST="$HOME/Applications"
mkdir -p "$DEST"
if pgrep -x ceibo >/dev/null; then
  osascript -e 'tell application id "dev.fcireza.ceibo" to quit' || true
  for _ in {1..20}; do pgrep -x ceibo >/dev/null || break; sleep 0.5; done
  pgrep -x ceibo >/dev/null && { echo "Ceibo Cap is still running (recording?). Quit it and retry." >&2; exit 1; }
fi
rm -rf "$DEST/CeiboCap.app"
cp -R build/CeiboCap.app "$DEST/CeiboCap.app"
echo "Installed $DEST/CeiboCap.app"
open "$DEST/CeiboCap.app"
