#!/bin/zsh
# One-time, run by YOU in a terminal (not by an agent): creates a local self-signed
# code-signing identity in its own keychain so every build of CeiboCap.app keeps the same
# designated requirement and macOS keeps the screen/mic permissions.
# It touches only the dedicated keychain below, never your login keychain.
set -euo pipefail
NAME="Ceibo Local Signing"
KC="$HOME/Library/Keychains/ceibo-signing.keychain-db"
PASS="ceibo-local"   # not a secret: the keychain only holds a throwaway local cert

if [ -f "$KC" ] && security find-identity -p codesigning "$KC" 2>/dev/null | grep -q "$NAME"; then
  echo "Signing identity already present."; exit 0
fi
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
cat > "$T/o.cnf" <<CNF
[req]
distinguished_name=dn
x509_extensions=ext
prompt=no
[dn]
CN=$NAME
[ext]
keyUsage=critical,digitalSignature
extendedKeyUsage=critical,codeSigning
basicConstraints=critical,CA:false
CNF
openssl req -x509 -newkey rsa:2048 -nodes -days 3650 -config "$T/o.cnf" -keyout "$T/k.pem" -out "$T/c.pem" 2>/dev/null
openssl pkcs12 -export -inkey "$T/k.pem" -in "$T/c.pem" -out "$T/c.p12" -passout "pass:$PASS" 2>/dev/null
[ -f "$KC" ] || security create-keychain -p "$PASS" "$KC"
security set-keychain-settings "$KC"
security unlock-keychain -p "$PASS" "$KC"
security import "$T/c.p12" -k "$KC" -P "$PASS" -T /usr/bin/codesign >/dev/null
security set-key-partition-list -S apple-tool:,apple: -s -k "$PASS" "$KC" >/dev/null
echo "Created signing identity '$NAME'. Now build with:"
echo "  CEIBO_SIGN_IDENTITY='$NAME' CEIBO_KEYCHAIN='$KC' ./Builds/macos/build.sh"
