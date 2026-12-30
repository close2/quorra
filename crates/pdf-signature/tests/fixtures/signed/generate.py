"""Makes the four files beside the eighteen: a signer who made the certificate themselves, one whose
certificate is for other work, a range that leaves words out, and one that stops before its own save
ends (ISO 32000-2 section 12.8.1). Run in this directory; needs only the `openssl` program. Every
name and key is made here and stands for nobody."""

import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).parent
ROOM = 8192


def openssl(*words, given=None):
    return subprocess.run(["openssl", *map(str, words)], input=given, check=True, capture_output=True).stdout


def signer(directory, name, usage):
    key, certificate = directory / f"{name}.key", directory / f"{name}.pem"
    openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", key, "-out", certificate, "-days", 3650,
            "-subj", f"/C=XX/O=Example Test Company/CN={name}", "-addext", "basicConstraints=critical,CA:FALSE",
            "-addext", f"keyUsage=critical,{usage}")
    return key, certificate


def written(note):
    """A one-page file with a signature field, and the places of its parts."""
    text = b"BT /F 18 Tf 60 700 Td (Test agreement: the amount is 100 euro.) Tj ET"
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R /AcroForm << /SigFlags 3 /Fields [6 0 R] >> >>",
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F 4 0 R >> >> "
        b"/Contents 5 0 R /Annots [6 0 R] >>",
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        b"<< /Length %d >>\nstream\n%s\nendstream" % (len(text), text),
        b"<< /Type /Annot /Subtype /Widget /FT /Sig /T (Sig1) /F 132 /P 3 0 R /Rect [0 0 0 0] /V 7 0 R >>",
        b"<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached " + note
        + b"/ByteRange [" + b" " * 60 + b"] /Contents <" + b"0" * ROOM + b"> >>",
    ]
    out, places = b"%PDF-1.7\n", []
    for number, body in enumerate(objects, 1):
        places.append(len(out))
        out += b"%d 0 obj\n%s\nendobj\n" % (number, body)
    table = len(out)
    out += b"xref\n0 8\n0000000000 65535 f \n" + b"".join(b"%010d 00000 n \n" % place for place in places)
    return out + b"trailer\n<< /Size 8 /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % table


def signed(file, pairs, who):
    """`file` with `pairs` written as its range and a value over them put in place."""
    stated = b" ".join(b"%d %d" % pair for pair in pairs)
    file = file.replace(b"/ByteRange [" + b" " * 60, b"/ByteRange [" + stated.ljust(60))
    covered = b"".join(file[at:at + size] for at, size in pairs)
    key, certificate = who
    value = openssl("cms", "-sign", "-binary", "-md", "sha256", "-signer", certificate, "-inkey", key, "-outform",
                    "DER", given=covered)
    return file.replace(b"0" * ROOM, value.hex().encode().ljust(ROOM, b"0"))


def main():
    with tempfile.TemporaryDirectory() as directory:
        directory = Path(directory)
        own = signer(directory, "Signer Selfmade", "digitalSignature,nonRepudiation")
        other = signer(directory, "Signer Othertask", "keyEncipherment")
        openssl("x509", "-in", other[1], "-outform", "DER", "-out", HERE / "other-task-root.cer")
        plain = written(b"")
        begins = plain.index(b"/Contents <0") + len(b"/Contents ")
        ends = begins + ROOM + 2
        whole = [(0, begins), (ends, len(plain) - ends)]
        amount = plain.index(b"100 euro")
        files = {
            "self-made": (plain, whole, own),
            "certificate-for-another-task": (plain, whole, other),
            "amount-left-out-of-the-range": (plain, [(0, amount), (amount + 3, begins - amount - 3), whole[1]], own),
            "range-stops-inside-its-save": (plain, [(0, begins), (ends, plain.index(b"xref\n") - ends)], own),
        }
        for name, (file, pairs, who) in files.items():
            (HERE / f"{name}.pdf").write_bytes(signed(file, pairs, who))


main()
