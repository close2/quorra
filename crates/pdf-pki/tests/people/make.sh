#!/usr/bin/env bash
# The certificates and keys of people who do not exist, for the tests of a copy only chosen people can
# open (ISO 32000-2 §7.6.5, ADRs 11543 to 11546).
#
#   crates/pdf-pki/tests/people/make.sh
#
# writes them beside itself with `openssl`. The keys are drawn anew each time, so a run changes every
# file; no test states a byte of one. Nobody's real certificate is here, and none is to be put here.
#
#   <name>.cer          the certificate, in DER
#   <name>.key.der      its private key, in DER (PKCS #8), for the people a test opens a copy as
#   *.pem, *.p7b        the forms a certificate is also handed on in
#
# Those something can be encrypted for: anna (RSA), ben (P-256), carla (RSA, whose name is not ASCII),
# dora (brainpoolP384r1), emil (RSA, whose certificate is for mail). With a word beside them: past and
# future, out of their time, and short, with a key of 1024 bits. Those it cannot be for, each for the
# reason in its name: signs, web, agrees, edwards, curve, condition.
set -euo pipefail
cd "$(dirname "$0")"
rm -f -- *.cer *.der *.pem *.p7b
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

# person <file name> <common name> <key arguments> <first day> <last day> [extension...]
person() {
    local name=$1 subject=$2 key=$3 from=$4 to=$5
    shift 5
    # The key's arguments are a list of words.
    # shellcheck disable=SC2086
    openssl genpkey $key -out "$work/$name.key" 2>/dev/null
    {
        printf '[req]\ndistinguished_name=dn\nprompt=no\nutf8=yes\nstring_mask=utf8only\n'
        printf '[dn]\nCN=%s\n[ext]\nsubjectKeyIdentifier=hash\n' "$subject"
        printf '%s\n' "$@"
    } >"$work/$name.cnf"
    openssl req -x509 -new -key "$work/$name.key" -config "$work/$name.cnf" -extensions ext \
        -not_before "$from" -not_after "$to" -outform DER -out "$name.cer"
}

key_of() {
    openssl pkcs8 -topk8 -nocrypt -in "$work/$1.key" -outform DER -out "$1.key.der"
}

rsa='-algorithm RSA -pkeyopt rsa_keygen_bits:2048'
curve() { printf -- '-algorithm EC -pkeyopt ec_paramgen_curve:%s -pkeyopt ec_param_enc:named_curve' "$1"; }
from=20260101000000Z
to=21260101000000Z

person anna 'Anna Beispiel' "$rsa" $from $to 'keyUsage=critical,digitalSignature,keyEncipherment'
person ben 'Ben Beispiel' "$(curve P-256)" $from $to 'keyUsage=critical,keyAgreement'
person carla 'Carla Müßig' "$rsa" $from $to
person dora 'Dora Beispiel' "$(curve brainpoolP384r1)" $from $to 'keyUsage=critical,keyAgreement'
person emil 'Emil Beispiel' "$rsa" $from $to \
    'keyUsage=critical,keyEncipherment' 'extendedKeyUsage=clientAuth,emailProtection'
for name in anna ben carla dora emil; do key_of $name; done

person past 'Paul Vergangen' "$rsa" 20010101000000Z 20020101000000Z
person future 'Frida Kommend' "$rsa" 21200101000000Z 21260101000000Z
person short 'Kurt Kurz' '-algorithm RSA -pkeyopt rsa_keygen_bits:1024' $from $to

person signs 'Sina Signiert' "$rsa" $from $to 'keyUsage=critical,digitalSignature,nonRepudiation'
person web 'www.example.org' "$rsa" $from $to 'extendedKeyUsage=serverAuth,clientAuth'
person agrees 'Eva Entziffert' "$(curve P-256)" $from $to 'keyUsage=critical,keyAgreement,decipherOnly'
person edwards 'Edda Edwards' '-algorithm ED25519' $from $to
person curve 'Karl Kurve' "$(curve secp256k1)" $from $to
person condition 'Conny Bedingt' "$rsa" $from $to '1.3.6.1.4.1.99999.1=critical,ASN1:NULL'

# One person's certificate with the authority's that signed it, as it is handed on in one file.
person authority 'Beispiel CA' "$rsa" $from $to 'basicConstraints=critical,CA:TRUE' \
    'keyUsage=critical,keyCertSign,cRLSign'
openssl x509 -inform DER -in authority.cer -out "$work/authority.pem"
openssl x509 -inform DER -in anna.cer -out anna.pem
{
    printf 'The person first, then whoever vouches.\n'
    cat anna.pem "$work/authority.pem"
} >anna-and-authority.pem
openssl crl2pkcs7 -nocrl -certfile anna-and-authority.pem -outform DER -out anna-and-authority.p7b
openssl crl2pkcs7 -nocrl -certfile anna-and-authority.pem -out anna-and-authority.p7b.pem
openssl x509 -inform DER -in ben.cer -out "$work/ben.pem"
cat anna.pem "$work/ben.pem" >two-people.pem
rm authority.cer
