# 2994 — A point flag's reserved bit 7 cleared, and the sfnt row's last singletons read

2026-12-16, `pdf-viewer-lane4`, `round-2994` (`main` at 304972842), a normal round (lane 4). ADRs 8157,
8158, 8159; no question.

- **ADR 8157, `issue19182`.** Both MingLiU programs set a simple glyph's point flag bit 7 (object 23
  in glyph 0, object 31 in 264 glyphs, all on-curve points). OpenType's `glyf` page: "Bit 7 is
  reserved: set to zero." ADR 7679 refused them on the premise that `read-fonts` reads the bit as
  cubic. It does not here: its point reader masks flags to `ON_CURVE` without the `spec_next`
  feature, which no crate enables. Five glyphs drawn from the source and from a cleared copy were
  identical, and a trial reader change moved 0 of `raster_golden`'s 974 lines, so the viewer is
  unchanged. The judge now records each bit-7 flag byte, and the restatement clears exactly those
  bits, proves `glyf` byte for byte and draws every glyph alike. `issue19182` converts at both parts
  of `as-if-printed`, and veraPDF passes both outputs (2b, 4).
- **ADR 8158, `issue3025`, accepted, not built.** Format 4 segments 0x8D–0x8F, 0x8F–0x90 and
  0x90–0x90 overlap. OpenType's search ("the first endCode that is greater than or equal to the
  character code") maps 0x8F to glyph 109 and 0x90 to 110, as the format 0 subtable does.
  `read-fonts`' binary search maps 0x90 to 225. Decided: restate by the text's search and read the
  code table by it too. The program stays refused by name until that is built.
- **ADR 8159, refusals that stand.** `issue7544`: format 6 `entryCount` 256 over 14 entries. Writing
  it as 14 would choose glyph 0 for 242 codes, and dropping the `cmap` of a CIDFontType2 was
  considered and not taken. `recursiveCompositGlyf`: `maxp` 0.5 plus a composite cycle.
  `498264`: every font stream decodes only in part, which is 435321's shape. **`435321` stays
  refused**: nothing read here reaches it.
- **`rewrite.rs`**: the `SfntFontFormatFollowed` doc comment and report sentence name everything
  the restatement writes (ADRs 7621, 7622, 7677, 7678, 7886, 7909, 8045, 8078, 8110, 8111, 8157). The
  teaching walk's *The whole walk* and *Stage 3* were re-read whole and needed no correction; both
  are stamped.
- **Corpus**: `issue19182` leaves the sfnt row at both parts of `as-if-printed`. No baseline run was
  made on a shared machine; the gate run's corpora below are the measure. Ledger §9.9: note only,
  implemented → implemented. Audit files: none.
- Left, in order: ADR 8158's restatement and code-table reading; the `cmap` question for a
  CIDFontType2 that never reads it (ADR 8159), if the owner wants it argued.

**Gates.** `final.sh` on the final source (stamp 00f6fa12c539869c, equal at start and end): fmt 0, clippy 0,
bins 0, windows 0, nextest 0 (10 045 passed), audit-diff 0 (failed 0, expected 0), doc 0, gates bins 0,
`pdf-model` corpus 0, raster_golden 0, drawn_while_read 101 (`bug1771477` read in pieces, at load
averages near 90), rerun alone on the same source: 0; archive validator corpus 0, archive corpus 0;
conformance 100, failing only on this paragraph's placeholder; rerun alone after it was written: 0, 559 of 559.
