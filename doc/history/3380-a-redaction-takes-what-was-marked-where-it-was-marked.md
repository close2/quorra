# 3380 — A redaction takes away what was marked, where it was marked

2026-12-26, `pdf-viewer-lane4`, `round-3380` at `a2a8f2b65`. A build round on what a redaction and an insertion leave in a file.

- **3271-N3, held.** An image drawn twice lost at both placements what one was marked for. Images, masks and shadings now have a copy for
  each placement that asks for its own, as forms had ([ADR 10450](../adr/10450-an-object-drawn-twice-is-cut-at-the-placement-marked.md)).
  Which were cut for all placements: images, their masks, the data of shadings and shading patterns. A tiling cell and a Type 3 glyph's
  description are rewritten by nobody; what they draw is kept for them.
- **3251-L01 and L02, held, both by a failing test.** A shading pattern named through the page's resources under another placement, and one
  shading cut at two placements, showed what was marked or lost what was not. They are items of the same decision.
- **3231-S01, the other half, held.** The redaction reads `/Decode`, `/BBox`, a form's `/Matrix` and the dash as the page does
  ([ADR 10451](../adr/10451-the-redaction-reads-a-malformed-array-as-the-page-does.md)). The two places beside them are in `pdf-model`, and
  are mended. The converter's line in `sites.rs` was already right: refuted.
- **2500-W13, the other half, held.** An insertion stops at a page that is not among those carried, and the report names the page whose link
  lost its target ([ADR 10452](../adr/10452-an-insertion-stops-at-a-page-nobody-chose.md)). An insertion carries every page the incoming
  file lists, so such a page is one its tree no longer lists.
- **3185-L05, held.** Type 3 text in modes 4 to 7 is cut ([ADR 10453](../adr/10453-type-3-text-in-a-clipping-mode-is-cut.md)).
- **3251-L07, held.** A dropped `/Ref` is counted
  ([ADR 10455](../adr/10455-a-reference-dropped-from-a-structure-element-is-counted.md)).
- **2500-W15, held.** 2 002 occurrences of a glyph were 2 002 runs of its description, and are 2, one for each line width
  ([ADR 10454](../adr/10454-a-type-3-glyph-is-measured-once.md)).
- **The attack found one gap.** An original kept for a placement on a layer was not named in the report
  ([ADR 10456](../adr/10456-a-placement-on-a-layer-is-not-certain-to-be-seen.md)). An image marked at two placements left no samples, soft
  mask, alternate, metadata packet or earlier revision in any object of the written file.
- **Known and not mended.** A kept placement that a later mark covers whole is not named. A glyph under a new line width at every
  occurrence is measured at every one.
- **A fixture changed.** The bound on a stitching function's pieces was tested with 511 placements of one shading, which now meets the bound
  on copies first. The test paints the same pieces with one placement.
- **Also.** A link in `structure/hierarchy.rs` that did not resolve on the base is mended. Stage 1 of *How text is selected and copied* was
  read again whole; nothing in it had changed. Q2876 and ADR 10457 are unused.

**Gates.** On the final tree, exit 0: the engine's tests, the fuzz targets' build, the documentation, `fixed_documents`, `corpus`, `writer_corpus`,
`merge_corpus`, `optimize_corpus`, `launch_path` (48 figures, 0 outside), and `save_round_trip` on a second start (958 saved, 0 disagreed):
the first had no introspection data for poppler and judged nothing. The tests of the edited crates and of what is built on them: 10782 of 10783
passed. `the_reading_through_the_worker_is_the_in_process_reading` in `viewer-gtk` lacked the unsaved mark in a title under load, as in
round 3338, and passed alone three times of three. `turn_path` exits 101 on `find_page_kinstructions` alone, 15.73 (Q2821). Red by the base:
two lints in `viewer-core`'s `notes.rs`, which stop `clippy` and the Windows lint before the crates built on it are read (`pdf-transform` and
`pdf-model` alone are clean under both; the hosts were not linted); and in conformance (604 of 607), a quotation at
`what_an_added_page_is.rs:35`, six sites of `repair_census` and the teaching stages the base left stale. The `records` test ran alone after this.
