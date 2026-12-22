#!/usr/bin/env python3
"""Seed a font target with programs written to cost out of all proportion to their size.

    python3 fuzz/seed_hostile_fonts.py <target> <directory>

A font's offsets, counts and brackets are its own to state, so a few kilobytes can name one
structure a thousand times over, or nest a construction as deep as they are long. No producer
writes such a program, so no corpus holds one, and libFuzzer finds none from the programs a corpus
does hold: the shape is an agreement between a directory and what it names. Each program here is
the small form of one `crates/pdf-font/src/hostile_cost_tests.rs` holds the readers to the cost
of (ADRs 9559 to 9563), in the framing of the target that reaches its reader.
"""

import os
import struct
import sys


def short(value):
    return struct.pack(">H", value)


def long(value):
    return struct.pack(">I", value & 0xFFFFFFFF)


# The sfnt programs.


def tag(index):
    return bytes(ord("a") + index // 26**place % 26 for place in (3, 2, 1, 0))


def sfnt(records, body, scaler=b"\0\1\0\0"):
    """A directory of (tag, offset, length), its search fields and checksums zero, and `body`."""
    out = scaler + short(len(records)) + bytes(6)
    for name, at, length in records:
        out += name + bytes(4) + long(at) + long(length)
    return out + body


def tables(held, scaler=b"\0\1\0\0"):
    """An sfnt program of `held`, each table on a boundary of four bytes."""
    at, records, body = 12 + 16 * len(held), [], b""
    for name, data in sorted(held.items()):
        records.append((name, at + len(body), len(data)))
        body += data + bytes(-len(data) % 4)
    return sfnt(records, body, scaler)


def one_end(segments):
    """A format 4 subtable whose segments all end at 0xFFFE, and the 0xFFFF segment."""
    count = segments + 1
    head = b"".join(map(short, (4, 16 + 8 * count, 0, 2 * count, 0, 0, 0)))

    def array(each, last):
        return short(each) * segments + short(last)

    return head + array(0xFFFE, 0xFFFF) + bytes(2) + array(0, 0xFFFF) + array(1, 1) + array(0, 0)


def cmap(subtables):
    at, records = 4 + 8 * len(subtables), b""
    for index, subtable in enumerate(subtables):
        records += short(3) + short(index) + long(at)
        at += len(subtable)
    return bytes(2) + short(len(subtables)) + records + b"".join(subtables)


def sfnt_programs():
    yield "segments-of-one-end", tables({b"cmap": cmap([one_end(3000)])})
    yield "many-subtables-of-one-end", tables({b"cmap": cmap([one_end(40)] * 40)})
    # Offsets a byte apart, so that no two records name one subtable.
    records = 2000
    crowded = bytes(2) + short(records)
    crowded += b"".join(b"\0\3\0\1" + long(4 + 8 * records + n) for n in range(records))
    yield "cmap-records", tables({b"cmap": crowded + bytes(records + 1)})
    at = 12 + 16 * 300
    yield "overlapping-records", sfnt([(tag(n), at, 4000) for n in range(300)], bytes(4000))
    yield "empty-records", sfnt([(tag(n), 12 + 16 * 2000, 0) for n in range(2000)], b"")


# The Type 1 programs, unencrypted charstrings (section 5.12's negative `lenIV`) under `eexec`.


def eexec(plain):
    key, out = 55665, bytearray()
    for byte in b"seed" + plain:
        byte ^= key >> 8
        out.append(byte)
        key = ((byte + key) * 52845 + 22719) & 0xFFFF
    return bytes(out)


def number(value):
    if -107 <= value <= 107:
        return bytes([value + 139])
    if 108 <= value <= 1131:
        value -= 108
        return bytes([247 + (value >> 8), value & 0xFF])
    return b"\xff" + long(value)


def type1(clear, private):
    header = b"%!PS-AdobeFont-1.0: Hostile\n" + clear + b"\ncurrentfile eexec\n"
    trailer = b"\n" + (b"0" * 64 + b"\n") * 8 + b"cleartomark\n"
    return header + eexec(private) + trailer


def private_of(subrs, charstrings):
    def entry(prefix, body, end):
        return prefix + str(len(body)).encode() + b" RD " + body + end

    out = b"dup /Private 8 dict dup begin\n/lenIV -1 def\n"
    out += b"/Subrs %d array\n" % len(subrs)
    for index, body in enumerate(subrs):
        out += entry(b"dup %d " % index, body, b" NP\n")
    out += b"ND\n2 index /CharStrings %d dict dup begin\n" % len(charstrings)
    for name, body in charstrings:
        out += entry(b"/%s " % name, body, b" ND\n")
    return out + b"end\nend\nmark currentfile closefile\n"


FONT = (
    b"11 dict begin\n/FontType 1 def\n/PaintType 0 def\n/FontName /Hostile def\n"
    b"/FontMatrix [0.001 0 0 0.001 0 0] readonly def\n/FontBBox {0 0 1000 1000} readonly def\n"
    b"/Encoding StandardEncoding def\ncurrentdict end"
)
HSBW = number(0) + number(500) + b"\x0d"


def type1_programs():
    glyph = [(b".notdef", HSBW + b"\x0e")]
    for name, unit, count in (
        ("nested-arrays", b"1 array dup 0 ", 3000),
        ("open-procedures", b"/a { ", 3000),
        ("open-arrays", b"/a [ ", 3000),
        ("open-loops", b"0 1 2 { ", 3000),
        ("readstrings", b"readstring ", 3000),
    ):
        yield name, type1(b"/Subrs " + unit * count, private_of([], glyph))
    # Each entry ends by calling the next, and the last finishes the glyph.
    chain = [number(n + 1) + b"\x0a" for n in range(400)] + [b"\x0e"]
    yield "chained-subrs", type1(FONT, private_of(chain, glyph))
    accented = HSBW + b"".join(map(number, (0, 0, 0, 101, 194))) + b"\x0c\x06"
    glyphs = glyph + [(b"e", HSBW + b"\x0e"), (b"acute", HSBW + b"\x0e")]
    glyphs += [(b"g%d" % n, accented) for n in range(300)]
    yield "accented-glyphs", type1(FONT, private_of([], glyphs))
    yield "departures", type1(FONT, private_of([], [(b"n" * 2000, HSBW + b"\x05" * 300)]))


# The CFF programs.


def index(items):
    if not items:
        return bytes(2)
    out, offset = short(len(items)) + b"\4" + long(1), 1
    for item in items:
        offset += len(item)
        out += long(offset)
    return out + b"".join(items)


def int5(value):
    return b"\x1d" + long(value)


def compact(fonts, glyphs, privates, after=b""):
    """A name-keyed set of `fonts` fonts sharing one `CharStrings` INDEX and one Private DICT, or,
    where `fonts` is 0, a CID-keyed font of a Font DICT for each (size, offset) of `privates`'
    second item, its offsets from the first item's first byte."""
    data, located = privates
    count = max(fonts, 1)
    names, strings = index([b"F"] * count), index([b"Adobe", b"Identity"])
    charstrings = index(glyphs)
    charset = b"\2" + short(1) + short(max(len(glyphs) - 2, 0))
    select = b"\3" + short(1) + short(0) + b"\0" + short(len(glyphs))
    top_length = 17 if fonts else 43
    at = 4 + len(names) + len(index([bytes(top_length)] * count)) + len(strings) + 2
    select_at = at + len(charset)
    charstrings_at = select_at + len(select)
    data_at = charstrings_at + len(charstrings)
    dicts = [int5(size) + int5(data_at + offset) + b"\x12" for size, offset in located]
    if fonts:
        top, dicts = int5(charstrings_at) + b"\x11" + dicts[0], None
    else:
        top = int5(391) + int5(392) + int5(0) + b"\x0c\x1e" + int5(at) + b"\x0f"
        top += int5(select_at) + b"\x0c\x25" + int5(charstrings_at) + b"\x11"
        top += int5(data_at + len(data) + len(after)) + b"\x0c\x24"
    assert len(top) == top_length
    out = b"\1\0\4\4" + names + index([top] * count) + strings + bytes(2)
    out += charset + select + charstrings + data + after
    return out if dicts is None else out + index(dicts)


def compact_programs():
    end = b"\x0e"
    subrs = int5(6) + b"\x13"
    yield "shared-subrs", compact(0, [end] * 2, (subrs, [(6, 0)] * 300), index([b""] * 300))
    yield "shared-charstrings", compact(300, [end] * 300, (b"", [(0, 0)]))
    width = bytes([139, 10])
    yield "long-private", compact(0, [end, end * 2] + [end] * 300, (width * 2000, [(4000, 0)]))
    yield "long-private-by-name", compact(1, [end] * 300, (width * 2000, [(4000, 0)]))
    sizes = [(4000 - 2 * n, 0) for n in range(300)]
    yield "overlapping-privates", compact(0, [end] * 2, (width * 2000, sizes))
    own = b"".join(int5(6 * 300 + n - 6 * n) + b"\x13" for n in range(300))
    places = [(6, 6 * n) for n in range(300)]
    yield "overlapping-subrs", compact(0, [end], (own, places), b"\1" * 700)


def embedded_faces():
    """A CID-keyed face whose licence forbids subsetting, shown at every glyph a seed can name."""
    face = compact(0, [b"\x0e"] * 300, (bytes([139, 10]) * 2000, [(4000, 0)]))
    os2 = short(4) + bytes(6) + short(0x0100) + bytes(68)
    held = {b"CFF ": face, b"OS/2": os2, b"cmap": bytes(4), b"head": bytes(54)}
    glyphs = b"".join(map(short, range(63)))
    yield "whole-cid-keyed-face", bytes([63]) + glyphs + tables(held, b"OTTO")


# Each target's framing: the request bytes it reads before the program.
TARGETS = {
    "sfnt": (b"", sfnt_programs),
    "sfnt_conformance": (b"", sfnt_programs),
    "type1_conformance": (bytes([1, 8]), type1_programs),
    "type1_program": (bytes(2), type1_programs),
    "type1_write": (bytes([8, 1]), type1_programs),
    "cff_conformance": (bytes(3), compact_programs),
    "cff_write": (bytes([8, 1, 1]), compact_programs),
    "embed": (b"", embedded_faces),
}


def main(argv):
    if len(argv) != 3 or argv[1] not in TARGETS:
        sys.exit(__doc__)
    request, programs = TARGETS[argv[1]]
    os.makedirs(argv[2], exist_ok=True)
    for name, program in programs():
        with open(os.path.join(argv[2], f"hostile-{name}"), "wb") as seed:
            seed.write(request + program)


main(sys.argv)
