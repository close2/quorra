"""Writes the certificates and the list README.md describes beside this file."""

from datetime import datetime, timezone
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.x509.oid import NameOID

HERE = Path(__file__).parent
START, END = datetime(2026, 1, 1, tzinfo=timezone.utc), datetime(2036, 1, 1, tzinfo=timezone.utc)
AUTHORITY = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "two keys CA")])
SIGNER = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "two keys signer")])


def write(path, thing):
    (HERE / path).write_bytes(thing.public_bytes(serialization.Encoding.DER))


def certificate(path, subject, public, signer, serial, authority):
    usage = x509.KeyUsage(not authority, not authority, False, False, False, authority, authority, False, False)
    write(
        path,
        x509.CertificateBuilder()
        .subject_name(subject)
        .issuer_name(AUTHORITY)
        .public_key(public)
        .serial_number(serial)
        .not_valid_before(START)
        .not_valid_after(END)
        .add_extension(x509.BasicConstraints(authority, None), critical=True)
        .add_extension(usage, critical=True)
        .sign(signer, hashes.SHA256()),
    )


first, second, leaf = (ec.generate_private_key(ec.SECP256R1()) for _ in range(3))
certificate("first.der", AUTHORITY, first.public_key(), first, 1, True)
certificate("second.der", AUTHORITY, second.public_key(), second, 2, True)
certificate("leaf.der", SIGNER, leaf.public_key(), first, 1001, False)
entry = (
    x509.RevokedCertificateBuilder()
    .serial_number(1001)
    .revocation_date(datetime(2026, 9, 1, tzinfo=timezone.utc))
    .add_extension(x509.CRLReason(x509.ReasonFlags.key_compromise), critical=False)
    .build()
)
write(
    "by-the-second.crl",
    x509.CertificateRevocationListBuilder()
    .issuer_name(AUTHORITY)
    .last_update(datetime(2026, 9, 2, tzinfo=timezone.utc))
    .next_update(END)
    .add_revoked_certificate(entry)
    .sign(second, hashes.SHA256()),
)
