#!/usr/bin/env python3
"""Seed a target with small files whose objects contain, repeat or miscount themselves.

    python3 fuzz/seed_self_containing.py page fuzz/corpus/page

**Why a generator and not a corpus.** A PDF is a graph (ISO 32000-2 section 7.3.10), and no document
on this disk writes an array that holds itself, a function tree of 20^8 leaves in nine objects, or a
name of a hundred thousand parts, nor a shading's `/Coords` with something other than a number in it.
Each file here is one finding of reviews 3170, 3211 and 3223, whole and small, and each is a permanent regression test beside the code it reached; as a seed it is where a mutation
starts from.

**Which target takes which.** The file goes to the target that reaches its reading: `page` draws,
`document` reads the cross-reference chain, `signed_document` compares a signed revision with the
file, and `edits` deletes, moves, saves and submits. `open` is not given the chain: it opens a
document several times over for its answers, and eight million records each time is most of a minute
for one input.
"""

import os
import sys
import zlib


def assemble(objects):
    """`objects`, numbered from 1, behind a header and before an exact table (section 7.5.4)."""
    out = bytearray(b"%PDF-1.7\n")
    offsets = []
    for number, body in enumerate(objects, 1):
        offsets.append(len(out))
        out += b"%d 0 obj\n" % number + body + b"\nendobj\n"
    at = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(offsets) + 1)
    for offset in offsets:
        out += b"%010d 00000 n \n" % offset
    out += b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (
        len(offsets) + 1,
        at,
    )
    return bytes(out)


def stream(entries, data):
    """A stream object's body: `entries` beside its `/Length`."""
    return b"<< %s /Length %d >>\nstream\n" % (entries, len(data)) + data + b"\nendstream"


def page_of(entries, rest, catalog=b""):
    """One page stating `entries` as object 3, with `rest` from object 4 onwards."""
    return assemble(
        [
            b"<< /Type /Catalog /Pages 2 0 R %s >>" % catalog,
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] %s >>" % entries,
            *rest,
        ]
    )


def function_tree():
    """C03: eight type 3 functions, each naming the next twenty times, as a tint transform."""
    levels = [
        b"<< /FunctionType 3 /Domain [0 1] /Functions [%s] /Bounds [%s] /Encode [%s] >>"
        % (b"%d 0 R " % (number + 1) * 20, b"0.5 " * 19, b"0 1 " * 20)
        for number in range(5, 13)
    ]
    return page_of(
        b"/Resources << /ColorSpace << /Cs1 [/Separation /Spot /DeviceGray 5 0 R] >> >> "
        b"/Contents 4 0 R",
        [
            stream(b"", b"/Cs1 cs 0.5 scn q Q 0 0 50 50 re f"),
            *levels,
            b"<< /FunctionType 2 /Domain [0 1] /N 1 >>",
        ],
    )


def inflating_profile():
    """C22: an `ICCBased` stream one byte past the largest profile, in a few kilobytes of Flate."""
    return page_of(
        b"/Resources << /ColorSpace << /Cs1 [/ICCBased 5 0 R] >> >> /Contents 4 0 R",
        [
            stream(b"", b"/Cs1 cs 0.5 0.5 0.5 scn 0 0 50 50 re f"),
            stream(
                b"/N 3 /Alternate /DeviceRGB /Filter /FlateDecode",
                zlib.compress(bytes((1 << 24) + 1), 9),
            ),
        ],
    )


def field(entries, rest=()):
    """A form of one field stating `entries`, object 4, on the page."""
    return page_of(
        b"/Annots [4 0 R]",
        [
            b"<< /Type /Annot /Subtype /Widget /Rect [10 10 90 30] /F 4 /DA (/Helv 12 Tf 0 g) "
            b"%s >>" % entries,
            *rest,
        ],
        b"/AcroForm << /Fields [4 0 R] >>",
    )


def value_holding_itself():
    """C04 and C12: a value that is an array holding itself, drawn and submitted."""
    return field(b"/FT /Tx /T (a) /V 5 0 R", [b"[(one) 5 0 R]"])


def deep_name():
    """C13: one partial name of a hundred thousand parts."""
    return field(b"/FT /Tx /T (%s) /V (sent)" % (b"a." * 100_000))


def ink_holding_itself():
    """C14: an ink list that holds itself beside one stroke."""
    return page_of(
        b"/Annots [4 0 R]",
        [
            b"<< /Type /Annot /Subtype /Ink /Rect [0 0 20 20] /InkList 5 0 R >>",
            b"[5 0 R [1 2 3 4]]",
        ],
    )


def thread_last_reply_first():
    """C15: a thread of three hundred notes, each a reply to the one listed after it."""
    last = 303
    notes = [
        b"<< /Type /Annot /Subtype /Text /Rect [0 0 9 9] %s >>"
        % (b"/IRT %d 0 R" % (number + 1) if number < last else b"")
        for number in range(4, last + 1)
    ]
    kids = b" ".join(b"%d 0 R" % number for number in range(4, last + 1))
    return page_of(b"/Annots [%s]" % kids, notes)


def free_records():
    """C11: 2^23 free records in one stream, and sixteen sections of one entry behind it."""
    count = 1 << 23
    out = bytearray(b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n")
    previous = b""
    for _ in range(16):
        at = len(out)
        out += (
            b"xref\n1 1\n0000000009 00000 n \ntrailer\n<< /Size 2 /Root 1 0 R %s>>\n" % previous
        )
        previous = b"/Prev %d " % at
    at = len(out)
    out += b"2 0 obj\n" + stream(
        b"/Type /XRef /Size %d /Index [2 %d] /W [1 0 0] /Root 1 0 R %s/Filter /FlateDecode"
        % (count + 2, count, previous),
        zlib.compress(bytes(count), 9),
    )
    out += b"\nendobj\nstartxref\n%d\n%%%%EOF\n" % at
    return bytes(out)


def signed_then_updated(catalog, rest, update):
    """A signed revision with `catalog`'s entries and `rest` from object 6, and an update after it
    writing `update`, pairs of an object number and its body in ascending order."""
    file = bytearray(
        assemble(
            [
                b"<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 4 0 R >> "
                b"/AcroForm << /Fields [5 0 R] /SigFlags 3 >> %s >>" % catalog,
                b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
                b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>",
                b"<< /Type /Sig /Filter /Adobe.PPKLite /SubFilter /adbe.pkcs7.detached "
                b"/ByteRange [0000000000 0000000000 0000000000 0000000000] /Contents <00112233> >>",
                b"<< /FT /Sig /T (Signature1) /V 4 0 R /Subtype /Widget >>",
                *rest,
            ]
        )
    )
    opens = file.index(b"<00112233>")
    closes = opens + len(b"<00112233>")
    ranges = b"[%010d %010d %010d %010d]" % (0, opens, closes, len(file) - closes)
    file = file.replace(b"[0000000000 0000000000 0000000000 0000000000]", ranges)
    previous = file.rindex(b"xref\n0 ")
    table = b""
    for number, body in update:
        table += b"%d 1\n%010d 00000 n \n" % (number, len(file))
        file += b"%d 0 obj\n" % number + body + b"\nendobj\n"
    size = max(5 + len(rest), *(number for number, _ in update)) + 1
    at = len(file)
    file += (
        b"xref\n%strailer\n<< /Size %d /Root 1 0 R /Prev %d >>\nstartxref\n%d\n%%%%EOF\n"
        % (table, size, previous, at)
    )
    return bytes(file)


def templates_holding_itself():
    """C05: a signed revision whose `/Templates` node is its own two kids, and an update after it."""
    return signed_then_updated(
        b"/Names << /Templates 6 0 R >>",
        [b"<< /Kids [6 0 R 6 0 R] >>"],
        [(3, b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>")],
    )


def kids_naming_the_next_thirty_times():
    """3235-C01: an added signature field over 30^8 paths of kids, in nine objects."""
    kids = [
        b"<< %s /Kids [%s] >>"
        % (b"/FT /Sig /T (a)" if number == 6 else b"", b"%d 0 R " % (number + 1) * 30)
        for number in range(6, 14)
    ]
    return signed_then_updated(b"", [], list(enumerate([*kids, b"<< >>"], 6)))


def shading(kind, coords):
    """A page painting one shading of type `kind` whose `/Coords` hold `coords`."""
    return page_of(
        b"/Resources << /Shading << /Sh 5 0 R >> >> /Contents 4 0 R",
        [
            stream(b"", b"/Sh sh"),
            b"<< /ShadingType %d /ColorSpace /DeviceRGB /Coords [%s] /Function "
            b"<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0] /C1 [1 1 1] /N 1 >> >>"
            % (kind, coords),
        ],
    )


def axial_coords_without_a_number():
    """3223-T01: four elements of which three are numbers (Table 79)."""
    return shading(2, b"0 0 null 1")


def radial_coords_without_a_number():
    """3223-T01: six elements of which five are numbers (Table 80)."""
    return shading(3, b"0 0 1 0 0 /x")


def alternating_property_list():
    """3211-I01: dictionaries and arrays nested in turn in a property list (section 14.6.2)."""
    return page_of(
        b"/Contents 4 0 R",
        [stream(b"/Filter /FlateDecode", zlib.compress(b"/P " + b"<</A[" * 200_000, 9))],
    )


SEEDS = {
    "page": [
        function_tree,
        inflating_profile,
        value_holding_itself,
        axial_coords_without_a_number,
        radial_coords_without_a_number,
        alternating_property_list,
    ],
    "document": [free_records],
    "signed_document": [templates_holding_itself, kids_naming_the_next_thirty_times],
    "edits": [value_holding_itself, deep_name, ink_holding_itself, thread_last_reply_first],
}


def main():
    target, directory = sys.argv[1], sys.argv[2]
    os.makedirs(directory, exist_ok=True)
    for seed in SEEDS[target]:
        with open(os.path.join(directory, f"{seed.__name__}.pdf"), "wb") as out:
            out.write(seed())


if __name__ == "__main__":
    main()
