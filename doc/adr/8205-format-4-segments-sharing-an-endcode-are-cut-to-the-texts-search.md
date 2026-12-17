# 8205 — Format 4 segments sharing an endCode are cut to the text's search, for drawing and for the archive

Session 3000. Status: **accepted, built**. Builds ADR 8158's Decision. Context: ADRs 5109, 7678,
8045, 8158. Clauses: ISO 32000-2 §9.9 (Table 124); ISO 19005-2 section 6.2.11.2; ISO 19005-4
section 6.2.10.2. The OpenType specification 1.9.1's `cmap` page, format 4.

## What is built

One construction, `crates/pdf-font/src/cmap_search.rs`, serves both readers:

- **The text's search** (`text_search`): "the first endCode that is greater than or equal to the
  character code"; a `startCode` after the code gives the missing glyph; the `glyphIdArray` word
  is the text's address `*(idRangeOffset[i]/2 + (c - startCode[i]) + &idRangeOffset[i])`.
- **The restatement** (`searched_subtable`): each segment cut to `[max(startCode, previous
  endCode + 1), endCode]`, a segment with no such code left out, every non-zero `idRangeOffset`
  counted again so it reaches the same word, `glyphIdArray` copied whole, the search fields derived
  from the new count, `reservedPad` zero. The subtables after it in `cmap` move up by the bytes the
  left-out segments held, and their records' offsets with them.
- **The proof** (`first_code_searched_otherwise`): every code 0 to 0xFFFF asked of the source by
  the text's search and of the restatement through `read-fonts`; one answered otherwise refuses.

**Drawing** takes it as a loader repair, `font/sfnt-cmap-search`, after the order repair (ADR
5109), so every reader of the program — `skrifa`'s character map and the code table's tiers —
reads the text's answer. **The archive** takes it where the judge found `CmapFault::Order(4)` in
the subtable, and refuses by name, `NotFollowed::CmapSearchDraws`, where the proof fails.

## What is not

- `endCode`s that decrease: the order the search walks is itself in question there; the order
  repair or the program's refusal answers it, as before.
- An `idRangeOffset` whose words would lie in the arrays or past the subtable's `length`: not
  counted again (no layout is chosen for it).
- In the archive, a subtable with a cut `length` (ADR 7886) or a terminal written (ADR 8045) at or
  after a searched one: those are proved at their own places, which the restatement would move, so
  the program stays refused by name.
- Overlap whose `endCode`s strictly increase is restated for drawing, but the judge does not name
  it a departure, so the archive copies such a program unchanged.

## Measured

`issue3025.pdf`, object 933: converts at both parts of `as-if-printed`; veraPDF passes both
outputs (2b, 4). The written (3, 1) subtable has 22 segments, segment 3 cut to 0x90–0x90.
