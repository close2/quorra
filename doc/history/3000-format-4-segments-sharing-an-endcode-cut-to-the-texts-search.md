# 3000 — Format 4 segments sharing an endCode cut to the text's search, for drawing and the archive

2026-12-17, `pdf-viewer-lane4`, `round-3000` (`main` at 504af6313), a normal round (lane 4). ADR 8205;
Q2501.

- **ADR 8205 builds ADR 8158.** `crates/pdf-font/src/cmap_search.rs` holds OpenType's format 4
  search, "the first endCode that is greater than or equal to the character code"
  (`text_search`). It restates a subtable with each segment cut to the codes that search reaches
  it for, a segment reached for none left out, every `idRangeOffset` counted again, and the later
  subtables and their records moved up. Every 16-bit code is asked of the source by the text's
  search and of the result through `read-fonts`.
- **The archive** restates where the judge found `CmapFault::Order(4)`, refusing by name
  (`NotFollowed::CmapSearchDraws`) where a code differs. `issue3025` (object 933), refused before,
  converts at both parts of `as-if-printed`; veraPDF passes both outputs (2b, 4). Its (3, 1)
  subtable is written with 22 segments, segment 3 cut to 0x90–0x90.
- **Drawing** takes it as the loader repair `font/sfnt-cmap-search`, after the order repair (ADR
  5109). On a hand-made subtable, `read-fonts` maps 0x8F and 0x90 to 224 and 225, and the text's
  search and the repaired program through `skrifa` to 109 and 110. issue3025's page, rendered and
  looked at, matches poppler and reaches neither code; `raster_golden` moved 0 of 974 lines.
- **Q2501** sets out ADR 8159's `cmap` question for a CIDFontType2 that never reads it (`issue7544`):
  hold, write `entryCount` as the entries held, or leave the subtable out. Recommended: hold. It is
  not built.
- **Left out on purpose:** `endCode`s that decrease, an `idRangeOffset` reaching inside the arrays,
  and, in the archive, a cut `length` or a terminal at or after a searched subtable. All of these
  stay refused. The judge does not count overlap with strictly increasing `endCode`s as a
  departure, so the archive copies such a program unchanged; drawing reads it by the search.
- `rewrite.rs`'s `SfntFontFormatFollowed` comment and sentence name the cut. Teaching stages
  re-read whole, no correction, stamped: pdfa *The whole walk* and *Stage 3*, glyph *Stage 3*.
- Ledger §9.9: note, code and tests updated, implemented → implemented. Audit files: none.
- Left, in order: the owner's answer to Q2501; whether the judge should name overlap with strictly
  increasing `endCode`s.

**Gates.** `final.sh` (stamp d37c0290628428f0, equal at start and end): fmt, clippy, bins, windows,
fuzz, nextest (10 058 passed), audit-diff (failed 0, expected 0), doc, gates bins, `pdf-model`
corpus, raster_golden, drawn_while_read, both archive corpora: each 0; conformance 100, failing on
this placeholder and four `cmap_search.rs` findings (census markers, a reservation, a blockquote,
a doc path), then fixed. Recheck on the final source (cb6ff14a85f435ee, equal at both ends): fmt,
clippy, windows, `pdf-font` nextest (751 passed), doc: each 0; conformance 100 on the placeholder
alone. Conformance rerun alone after this paragraph: see the round's report.
