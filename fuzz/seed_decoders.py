#!/usr/bin/env python3
"""Seed the fuzz targets whose input is text or a stream this script can build from nothing.

    python3 fuzz/seed_decoders.py <target> <dir> [<font>...]

`<target>` is one of:

    filters          each §7.4 filter's encoding of a few payloads, behind the five head bytes
                     `filters.rs` reads (the filter, then `/Predictor`, `/Colors`,
                     `/BitsPerComponent` and `/Columns`): a fuzzer does not invent an inflate
                     stream or an LZW code sequence that decodes (ADR 0742's lesson)
    geospatial_wkt   ISO 19162's Well Known Text, in the old `GEOGCS` and `PROJCS` forms and the
                     2019 `GEOGCRS` and `PROJCRS` ones
    iso_8601         the representations of ISO 8601's dates, times, zones and fractions, and the
                     near misses the reader refuses by name
    font_collection  each font named on the command line, wrapped as the one face of a `TrueType`
                     Collection (OpenType §ttcHeader), behind the two bytes `font_collection.rs`
                     reads: the face index and where in the file its name is looked for

Named by content, so a re-run adds nothing it already wrote.
"""

import base64
import hashlib
import os
import struct
import sys
import zlib

PAYLOADS = [
    b"",
    b"BT /F1 12 Tf 72 720 Td (Hello) Tj ET\n",
    bytes(range(256)) * 4,
    b"\x00" * 600,
    b"abababababababababababab" * 20,
]


def lzw(data, early):
    """§7.4.4.2's encoder: codes of nine to twelve bits, 256 clears the table, 257 ends the data."""
    out, bits, count = bytearray(), 0, 0

    def put(code, width):
        nonlocal bits, count
        bits = (bits << width) | code
        count += width
        while count >= 8:
            count -= 8
            out.append((bits >> count) & 0xFF)
        bits &= (1 << count) - 1

    table, width = {bytes([i]): i for i in range(256)}, 9
    put(256, width)
    held = b""
    for byte in data:
        grown = held + bytes([byte])
        if grown in table:
            held = grown
            continue
        put(table[held], width)
        table[grown] = len(table) + 2
        # Table 8's `/EarlyChange`: one gives the wider code a code sooner.
        if len(table) + 2 + early >= (1 << width) and width < 12:
            width += 1
        if len(table) + 2 >= 4095:
            put(256, width)
            table, width = {bytes([i]): i for i in range(256)}, 9
        held = bytes([byte])
    if held:
        put(table[held], width)
    put(257, width)
    if count:
        put(0, 8 - count)
    return bytes(out)


def run_length(data):
    """§7.4.5's encoder: literal runs of up to 128 bytes, repeats of up to 128, 128 ends the data."""
    out, at = bytearray(), 0
    while at < len(data):
        run = 1
        while at + run < len(data) and data[at + run] == data[at] and run < 128:
            run += 1
        if run > 1:
            out += bytes([257 - run, data[at]])
            at += run
        else:
            end = at + 1
            while end < len(data) and end - at < 128 and (end + 1 >= len(data) or data[end] != data[end + 1]):
                end += 1
            out += bytes([end - at - 1]) + data[at:end]
            at = end
    return bytes(out) + b"\x80"


def encodings(data):
    """Each filter's index in `filters.rs` and the data encoded under it."""
    raw = zlib.compressobj(wbits=-15)
    return [
        (0, zlib.compress(data)),
        (0, raw.compress(data) + raw.flush()),
        (1, lzw(data, 1)),
        (2, lzw(data, 0)),
        (3, data.hex().encode() + b">"),
        (4, base64.a85encode(data, adobe=True)),
        (5, run_length(data)),
    ]


# `/Predictor`, `/Colors`, `/BitsPerComponent`, `/Columns`: none, TIFF, and each PNG row filter.
PREDICTORS = [(1, 1, 8, 1), (2, 3, 8, 4), (12, 3, 8, 4), (15, 1, 8, 16), (2, 1, 16, 5), (11, 4, 4, 7)]

WKT = [
    'GEOGCS["WGS 84",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563]],PRIMEM["Greenwich",0],UNIT["degree",0.0174532925199433]]',
    'PROJCS["NAD83 / UTM zone 10N",GEOGCS["NAD83",DATUM["North_American_Datum_1983",SPHEROID["GRS 1980",6378137,298.257222101]],PRIMEM["Greenwich",0],UNIT["degree",0.0174532925199433]],PROJECTION["Transverse_Mercator"],PARAMETER["latitude_of_origin",0],PARAMETER["central_meridian",-123],PARAMETER["scale_factor",0.9996],PARAMETER["false_easting",500000],PARAMETER["false_northing",0],UNIT["metre",1],AUTHORITY["EPSG","26910"]]',
    'GEOGCRS["WGS 84",DATUM["World Geodetic System 1984",ELLIPSOID["WGS 84",6378137,298.257223563,LENGTHUNIT["metre",1]]],PRIMEM["Greenwich",0,ANGLEUNIT["degree",0.0174532925199433]],CS[ellipsoidal,2],AXIS["latitude",north,ORDER[1]],AXIS["longitude",east,ORDER[2]],ANGLEUNIT["degree",0.0174532925199433],ID["EPSG",4326]]',
    'PROJCRS["WGS 84 / Pseudo-Mercator",BASEGEODCRS["WGS 84",DATUM["World Geodetic System 1984",ELLIPSOID["WGS 84",6378137,298.257223563]]],CONVERSION["Popular Visualisation Pseudo-Mercator",METHOD["Popular Visualisation Pseudo Mercator"],PARAMETER["Latitude of natural origin",0],PARAMETER["Longitude of natural origin",0],PARAMETER["False easting",0],PARAMETER["False northing",0]],CS[Cartesian,2],AXIS["easting (X)",east],AXIS["northing (Y)",north],LENGTHUNIT["metre",1]]',
    'GEOGCS["a""b",DATUM["d",SPHEROID["s",6378137,0]],PRIMEM["P",0],UNIT["u",1]',
    'GEOGCS(["x",1e400,-,.5,0x10])',
    "[" * 40,
    '"unterminated',
    "",
]

DATES = [
    "2024", "2024-02", "2024-02-29", "20240229", "2024-W09-4", "2024-060", "2024060",
    "2024-02-29T13:45", "2024-02-29T13:45:30", "2024-02-29T13:45:30.123456", "2024-02-29T13:45:30,5Z",
    "2024-02-29T13:45:30+01:00", "2024-02-29T13:45:30-0530", "2024-02-29T13:45:30+01",
    "20240229T134530Z", "T13:45", "T134530", "13:45:30Z", "-0001", "+002024-02-29",
    "2024-13-01", "2024-02-30", "2024-02-29T25:00", "2024-02-29T24:00:00", "2024-02-29T13:60",
    "2024-02-29 13:45", "2024-02-29T13:45:30/2024-03-01", "R5/2024-02-29/P1D", "P1Y2M3DT4H5M6S",
    "D:20240229134530+01'00'", "", " 2024", "2024-", "Z", "+01:00", "-00:00",
]


def write(root, name_bytes, content):
    name = hashlib.sha256(content).hexdigest()[:20]
    with open(os.path.join(root, name), "wb") as seed:
        seed.write(content)


def collection(font):
    """A font as the one face of a collection: the header, then the font with every table offset moved by it."""
    if font[:4] == b"ttcf":
        return font
    if font[:4] not in (b"\x00\x01\x00\x00", b"OTTO", b"true"):
        return None
    tables = struct.unpack(">H", font[4:6])[0]
    shift = 16
    out = bytearray(b"ttcf" + struct.pack(">HHII", 1, 0, 1, shift))
    out += font[:12]
    for at in range(12, 12 + 16 * tables, 16):
        tag, checksum, offset, length = struct.unpack(">4sIII", font[at : at + 16])
        out += struct.pack(">4sIII", tag, checksum, offset + shift, length)
    out += font[12 + 16 * tables :]
    return bytes(out)


def main():
    target, root = sys.argv[1], sys.argv[2]
    os.makedirs(root, exist_ok=True)
    if target == "filters":
        for data in PAYLOADS:
            for index, encoded in encodings(data):
                for predictor, colors, bits, columns in PREDICTORS:
                    head = bytes([index, predictor, colors, bits, columns])
                    write(root, head, head + encoded)
    elif target == "geospatial_wkt":
        for text in WKT:
            write(root, text, text.encode())
    elif target == "iso_8601":
        for text in DATES:
            write(root, text, text.encode())
    elif target == "font_collection":
        for path in sys.argv[3:]:
            with open(path, "rb") as font:
                wrapped = collection(font.read())
            if wrapped is not None:
                for head in (b"\x00\x00", b"\x01\x10"):
                    write(root, head, head + wrapped)
    else:
        sys.exit(f"seed_decoders.py: no recipe for {target}")


main()
