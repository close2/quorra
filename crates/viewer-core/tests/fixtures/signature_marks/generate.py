"""Makes the files whose signatures, and whose look-alikes, are marked beside the page.

Run in this directory; needs only the `openssl` program. Every file is written here, object by object, and
nothing of anybody else's is in them; every name and key is made here and stands for nobody. `README.md`
says what each one is."""

import subprocess
import tempfile
import zlib
from pathlib import Path

HERE = Path(__file__).parent
ROOM = 8192
RANGE = b"/ByteRange [" + b" " * 60


def openssl(*words, given=None):
    return subprocess.run(["openssl", *map(str, words)], input=given, check=True, capture_output=True).stdout


def signer(directory, name):
    key, certificate = directory / "key.pem", directory / "certificate.pem"
    openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", key, "-out", certificate, "-days", 3650,
            "-subj", f"/C=XX/O=Example Test Company/CN={name}", "-addext", "basicConstraints=critical,CA:FALSE",
            "-addext", "keyUsage=critical,digitalSignature,nonRepudiation")
    return key, certificate


def stream(words, body):
    return b"<< %s /Length %d >>\nstream\n%s\nendstream" % (words, len(body), body)


def frame(x, y, lines, wide=210, tall=64):
    """A box with lines of text in it, as signing programs draw one."""
    text = b"q 0.2 0.35 0.7 RG 1 w %d %d %d %d re S Q\n" % (x, y, wide, tall)
    for at, line in enumerate(lines):
        text += b"BT /F 11 Tf %d %d Td (%s) Tj ET\n" % (x + 8, y + tall - 18 - 15 * at, line.encode("cp1252"))
    return text


FONT = b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
SAYS = b"BT /F 16 Tf 60 740 Td (Test agreement: the amount is 100 euro.) Tj ET\n"


def written(content, annotations=(), fields=(), others=(), pages=1):
    """A file whose first page has `content`. Its objects: 1 the catalog, 2 the pages, 3 the font, 4 the first
    page, 5 its content, then the further pages, then `annotations` and `others`."""
    first = 6 + 2 * (pages - 1)
    named = {name: first + at for at, (name, _) in enumerate([*annotations, *others])}

    def filled(body):
        for name, number in named.items():
            body = body.replace(b"@" + name.encode() + b"@", b"%d 0 R" % number)
        return body

    def page(text, listed=b""):
        return (b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F 3 0 R >> >> "
                b"/Contents %d 0 R /Annots [%s] >>" % (text, listed))

    kids = b" ".join(b"%d 0 R" % number for number in [4, *range(6, first, 2)])
    listed = b" ".join(b"@%s@" % name.encode() for name, _ in annotations)
    form = b"/AcroForm << /SigFlags %d /Fields [%s] >>" % (
        3 if any(b"/V @" in body for _, body in annotations) else 1,
        b" ".join(b"@%s@" % name.encode() for name in fields)) if fields else b""
    bodies = [b"<< /Type /Catalog /Pages 2 0 R %s >>" % filled(form),
              b"<< /Type /Pages /Kids [%s] /Count %d >>" % (kids, pages), FONT,
              page(5, filled(listed)), stream(b"", content)]
    for number in range(1, pages):
        bodies += [page(6 + 2 * (number - 1) + 1),
                   stream(b"", b"BT /F 16 Tf 60 740 Td (Page %d.) Tj ET" % (number + 1))]
    bodies += [filled(body) for _, body in [*annotations, *others]]
    out, places = b"%PDF-1.7\n", []
    for number, body in enumerate(bodies, 1):
        places.append(len(out))
        out += b"%d 0 obj\n%s\nendobj\n" % (number, body)
    table = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(bodies) + 1)
    out += b"".join(b"%010d 00000 n \n" % place for place in places)
    return out + b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(bodies) + 1, table)


def signed(file, who):
    """`file` with its one prepared value made over everything but itself."""
    begins = file.index(b"/Contents <0") + len(b"/Contents ")
    ends = begins + ROOM + 2
    pairs = [(0, begins), (ends, len(file) - ends)]
    file = file.replace(RANGE, b"/ByteRange [" + b" ".join(b"%d %d" % pair for pair in pairs).ljust(60))
    key, certificate = who
    value = openssl("cms", "-sign", "-binary", "-md", "sha256", "-signer", certificate, "-inkey", key, "-outform",
                    "DER", given=b"".join(file[at:at + size] for at, size in pairs))
    return file.replace(b"0" * ROOM, value.hex().encode().ljust(ROOM, b"0"))


def changed(file, number, body):
    """`file` with object `number` written anew after its end, as a save does (ISO 32000-2 §7.5.6)."""
    before = int(file[file.rindex(b"startxref") :].split()[1])
    size = int(file[file.rindex(b"/Size ") :].split()[1])
    place = len(file)
    file += b"%d 0 obj\n%s\nendobj\n" % (number, body)
    table = len(file)
    return file + (b"xref\n%d 1\n%010d 00000 n \ntrailer\n<< /Size %d /Root 1 0 R /Prev %d >>\nstartxref\n%d\n%%%%EOF\n"
                   % (number, place, size, before, table))


def appearance(lines, wide=210, tall=64):
    return stream(b"/Type /XObject /Subtype /Form /BBox [0 0 %d %d] /Resources << /Font << /F 3 0 R >> >>"
                  % (wide, tall), frame(0, 0, lines, wide, tall))


FIELD = (b"<< /Type /Annot /Subtype /Widget /FT /Sig /T (Signature1) /F 132 /P 4 0 R /Rect [%d %d %d %d] "
         b"/AP << /N @look@ >> %s >>")
VALUE = (b"<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached " + RANGE + b"] /Contents <"
         + b"0" * ROOM + b"> >>")
# A picture eight by two, in one shade of blue with a stroke across it.
PICTURE = stream(b"/Type /XObject /Subtype /Image /Width 8 /Height 2 /ColorSpace /DeviceGray /BitsPerComponent 8 "
                 b"/Filter /FlateDecode", zlib.compress(bytes([250, 90, 60, 250, 80, 70, 250, 250] * 2)))


def main():
    with tempfile.TemporaryDirectory() as directory:
        anna = signer(Path(directory), "Anna Berg")
        openssl("x509", "-in", anna[1], "-outform", "DER", "-out", HERE / "root.cer")
        jonas = frame(60, 300, ["Digitally signed by", "Jonas Vale", "Date: 2026.12.28 09:00"])
        real = dict(annotations=[("field", FIELD % (60, 480, 270, 544, b"/V @value@"))], fields=["field"],
                    others=[("look", appearance(["Digitally signed by", "Anna Berg", "Date: 2026.12.28 09:00"])),
                            ("value", VALUE)])
        one = signed(written(SAYS + jonas, pages=3, **real), anna)
        files = {
            "one-signed-one-drawn": one,
            "signed-then-changed": changed(one, 5, stream(b"", SAYS.replace(b"100", b"900") + jonas)),
            "drawn-only": written(SAYS + jonas, pages=2),
            "drawn-in-german": written(SAYS + frame(60, 300, ["Digital unterschrieben von Jörg Vale",
                                                              "Datum: 2026.12.28 09:00"], wide=260)),
            "picture-in-an-empty-field": written(
                SAYS, annotations=[("field", FIELD % (60, 480, 270, 544, b""))], fields=["field"],
                others=[("look", stream(
                    b"/Type /XObject /Subtype /Form /BBox [0 0 210 64] /Resources << /XObject << /P @picture@ >> >>",
                    b"q 200 0 0 50 5 7 cm /P Do Q")), ("picture", PICTURE)]),
            "an-empty-field": written(
                SAYS, annotations=[("field", FIELD % (60, 480, 270, 544, b""))], fields=["field"],
                others=[("look", appearance(["Sign here"]))]),
            "speaks-of-signing": written(
                SAYS + b"BT /F 11 Tf 60 700 Td (This copy is digitally signed by the person named above.) Tj ET\n"
                b"BT /F 11 Tf 60 680 Td (Signed by hand on 28 December 2026.) Tj ET\n"),
            "a-stamp": written(
                SAYS, annotations=[("stamp", b"<< /Type /Annot /Subtype /Stamp /F 4 /P 4 0 R "
                                             b"/Rect [300 300 510 364] /AP << /N @look@ >> >>")],
                others=[("look", appearance(["Electronically signed by", "Jonas Vale"]))]),
        }
        for name, file in files.items():
            (HERE / f"{name}.pdf").write_bytes(file)


main()
