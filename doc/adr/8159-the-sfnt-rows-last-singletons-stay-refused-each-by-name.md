# 8159 — The sfnt row's last singletons stay refused, each by name

Session 2994. Status: **accepted**; no code changes. The refusals are `pdf_font::sfnt_conformance`'s
`NotFollowed::Departs` as they stand. Context: ADRs 1411, 7679, 8110. Clauses: ISO 19005-2 section
6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124). The OpenType specification
1.9.1's `cmap` and `maxp` pages, read online on 2026-12-16 and quoted inline below.

## Each, and its decision

- **`issue7544`, a format 6 subtable shorter than its entries.** The (1, 0) subtable states
  `entryCount` 256. Its `length` (38) and the `cmap` table both end after 14 entries. OpenType gives
  `glyphIdArray[entryCount]` as the "Array of glyph index values for character codes in the range",
  so 242 codes are stated to have glyphs the bytes do not hold. Writing `entryCount` as 14 would send
  those codes to glyph 0, which would be a choice. Leaving the subtable out was considered and not taken: the font is a
  CIDFontType2 whose `/CIDToGIDMap` stream means no PDF reader consults this `cmap`, and Table 124
  does not list `cmap` for a `/FontFile2`, but the program "shall conform to the TrueType Reference
  Manual", which has a font hold one, and dropping it would also drop the 14 mappings that are
  stated. Refused, as ADR 7679 refused it.
- **`recursiveCompositGlyf`, `maxp` version 0.5 over `glyf`.** OpenType: "Fonts with TrueType outlines
  must use Version 1.0 of this table, where all data is required." The program has no `fpgm`, `prep`
  or `cvt `, so most of version 1.0's fields could be derived. But glyph 2 is a composite of glyphs 1
  and 2, a cycle (ADR 1411), so `maxComponentDepth` has no value and the glyph draws whatever depth
  a rasteriser stops at. Refused by both names.
- **`498264`, a directory ending inside itself at byte 126.** Every font stream in the file is
  `FlateDecode` data that decodes only in part: 0 to 250 bytes of programs whose `/Length1` is 9 036
  to 46 900. That is the front of a program, as with `435321` (ADR 8110). Refused, as the converter's
  partial-decode remedy already names the stream.
- **`435321` stays refused.** Nothing read this round reaches a program cut off after 3 373 of its
  10 276 bytes.
