"""Restates the genTime of ../signature_timestamp_revocation/token.der under a forger's key.

The token keeps its authority's certificate and its signer identifier. Its time and its imprint are
changed, the messageDigest attribute is made to agree, and the signed attributes are signed again
with a key made here and thrown away, whose self-signed certificate is written beside the token.
"""

import datetime
import hashlib
import pathlib

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import padding, rsa

here = pathlib.Path(__file__).resolve().parent
token = bytearray((here / "../signature_timestamp_revocation/token.der").read_bytes())


def once(data, needle):
    assert data.count(needle) == 1, needle
    return data.index(needle)


# TSTInfo is the one OCTET STRING under id-ct-TSTInfo's [0]: 04 81 len, or 04 len.
oid = bytes.fromhex("060b2a864886f70d0109100104")
at = token.index(oid) + len(oid)
assert token[at] == 0xA0
at += 2 + (token[at + 1] & 0x7F if token[at + 1] & 0x80 else 0)
assert token[at] == 0x04
long_form = token[at + 1] & 0x80
length = int.from_bytes(token[at + 2 : at + 2 + (token[at + 1] & 0x7F)], "big") if long_form else token[at + 1]
start = at + 2 + (token[at + 1] & 0x7F if long_form else 0)
info = bytearray(token[start : start + length])
old_digest = hashlib.sha256(info).digest()

when = once(info, b"20261116161223Z")
info[when : when + 15] = b"20270101000000Z"
imprint = once(info, bytes.fromhex("0420"))
info[imprint + 2 : imprint + 34] = hashlib.sha256(b"").digest()
token[start : start + length] = info

digest = once(token, old_digest)
token[digest : digest + 32] = hashlib.sha256(info).digest()

# The signed attributes are the [0] of 164 octets whose first attribute is contentType; what is
# signed is their DER with the SET OF tag (RFC 5652 section 5.4).
attributes = once(token, bytes.fromhex("a081a4301a06092a864886f70d010903"))
signed = b"\x31" + bytes(token[attributes + 1 : attributes + 3 + 164])

key = rsa.generate_private_key(public_exponent=65537, key_size=2048)
signature = key.sign(signed, padding.PKCS1v15(), hashes.SHA256())
token[-256:] = signature
name = x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, "a forger nobody named")])
certificate = (
    x509.CertificateBuilder()
    .subject_name(name)
    .issuer_name(name)
    .public_key(key.public_key())
    .serial_number(1)
    .not_valid_before(datetime.datetime(2026, 1, 1))
    .not_valid_after(datetime.datetime(2036, 1, 1))
    .sign(key, hashes.SHA256())
)
(here / "token.der").write_bytes(token)
(here / "forger.der").write_bytes(certificate.public_bytes(serialization.Encoding.DER))
