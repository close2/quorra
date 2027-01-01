#!/bin/sh
# Build offline, test-only inputs for a revocation fetch: a signed PAdES document with no DSS
# whose signer names a CRL distribution point and an OCSP responder, the CRL and the OCSP response
# a server at those locations would answer with, and the OCSP request this program should send.
set -eu

if [ "$#" -ne 1 ]; then
  echo "usage: $0 NEW_OUTPUT_DIRECTORY" >&2
  exit 2
fi
out=$1
if [ -e "$out" ]; then
  echo "refusing to use existing output directory: $out" >&2
  exit 2
fi
mkdir -p "$(dirname "$out")"
mkdir -- "$out"
out=$(cd "$out" && pwd)
script_dir=$(cd "$(dirname "$0")" && pwd)
# The two locations the signer's certificate names; a test that serves them on this machine's
# loopback names its own (`../fetched_revocation_loopback/`).
crl_url=${CRL_URL:-http://crl.example.test/root.crl}
ocsp_url=${OCSP_URL:-http://ocsp.example.test/responder}
# How long the CRL and the OCSP response are in force; a window judges by its own clock, so what is tested
# there is made for years (`../kept_revocation/`).
days=${DAYS:-60}
# The keys' size: ETSI TS 119 312 Table 6 phases out an RSA modulus below 3 000 bits with the year 2026, which a
# test that judges by its own clock sees.
bits=${BITS:-2048}
workdir=$(mktemp -d "${TMPDIR:-/tmp}/signature-fetched-revocation.XXXXXX")

cleanup() {
  rm -f "$workdir/root.key" "$workdir/leaf.key" "$workdir/leaf.csr"
  rm -rf "$workdir"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
cd "$workdir"

# The fixed host instant is 30 minutes after construction; the CRL and the OCSP response are
# issued one minute before it and are current for `days` after.
host_epoch=$(($(date -u +%s) + 1800))
host_time=$(date -u -d "@$host_epoch" '+%Y%m%d%H%M%SZ')
crl_before=$(date -u -d "@$((host_epoch - 60))" '+%Y%m%d%H%M%SZ')
crl_next=$(date -u -d "@$((host_epoch + 60 * 60 * 24 * days))" '+%Y%m%d%H%M%SZ')

mkdir ca-db
: > ca-db/index.txt
printf '1000\n' > ca-db/serial
printf '1000\n' > ca-db/crlnumber
cat > ca.cnf <<EOF
[ ca ]
default_ca = local_ca
[ local_ca ]
dir = ./ca-db
database = \$dir/index.txt
new_certs_dir = \$dir
certificate = ./root.pem
private_key = ./root.key
serial = \$dir/serial
crlnumber = \$dir/crlnumber
default_md = sha256
default_days = 3650
default_crl_days = 60
policy = policy
copy_extensions = none
unique_subject = no
[ policy ]
commonName = supplied
[ signer_cert ]
basicConstraints = critical,CA:false
keyUsage = critical,digitalSignature
extendedKeyUsage = emailProtection
subjectKeyIdentifier = hash
authorityKeyIdentifier = keyid,issuer
crlDistributionPoints = URI:$crl_url
authorityInfoAccess = OCSP;URI:$ocsp_url
EOF

openssl req -x509 -newkey rsa:"$bits" -nodes -sha256 \
  -keyout root.key -out root.pem -days 3650 -set_serial 1 \
  -subj '/CN=offline fetched-revocation test root' \
  -addext 'basicConstraints=critical,CA:TRUE,pathlen:0' \
  -addext 'keyUsage=critical,keyCertSign,cRLSign' \
  -addext 'subjectKeyIdentifier=hash'
openssl req -newkey rsa:"$bits" -nodes -sha256 \
  -keyout leaf.key -out leaf.csr -subj '/CN=offline fetched-revocation PAdES signer'
openssl ca -batch -config ca.cnf -in leaf.csr -out leaf.pem -notext \
  -extensions signer_cert -days 3650

openssl ca -batch -config ca.cnf -gencrl -crl_lastupdate "$crl_before" \
  -crl_nextupdate "$crl_next" -out crl.pem
openssl crl -in crl.pem -outform DER -out crl.der
openssl x509 -in root.pem -outform DER -out root.der
openssl x509 -in leaf.pem -outform DER -out leaf.der

# RFC 6960's request as OpenSSL composes it (SHA-1 CertID, no nonce), and the root's answer to it.
openssl ocsp -issuer root.pem -cert leaf.pem -no_nonce -reqout ocsp-request.der
openssl ocsp -index ca-db/index.txt -rsigner root.pem -rkey root.key -CA root.pem \
  -reqin ocsp-request.der -respout ocsp-response.der -ndays "$days"

python3 "$script_dir/make_pades.py" layout layout.pdf input.bin
openssl cms -sign -binary -cades -md sha256 -in input.bin \
  -signer leaf.pem -inkey leaf.key -certfile root.pem -outform DER -out cms.der
python3 "$script_dir/make_pades.py" finish layout.pdf cms.der signed.pdf input.bin

openssl cms -verify -binary -inform DER -in cms.der \
  -content input.bin -CAfile root.pem -purpose any -attime "$host_epoch" -out /dev/null
openssl verify -attime "$host_epoch" -CAfile root.pem leaf.pem
openssl crl -in crl.pem -noout -verify -CAfile root.pem -lastupdate -nextupdate
openssl ocsp -respin ocsp-response.der -issuer root.pem -cert leaf.pem -CAfile root.pem \
  -attime "$host_epoch" -no_nonce
qpdf --check signed.pdf

cp root.der leaf.der crl.der ocsp-request.der ocsp-response.der signed.pdf "$out/"
printf '%s\n' "$host_epoch" > "$out/host-time-unix.txt"
printf '%s\n' "$host_time" > "$out/host-time-utc.txt"
sha256sum "$out"/*.der "$out/signed.pdf"
