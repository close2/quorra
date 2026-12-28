# 10278 — A map written again keeps the count a range goes on with

> **Amended by ADR 10626**: a character counted on to is a loss of its own, `counted-character`.

Status: accepted, 2026-12-26. Context: ISO 32000-2 §9.10.3, ISO 19005-4 section 6.2.10.7; ADRs 2294, 3570, 8799, 10218, 10220; review
3340, finding C01. Amends ADR 10220, point 1. Code: `crates/pdf-font/src/tounicode.rs`, `crates/pdf-archive-convert/src/to_unicode.rs`,
`to_unicode/placeholders.rs`, `to_unicode/by_code.rs`, `font_maps/to_unicode.rs`, `redrawn/written.rs`. Tests:
`tests/archive/maps_written_again.rs`, `tests/archive/redrawn.rs`.

> **Extended by ADRs 10303 and 10304**.

## The question

A text layer often states one range, `<0000> <FFFF> <0000>`. §9.10.3 defines its first 256 codes and calls the result past them undefined.
This reader counts on there (ADR 10218), so the text is found and copied. Code 0 maps to U+0000, a placeholder, so at PDF/A-4 the map is
written again without it. ADR 10220 cut the rest at code 0x00FF, and every character past it was gone from the archive, with nothing said.

## Decision

**A range written again ends where the producer's ended.** The piece after a placeholder begins at a defined code and keeps the producer's
last code.

This was tried for a statement the producer did not make, which is what ADR 10220 forbids. There is none. The code and the last byte of the
destination move together, so the last byte reaches 255 at the same code as before. The codes up to it had a defined result and have the
same one. The codes past it were undefined and are undefined. No piece begins past that code, since its first value would then be defined.

What else writes a map from a reading, and has no producer's range to keep, states the count as an entry of its own: the codes from the last
defined one to the producer's last, with that last defined character. Its destination ends in the byte 255, so it defines the one code
that already had that value. This covers a damaged map written as it was read, a map joined with its base, a map gathered from every source,
and the map of a font drawn again.

The proof beside each asks both questions: the same defined characters, and the same count from the same places. A map that counts to a
character the source did not is refused as one that counts to fewer.

## Not taken

- **Writing the counted characters out.** The archive would state what the producer left undefined. Whether it may is Q2839.
- **Leaving the producer's map alone.** Part 4 forbids the placeholder.

## What it costs

A count can only be stated from a defined code. Where that code is itself U+FEFF, a placeholder, no map holds the count, and ADR 10279 says
what is lost.
