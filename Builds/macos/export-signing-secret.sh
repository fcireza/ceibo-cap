#!/bin/zsh
# One-time, run by YOU in a terminal (not by an agent), after Builds/macos/setup-signing.sh.
# Stores the same self-signed identity as GitHub Actions secrets so the .dmg that CI builds is signed
# with the SAME identity as your local builds. macOS then keeps the screen/audio permissions
# across updates instead of asking again after every release.
# Usage: CEIBO_KEYCHAIN=<the keychain file setup-signing.sh printed> ./Builds/macos/export-signing-secret.sh
# It needs the GitHub CLI (`gh`) logged in with access to this repository.
set -euo pipefail
cd "$(dirname "$0")/../.."
KC="${CEIBO_KEYCHAIN:?set CEIBO_KEYCHAIN to the keychain file printed by Builds/macos/setup-signing.sh}"
PASS="ceibo-local"   # the keychain password from setup-signing.sh (not a secret)
[ -f "$KC" ] || { echo "Keychain not found: $KC (run Builds/macos/setup-signing.sh first)." >&2; exit 1; }
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
EXPORT_PASS=$(openssl rand -hex 16)
security unlock-keychain -p "$PASS" "$KC"
security export -k "$KC" -t identities -f pkcs12 -P "$EXPORT_PASS" -o "$T/id.p12"
base64 < "$T/id.p12" | gh secret set CEIBO_SIGN_P12
printf '%s' "$EXPORT_PASS" | gh secret set CEIBO_SIGN_P12_PASSWORD
echo "Done: secrets CEIBO_SIGN_P12 and CEIBO_SIGN_P12_PASSWORD are set. The next release is signed with your identity."
