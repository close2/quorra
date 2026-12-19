# 3072 — A pattern or shading name nothing defines paints the nothing this reader painted

2026-12-19, `pdf-viewer-lane4`, `round-3072` (`main` at 2fa9cd6d3), a normal round (lane 4). ADR 8773.

- **What this reader draws.** A `scn`/`SCN` naming nothing in a `Pattern` space: `Interpreter::pattern`
  notes the miss and `set_colour` leaves no pattern in force, so the paint is §8.6.8's initial value,
  "a pattern object that causes nothing to be painted". An `sh` naming nothing: `paint_shading`
  notes the miss and paints nothing. The archive survey looks a pattern up only where its own space
  record says `Pattern`, so no other space reaches the row.
- **The conversion (ADR 8773).** The name is defined as a tiling pattern whose cell marks nothing
  (a one-unit `/BBox`, steps of one, an empty stream: not a box of no area, which this reader paints as
  a pixel, and not a zero step, which it refuses), or as a type 4 mesh with no vertex in a `CalGray`
  (no device space, so no output intent is owed). One object each per document, `content-as-drawn`
  as ADR 8733's colour space. ADR 8733's flag `colour_spaces_as_drawn` is now `defined_as_drawn`
  and covers all three categories. ADR 2500's refused categories are empty.
- **Tests.** `a_pattern_or_a_shading_nothing_defines_paints_the_nothing_the_reader_painted` replaces
  the refused-categories test: both targets, unauthorised then authorised, output conforms, the name
  resolves to `PatternType 1` / `ShadingType 4`, dark pixels equal over a dark square. It fails with each
  branch planted out: the `Pattern` definition, the `Shading` definition, the flag for those two.
- **Witnesses.** No document in the veraPDF corpus, pdf.js or `doc/corpora` is refused on
  `graphics/named-resources-are-defined` before or after. Two synthetic sources (a fill and a stroke
  under `/Nope scn`/`SCN`, a `/Nope sh`, each over a dark square) convert at 2b and 4 under `as-shown`
  and `as-if-printed` (exit 0). veraPDF 1.30.3: each source fails 6.2.2-3 at part 4; all eight outputs pass.
- **The refusal census** (`archive_corpus` on `main`'s source, the three corpora): after the
  owner-held rows (JPEG 2000, CID > 65535, destination profile, write mode), the largest `not-built-yet`
  group is `fonts/type1-programs-follow-their-format`, 17 files: ADR 8023's singletons and the
  `BlueScale` group of 8: a priced proposal in `doc/todo/72` section 4 (a `pdf-font` change owes `pdf-model`'s
  walks). This reader draws Type 1 unhinted, so a section 5.6 `BlueScale` draws what it drew: `content-as-drawn`.
- **Corpus.** Walks before (source stashed) and after were identical, sorted, but both ran a stale
  `gates` sandbox worker (trap 10); the gate run rebuilt it and converts more, on font and photographed-page
  rows only. No run has a `named-resources` row.
- Ledger: no row changed (§8.6.8, §8.7.3.1, §8.7.3.2, §8.7.4.2, §8.7.4.5.5 and §8.6.5.2 are `implemented`).
  Teaching: `how-a-document-becomes-pdfa.md`'s The whole walk and Stages 2, 3 and 5 re-read whole;
  Stages 2 and 3 name the pattern and shading (ADR 8773). All four stamped. Audit files: none.

**Gates.** `final.sh` on the final source (stamps equal at both ends), `-p` set `pdf-archive-convert` and
its 14 reverse dependencies: fmt 0, clippy 0, bins 0, windows 0, nextest 0 (3733 passed, 45 skipped),
audit-diff 0 (0 failed, 0 expected), doc 0, conformance 100 (this paragraph's placeholder alone, 562 of 563),
`gates_bins` 0, the archive corpus 0, fuzz 0. This paragraph and the corpus line changed after it;
conformance rerun on them alone: 563 passed.
