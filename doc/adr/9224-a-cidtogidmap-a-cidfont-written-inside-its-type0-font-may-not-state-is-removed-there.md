# 9224 — A `/CIDToGIDMap` a `CIDFont` written inside its Type 0 font may not state is removed there

Status: accepted. Session 3128. Extends ADR 5869 the way ADRs 2432 and 2722 extended `cid-to-gid-map-present`.
Clauses: ISO 19005-2 section 6.2.11.2; ISO 32000-1:2008 Table 117; ISO 32000-2 §9.7.4.2, §9.7.6.1.

## The question

`bug1669099.pdf` writes its `CIDFontType0` (an OCR-A CFF program) directly in the Type 0 font's `/DescendantFonts`
array, as §9.7.6.1 allows, and states `/CIDToGIDMap /Identity`, which Table 117 permits only in a Type 2 `CIDFont`
with an embedded program. ADR 5869 removes the entry from a `CIDFont` that is an object of its own; this one was
refused because the row reports a direct font at no object (ADR 2413).

## The answer

Where the dictionary is written does not change what its entry selects. §9.7.4.2 has a `CIDFontType0` over a program
with no `CIDFont` operators use its CIDs as glyph indices, and over a CID-keyed one select through the charset; in
neither does a map take part, and `Identity` restates the first. So the entry goes wherever the `CIDFont` is written,
under ADR 5869's conditions, but for a map stream: its rekeyed program (ADR 3446) is named by the `CIDFont`'s own
object, which a direct one has not.

`pdf_archive::direct_cid_fonts_stating_a_cid_to_gid_map_not_permitted` lists each holder, by the predicate the row
itself uses; the converter removes the entry from every direct `CIDFont` inside each holder, and the number removed
must equal the findings at no object, or the row is refused whole.

## The proof

A copy of `bug1669099` with only that entry removed renders byte-equal to the source at 150 and 300 dpi. Converted
with `interactive-behaviour` authorised (its widgets' actions), it passes veraPDF at 2b. The test
`a_direct_cid_font_type0_loses_its_identity_map_where_it_is_written` draws each CID's outline before and after.
