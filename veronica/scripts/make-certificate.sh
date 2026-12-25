#!/bin/bash
# Makes the "Enchant Dev" certificate that make-app.sh signs the app with. Run it once.
# It goes in your own keychain and stays on this Mac. macOS does not trust it for anything
# else. To remove it, delete "Enchant Dev" in Keychain Access.
set -euo pipefail
name="Enchant Dev"
keychain="${1:-$(security login-keychain | tr -d ' "')}" # another keychain can be given for testing

if security find-identity -p codesigning "$keychain" | grep -q "\"$name\""; then
  echo "You already have the \"$name\" certificate. Nothing to do."
  exit 0
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
password=$(uuidgen) # only protects the file on its way into the keychain
/usr/bin/openssl req -x509 -newkey rsa:2048 -sha256 -days 3650 -nodes \
  -keyout "$work/key.pem" -out "$work/cert.pem" -subj "/CN=$name" \
  -addext "basicConstraints=critical,CA:false" \
  -addext "keyUsage=critical,digitalSignature" \
  -addext "extendedKeyUsage=critical,codeSigning" 2>/dev/null
/usr/bin/openssl pkcs12 -export -inkey "$work/key.pem" -in "$work/cert.pem" \
  -name "$name" -passout "pass:$password" -out "$work/both.p12"
security import "$work/both.p12" -k "$keychain" -P "$password" -T /usr/bin/codesign >/dev/null

security find-identity -p codesigning "$keychain" | grep -q "\"$name\"" || { echo "It did not work: the certificate is not in the keychain." >&2; exit 1; }
echo "Done. The \"$name\" certificate is ready."
