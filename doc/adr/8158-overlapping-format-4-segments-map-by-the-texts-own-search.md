# 8158 — Overlapping format 4 segments map by the text's own search

Session 2994. Status: **accepted, not built**. The program stays refused by
`NotFollowed::Departs` (`CmapFault::Order(4)`) until the restatement below exists. Context: ADRs
7678, 7886, 8045. Clauses: ISO 19005-2 section 6.2.11.2; ISO 19005-4 section 6.2.10.2; ISO 32000-2
§9.9 (Table 124). The OpenType specification 1.9.1's `cmap` page, read online on 2026-12-16 and
quoted inline below.

## The question

`issue3025.pdf`'s program (object 933, `APS-C-DV-Priyanka-Bold`) has a (3, 1) format 4 subtable of
23 segments. Three of them overlap: 2 is 0x8D–0x8F, 3 is 0x8F–0x90 and 4 is 0x90–0x90. Segments 3
and 4 also share the `endCode` 0x90. The segments give 0x8F glyph 109 (segment 2) or 224 (segment
3), and 0x90 glyph 110 (segment 3) or 225 (segment 4). The program's (1, 0) format 0 subtable maps
0x8F to 109 and 0x90 to 110.

## What the text says

- "The segments are sorted in order of increasing endCode values" — two equal `endCode`s are not.
- The text states the lookup: "You search for the first endCode that is greater than or equal to the
  character code you want to map. If the corresponding startCode is less than or equal to the
  character code, then you use the corresponding idDelta and idRangeOffset to map the character code
  to a glyph index (otherwise, the missingGlyph is returned)."

That search decides every code: 0x8F goes to segment 2 (109) and 0x90 to segment 3 (110), matching
the format 0 subtable. Segment 4, and segment 3's 0x8F, are never reached. `read-fonts` instead
binary-searches for a segment whose range contains the code, and maps 0x90 through segment 4 to
glyph 225: a reader departure, as in ADR 8157.

## Decision

**Restate by the text's search, choosing nothing.** Each segment is cut to the codes the search
reaches it for. A segment that is reached for no code is left out, and every `idRangeOffset` is
counted again from its new place. Every code of the 16 bits is asked before (by the text's search)
and after (through `read-fonts`), and a code that differs refuses the restatement. The code table's
format 4 reading takes the text's search too, wherever a page reaches such a code. Neither is built
this round. They are the next work on the sfnt row, and until then the program is refused by name,
as it was.
