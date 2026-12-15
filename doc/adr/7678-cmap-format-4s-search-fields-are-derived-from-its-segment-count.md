# 7678 — `cmap` format 4's search fields are derived from its segment count

Session 2934. Status: **accepted**, built in `crates/pdf-font/src/sfnt_followed.rs`
(`pdf_font::sfnt_conformance::with_format_followed`), answered at the converter by
`crates/pdf-archive-convert/src/sfnt_format.rs` under the rewrite `sfnt-font-format-followed`. Context: ADR
7429 (the judge), ADR 7557 (the directory's own search fields derived), ADR 7622 (`cmap`'s records sorted).
Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2 §9.9 (Table 124) and
§9.6.5.4. The `cmap` pages of the TrueType Reference Manual's chapter 6 and of the OpenType specification
1.9.1, read on their sites and paraphrased (`doc/third-party-data.md`).

## The question

Of the nine pdf.js files a profile whose program stops first on a `cmap` format 4 subtable (round 2927
counted eight; `ThuluthFeatures`' (1, 4) subtable is the ninth), three stop on
`searchRange`, `entrySelector` and `rangeShift` stated otherwise than the segment count derives them; five
on a segment's `idRangeOffset` reaching past the subtable; one on segments out of order or overlapping. Is
any of them restated without inventing a value?

## What the texts say

- **Both `cmap` pages** define format 4's three search fields from `segCountX2` alone: twice the largest
  power of two not above the segment count, its logarithm, and `segCountX2` less the first — as the font
  directory's three are defined from the table count, which ADR 7557 derives.
- **A segment's `idRangeOffset`** counts from the field itself into `glyphIdArray`; both texts have the
  glyph index read there, and neither says what a reader does with an offset past the subtable.
- **The segments** are sorted by `endCode`; neither text says which of two overlapping segments a code
  takes.

## Decision

**The search fields are derived.** They state nothing the segments do not: each is a function of
`segCountX2`, which stays the producer's. They are aids to a binary search, and no reader this tree draws
with reads them (`read-fonts`' format 4 lookup searches `endCode` itself). So they are written where the
judge found them departing, at the subtable's own place — a subtable two records share is written once —
and every other byte of `cmap` is proved the source's, with the records sorted where ADR 7622 sorts them.

**An `idRangeOffset` past the subtable is refused by name.** The glyph a code in that segment reaches is
not in the subtable; whatever a reader takes there (the bytes of the next subtable, of the next table, or
glyph 0) is the reader's, and choosing one would choose the glyph drawn.

**Segments out of order or overlapping are refused by name.** Which segment a code takes depends on how a
reader searches; a re-sort or a cut would choose it.

## Consequences

- `issue7507`, `issue8234` and `issue8707` are restated at their format 4 subtable; what each departs in
  next is judged as before.
- Reopened by a text saying what a reader does with an offset past the subtable or with overlapping
  segments.
