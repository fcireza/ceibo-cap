#!/bin/bash
# Signs SHA256SUMS of a release directory: writes SHA256SUMS.sig, the base64 Ed25519 signature the Windows and
# Linux updater requires (ceibo-core/src/updater.rs). Same key pair as the Sparkle appcast.
# Usage: SPARKLE_ED_PRIVATE_KEY=<base64 seed> sign-checksums.sh <dist-dir> <public-key-base64>
#   <public-key-base64>: SUPublicEDKey in Info.plist. The signature must verify against it, or nothing is written.
set -euo pipefail
usage="usage: sign-checksums.sh <dist-dir> <public-key-base64>"
dir="${1:?$usage}"
pubkey="${2:?$usage}"
: "${SPARKLE_ED_PRIVATE_KEY:?SPARKLE_ED_PRIVATE_KEY is not set}"
[ -s "$dir/SHA256SUMS" ] || { echo "sign-checksums: missing or empty $dir/SHA256SUMS" >&2; exit 1; }
rm -f "$dir/SHA256SUMS.sig"
# The seed is read from the environment, never from the arguments. DER prefixes: PKCS#8 and SPKI for Ed25519.
node -e '
const c = require("crypto"), fs = require("fs");
const [file, pub] = process.argv.slice(1);
const die = m => { console.error("sign-checksums: " + m); process.exit(1); };
const seed = Buffer.from(process.env.SPARKLE_ED_PRIVATE_KEY, "base64");
const raw = Buffer.from(pub, "base64");
if (seed.length !== 32) die("the private key is not a base64 Ed25519 seed (32 bytes)");
if (raw.length !== 32) die("the public key is not a base64 Ed25519 key (32 bytes)");
const der = (hex, b, type) => ({ key: Buffer.concat([Buffer.from(hex, "hex"), b]), format: "der", type });
const data = fs.readFileSync(file);
const sig = c.sign(null, data, c.createPrivateKey(der("302e020100300506032b657004220420", seed, "pkcs8")));
if (!c.verify(null, data, c.createPublicKey(der("302a300506032b6570032100", raw, "spki")), sig)) die("the signature does not verify against the public key");
fs.writeFileSync(file + ".sig", sig.toString("base64") + "\n");
' "$dir/SHA256SUMS" "$pubkey"
echo "sign-checksums: SHA256SUMS.sig written and verified."
