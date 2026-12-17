# Q2501 — Does a CIDFontType2's `cmap` that no reader consults stay refused, or get restated?

Source: round 3000; ADR 8159.
Status: **open** — answered when `A2501-does-a-cidfonttype2s-cmap-no-reader-consults-stay-refused-or-get-restated.md` exists beside this file.

## What the rounds found

`issue7544.pdf`'s embedded TrueType program has a (1, 0) format 6 `cmap` subtable that states
`entryCount` 256. Its `length` (38) and the `cmap` table both end after 14 entries. OpenType's
`cmap` page gives `glyphIdArray[entryCount]` as the "Array of glyph index values for character
codes in the range", so the subtable states glyphs for 242 codes that the bytes do not hold. The
sfnt row (ISO 19005-2 section 6.2.11.2, ISO 19005-4 section 6.2.10.2) refuses the program by name,
and ADR 8159 kept that refusal.

The font is a CIDFontType2 with a `/CIDToGIDMap` stream. ISO 32000-2 Table 115 has that stream map
CIDs to glyph indices, so no PDF reader looks up a glyph through this `cmap`. Table 124 does not list
`cmap` among the tables a `/FontFile2` needs, but §9.9 has the program conform to the TrueType
Reference Manual, and the Manual has a font hold a `cmap`. The viewer draws the page the same
whichever answer is given, because it reads glyphs through `/CIDToGIDMap`.

## The ask

**For a CIDFontType2 whose `/CIDToGIDMap` is a stream, and whose only departure is a `cmap`
subtable stating entries its bytes do not hold, is the program (a) still refused, (b) restated
with `entryCount` written as the entries held, or (c) restated with that subtable left out?**

What each would build:

- **(a) Refused.** Nothing is built. `issue7544` stays on the sfnt row, refused by name, as now.
- **(b) `entryCount` written as the entries held.** The restatement (`pdf_font::sfnt_conformance`'s
  `with_format_followed`, together with a fact only the converter has, that the font is a
  CIDFontType2 with a stream `/CIDToGIDMap`) writes `entryCount` as 14 and `length` to match.
  It proves that the 14 stated mappings read alike through `read-fonts`. Codes 14 to 255 then reach
  no glyph, so the program states nothing for 242 codes it used to state something for. That is a
  value this tree chooses, even though no reader of this PDF reads it. A new `NotFollowed` variant
  would refuse every other font with the same shape (a simple font, or a CIDFontType2 with
  `/Identity`).
- **(c) The subtable left out.** As in (b), only for that font kind. The (1, 0) record and its
  subtable are dropped, the other subtables move up, and the `cmap` keeps whatever else it holds.
  If the subtable is the only one, `cmap` keeps no subtable, and the Manual's requirement that a
  font have one is then the question. The 14 stated mappings are lost.

*Recommendation: (a), hold.* (b) and (c) each write a value the program never stated, and
the only reason for doing so is that no reader looks there. ADR 8159 already weighed that and
did not take it. If the owner wants the file converted, (b) loses less than (c).
