# 9902 — A redrawn font is one CID-keyed font, whatever the source was

Status: accepted, 2026-12-23; built in `crates/pdf-archive-convert/src/redrawn/written.rs` and
`crates/pdf-font/src/drawn_program.rs`.
Context: ADR 9901; ADRs 5493 and 1286.

## The question

A font redrawn from outlines may have been simple or composite, in any of four program formats,
written horizontally or vertically. Each could be written again in its own kind.

## Decision

Every one is written as a Type 0 font over one `CIDFontType0` descendant, with a CID-keyed bare CFF
program (`CIDFontType0C`), the collection Adobe-Identity-0, and an embedded `CMap`.

1. **One glyph a code.** CID *n* is glyph *n*, and each code shown has a CID of its own. Two codes
   that drew one glyph at two widths are two copies of it, so a program's width and the dictionary's
   agree for each, as ISO 19005-2 section 6.2.11.5 asks.
2. **The `CMap` reads the source's own bytes.** Its codespace ranges are the code lengths the source
   showed, so no content stream is touched. A one-byte code 32 stays one byte long, and word spacing
   (ISO 32000-2 §9.3.3) falls where it fell.
3. **Outlines are written at the font's own scale without hints**, to 1/65 536 of a unit where a
   charstring needs it. Hints say how to meet a coarse grid for one rasteriser's program; those of a
   producer's program do not hold for its outlines moved to another format.
4. **Widths and vertical metrics are the file's**, `/W` and `/W2`, and the writing mode is stated by
   the `CMap` and its stream alike.
5. **Glyph 0 is an empty `.notdef`** and no code reaches it. Marks the source's `.notdef` drew belong
   to an ordinary glyph.
6. **The name is the source's behind a new subset tag** (§9.9.2). A font drawn from a stand-in face
   is not named for the face the file asked for: its shapes are not that face's.

## What was weighed

A simple font written as a simple font keeps its `/Encoding`, which some extraction tools read
before `/ToUnicode`. It needs a glyph name for every code, 256 codes at most, a second writer for
composite fonts, and a second proof. The one form serves every shape of ADR 9901's table, and
`/ToUnicode` carries the text in it.
