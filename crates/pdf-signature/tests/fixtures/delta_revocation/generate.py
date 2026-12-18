#!/usr/bin/env python3
"""Writes the delta-revocation fixtures into the directory this script is run from.

RFC 5280 section 5.2.4's delta CRL beside the complete list it updates: one CA, one leaf, the CA's
complete list and a newer delta list, neither naming the leaf. This program sets section 6.3.1
(b)'s `use-deltas` false (ADR 4249), so the delta is set aside, and the tests ask that the reader
is told so (review 2468-S07). Every key is generated here and discarded; nothing names a real
server. Run with Python's `cryptography` package: `python3 -I generate.py`.
"""

import datetime

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.x509.oid import NameOID

UTC = datetime.timezone.utc
NOT_BEFORE = datetime.datetime(2026, 1, 1, tzinfo=UTC)
NOT_AFTER = datetime.datetime(2036, 1, 1, tzinfo=UTC)
COMPLETE_ISSUED = datetime.datetime(2026, 9, 1, tzinfo=UTC)
DELTA_ISSUED = datetime.datetime(2026, 9, 15, tzinfo=UTC)
NEXT_UPDATE = datetime.datetime(2027, 9, 1, tzinfo=UTC)


def name(common):
    return x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, common)])


def usage(authority):
    return x509.KeyUsage(
        digital_signature=not authority, content_commitment=False, key_encipherment=False,
        data_encipherment=False, key_agreement=False, key_cert_sign=authority,
        crl_sign=authority, encipher_only=False, decipher_only=False)


def certificate(subject, subject_key, serial, authority):
    return (
        x509.CertificateBuilder()
        .subject_name(subject)
        .issuer_name(name("quorra delta-revocation test CA"))
        .public_key(subject_key.public_key())
        .serial_number(serial)
        .not_valid_before(NOT_BEFORE)
        .not_valid_after(NOT_AFTER)
        .add_extension(x509.BasicConstraints(ca=authority, path_length=None), critical=True)
        .add_extension(usage(authority), critical=True)
        .sign(ca_key, hashes.SHA256())
    )


def revoked(serial):
    return (
        x509.RevokedCertificateBuilder()
        .serial_number(serial)
        .revocation_date(COMPLETE_ISSUED)
        .build()
    )


def crl(this_update, number, entries, delta_of=None):
    builder = (
        x509.CertificateRevocationListBuilder()
        .issuer_name(name("quorra delta-revocation test CA"))
        .last_update(this_update)
        .next_update(NEXT_UPDATE)
        .add_extension(x509.CRLNumber(number), critical=False)
    )
    if delta_of is not None:
        # Section 5.2.4: "The delta CRL indicator is a critical CRL extension".
        builder = builder.add_extension(x509.DeltaCRLIndicator(delta_of), critical=True)
    for entry in entries:
        builder = builder.add_revoked_certificate(entry)
    return builder.sign(ca_key, hashes.SHA256()).public_bytes(serialization.Encoding.DER)


ca_key = ec.generate_private_key(ec.SECP256R1())
ca = certificate(name("quorra delta-revocation test CA"), ca_key, 0x200, True)
leaf = certificate(name("quorra delta-revocation test leaf"), ec.generate_private_key(
    ec.SECP256R1()), 0x201, False)

with open("ca.der", "wb") as out:
    out.write(ca.public_bytes(serialization.Encoding.DER))
with open("leaf.der", "wb") as out:
    out.write(leaf.public_bytes(serialization.Encoding.DER))
with open("complete.crl", "wb") as out:
    out.write(crl(COMPLETE_ISSUED, 1, [revoked(0x202)]))
with open("delta.crl", "wb") as out:
    out.write(crl(DELTA_ISSUED, 2, [revoked(0x203)], delta_of=1))
