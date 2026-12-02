#!/bin/bash
# Appcast gate (offline): proves the Sparkle appcast of a release is sound before it is published.
# Usage: check-appcast.sh <appcast.xml> <dmg> <public-key-base64> <previous-build-number|->
#   <public-key-base64>: the raw 32-byte Ed25519 public key (SUPublicEDKey in Info.plist). Public only.
#   <previous-build-number>: sparkle:version of the previous release; "-" when there is none.
# Checks: well-formed XML; exactly one <item> with sparkle:version, sparkle:shortVersionString and an
# enclosure carrying url, length and sparkle:edSignature; sparkle:version is an integer above the previous
# build; the url is https://github.com/fcireza/ceibo-cap/releases/download/v<short>/CeiboCap-<short>.dmg;
# length equals the dmg size; the Ed25519 signature of the dmg verifies. Needs python3 and node.
set -euo pipefail
usage="usage: check-appcast.sh <appcast.xml> <dmg> <public-key-base64> <previous-build-number|->"
appcast="${1:?$usage}"
dmg="${2:?$usage}"
pubkey="${3:?$usage}"
prev="${4:?$usage}"
die() { echo "appcast gate: $*" >&2; exit 1; }
[ -s "$appcast" ] || die "missing or empty appcast: $appcast"
[ -s "$dmg" ] || die "missing or empty dmg: $dmg"
[ "$prev" = - ] || [[ "$prev" =~ ^[0-9]+$ ]] || die "previous build '$prev' is not an integer"

# Parse with python3 (isolated mode); prints four lines: version, short version, url, length, signature.
fields="$(python3 -I - "$appcast" <<'PY'
import sys, xml.etree.ElementTree as ET
SP = "{http://www.andymatuschak.org/xml-namespaces/sparkle}"
def die(msg):
    print("appcast gate: " + msg, file=sys.stderr); sys.exit(1)
try:
    root = ET.parse(sys.argv[1]).getroot()
except ET.ParseError as e:
    die("not well-formed XML: %s" % e)
items = root.findall("./channel/item")
if len(items) != 1:
    die("expected exactly one <item>, found %d" % len(items))
item = items[0]
out = []
for tag in ("version", "shortVersionString"):
    el = item.find(SP + tag)
    if el is None or not (el.text or "").strip():
        die("item has no sparkle:" + tag)
    out.append(el.text.strip())
enc = item.find("enclosure")
if enc is None:
    die("item has no enclosure")
for attr, label in (("url", "url"), ("length", "length"), (SP + "edSignature", "sparkle:edSignature")):
    v = (enc.get(attr) or "").strip()
    if not v:
        die("enclosure has no " + label)
    out.append(v)
for v in out:
    if "\n" in v:
        die("unexpected newline in a field")
print("\n".join(out))
PY
)" || exit 1
{ read -r version; read -r short; read -r url; read -r length; read -r signature; } <<EOF
$fields
EOF

[[ "$version" =~ ^[0-9]+$ ]] || die "sparkle:version '$version' is not an integer"
if [ "$prev" = - ]; then
  echo "appcast gate: notice: no previous build given; the version ordering check is skipped"
elif [ "$(( 10#$version ))" -le "$(( 10#$prev ))" ]; then
  die "sparkle:version $version is not greater than the previous build $prev"
fi
want_url="https://github.com/fcireza/ceibo-cap/releases/download/v${short}/CeiboCap-${short}.dmg"
[ "$url" = "$want_url" ] || die "enclosure url does not match: got '$url', expected '$want_url'"
size=$(( $(wc -c < "$dmg") ))
[ "$length" = "$size" ] || die "enclosure length $length does not match the dmg size $size"

# Ed25519 verify with node: raw 32-byte key wrapped in the SPKI DER prefix 302a300506032b6570032100.
node -e '
const c = require("crypto"), fs = require("fs");
const [file, pub, sig] = process.argv.slice(1);
const raw = Buffer.from(pub, "base64");
if (raw.length !== 32) { console.error("appcast gate: public key is not a base64 Ed25519 key (32 bytes)"); process.exit(1); }
const key = c.createPublicKey({ key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), raw]), format: "der", type: "spki" });
let ok = false;
try { ok = c.verify(null, fs.readFileSync(file), key, Buffer.from(sig, "base64")); } catch (e) { ok = false; }
if (!ok) { console.error("appcast gate: Ed25519 signature does not verify for " + file); process.exit(1); }
' "$dmg" "$pubkey" "$signature" || exit 1

echo "appcast gate: build $version ($short), url and length ok, Ed25519 signature verifies."
