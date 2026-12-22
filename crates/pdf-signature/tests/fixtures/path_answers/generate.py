"""Writes the certificates, lists and responses README.md describes beside this file."""

from datetime import datetime, timedelta, timezone
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.x509 import ocsp
from cryptography.x509.oid import ExtendedKeyUsageOID as Eku
from cryptography.x509.oid import NameOID

HERE = Path(__file__).parent
STAMPED = datetime(2026, 10, 1, tzinfo=timezone.utc)
DAY = timedelta(days=1)
START, END = datetime(2026, 1, 1, tzinfo=timezone.utc), datetime(2036, 1, 1, tzinfo=timezone.utc)
# `OCSPResponseBuilder` writes the clock's reading as producedAt and takes no other.
PRODUCED = datetime.now(timezone.utc).replace(microsecond=0)


def name(common):
    return x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, common)])


def key():
    return ec.generate_private_key(ec.SECP256R1())


def write(path, thing):
    (HERE / path).write_bytes(thing.public_bytes(serialization.Encoding.DER))


def certificate(path, subject, public, issuer, signer, serial, authority=False, purposes=(), end=END):
    builder = (
        x509.CertificateBuilder()
        .subject_name(name(subject))
        .issuer_name(name(issuer))
        .public_key(public)
        .serial_number(serial)
        .not_valid_before(START)
        .not_valid_after(end)
        .add_extension(x509.BasicConstraints(authority, None), critical=True)
        .add_extension(
            x509.KeyUsage(not authority, not authority, False, False, False, authority, authority, False, False),
            critical=True,
        )
    )
    if purposes:
        builder = builder.add_extension(x509.ExtendedKeyUsage(purposes), critical=False)
    made = builder.sign(signer, hashes.SHA256())
    write(path, made)
    return made


def revocation_list(path, issuer, signer, serial, when, reason):
    entry = (
        x509.RevokedCertificateBuilder()
        .serial_number(serial)
        .revocation_date(when)
        .add_extension(x509.CRLReason(reason), critical=False)
        .build()
    )
    write(
        path,
        x509.CertificateRevocationListBuilder()
        .issuer_name(name(issuer))
        .last_update(STAMPED + 2 * DAY)
        .next_update(END)
        .add_revoked_certificate(entry)
        .sign(signer, hashes.SHA256()),
    )


def response(path, about, issuer, responder, signer):
    write(
        path,
        ocsp.OCSPResponseBuilder()
        .add_response(
            cert=about,
            issuer=issuer,
            algorithm=hashes.SHA256(),
            cert_status=ocsp.OCSPCertStatus.GOOD,
            this_update=PRODUCED - 2 * DAY,
            next_update=END,
            revocation_time=None,
            revocation_reason=None,
        )
        .responder_id(ocsp.OCSPResponderEncoding.HASH, responder)
        .certificates([responder])
        .sign(signer, hashes.SHA256()),
    )


root, ca, leaf, other, late, current = (key() for _ in range(6))
certificate("root.der", "path answers root", root.public_key(), "path answers root", root, 1, True)
issuer = certificate("ca.der", "path answers CA", ca.public_key(), "path answers root", root, 2, True)
signer = certificate("leaf.der", "path answers signer", leaf.public_key(), "path answers CA", ca, 1001)
for path, serial, purposes in [
    ("leaf-timestamping.der", 1002, [Eku.TIME_STAMPING]),
    ("leaf-tls.der", 1003, [Eku.SERVER_AUTH, Eku.CLIENT_AUTH]),
    ("leaf-email.der", 1004, [Eku.CLIENT_AUTH, Eku.EMAIL_PROTECTION]),
    ("leaf-vendor.der", 1005, [Eku.TIME_STAMPING, x509.ObjectIdentifier("1.3.6.1.4.1.99999.1")]),
]:
    certificate(path, "path answers signer", leaf.public_key(), "path answers CA", ca, serial, purposes=purposes)

reasons = x509.ReasonFlags
revocation_list("ca-later.crl", "path answers root", root, 2, STAMPED + DAY, reasons.superseded)
revocation_list("leaf-earlier.crl", "path answers CA", ca, 1001, STAMPED - DAY, reasons.superseded)
revocation_list("leaf-compromised.crl", "path answers CA", ca, 1001, STAMPED + DAY, reasons.key_compromise)
revocation_list("leaf-held.crl", "path answers CA", ca, 1001, STAMPED - DAY, reasons.certificate_hold)

expired = certificate(
    "late-responder.der", "late responder", late.public_key(), "path answers CA", ca, 3001,
    purposes=[Eku.OCSP_SIGNING], end=PRODUCED - DAY,
)
valid = certificate(
    "responder.der", "responder", current.public_key(), "path answers CA", ca, 3002,
    purposes=[Eku.OCSP_SIGNING],
)
response("late.ocsp", signer, issuer, expired, late)
response("current.ocsp", signer, issuer, valid, current)

stranger = certificate("other-ca.der", "another CA", other.public_key(), "another CA", other, 1, True)
same_serial = certificate("other-leaf.der", "another signer", leaf.public_key(), "another CA", other, 1001)
response("other.ocsp", same_serial, stranger, stranger, other)
