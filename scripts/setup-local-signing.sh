#!/usr/bin/env bash
# Create a self-signed code-signing identity "HAMZA Local Signing" in the login keychain (once).
#
# Why: an ad-hoc signed app gets a new identity (cdhash) on every build, so macOS treats each
# build as a different app and asks for the keychain password again. Signing every local build
# with the same certificate keeps the app's identity stable, so "Always Allow" sticks.
#
# Local use only: not an Apple Developer ID; Gatekeeper still treats the app as unidentified.
# Remove with: security delete-identity -c "HAMZA Local Signing"
set -euo pipefail

NAME="HAMZA Local Signing"
KEYCHAIN="$HOME/Library/Keychains/login.keychain-db"

if security find-certificate -c "$NAME" "$KEYCHAIN" >/dev/null 2>&1; then
  echo "ok: \"$NAME\" already exists"
  exit 0
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
chmod 700 "$tmp"

cat >"$tmp/cert.cnf" <<CNF
[req]
distinguished_name = dn
x509_extensions = ext
prompt = no
[dn]
CN = $NAME
[ext]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
subjectKeyIdentifier = hash
CNF

/usr/bin/openssl req -x509 -newkey rsa:2048 -nodes -days 3650 \
  -keyout "$tmp/key.pem" -out "$tmp/cert.pem" -config "$tmp/cert.cnf" 2>/dev/null

# A throwaway passphrase only for moving the key into the keychain; never printed.
pass="$(/usr/bin/openssl rand -hex 24)"
/usr/bin/openssl pkcs12 -export -inkey "$tmp/key.pem" -in "$tmp/cert.pem" \
  -name "$NAME" -out "$tmp/id.p12" -passout "pass:$pass" 2>/dev/null

# -T: codesign may use the key without asking each time.
security import "$tmp/id.p12" -k "$KEYCHAIN" -P "$pass" -T /usr/bin/codesign >/dev/null
unset pass
echo "ok: created \"$NAME\" in the login keychain"
