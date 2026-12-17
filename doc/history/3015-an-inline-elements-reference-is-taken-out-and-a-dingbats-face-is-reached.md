# 3015 — An inline element's reference is taken out, and a machine's Dingbats face is reached

2026-12-17, `pdf-viewer-lane3`, branch `round-3015` on `main` `2e97bc231`. ADRs 8325 to 8327 (8328 to
8332 unused); no question. Lane 3, general: round 3005's Left.

- **A reference held by an inline element** (ADR 8325): `Tree::reference_holders` now enters an
  element written inline in its parent's `/K` when a save asks, and answers the nearest numbered
  object above it (`OwnerSearch::inline_anchors`). That object — the element, the root, or the
  catalog holding a direct root — is written again in the same §7.5.6 update by
  `without_references`, the reference gone at any depth of inline nesting, every other entry kept,
  an inline element left empty stating no `/K` (Table 355). `Written::structure_unsearched` now
  names only a search that spent its budget. The page-turn widget search still passes inline
  elements over.
- **issue13597's ✃** (ADR 8326): the template sets ✁ and ✃ in `ITC Zapf Dingbats Std`, which is no
  standard name, so the stand-in is the machine's URW `D050000L`, an `sfnt` reached only through
  the Adobe Glyph List and `post`. Neither knows `a1` or `a202`, so ✁, ✃ and ✗ were unset and drawn
  nowhere. A substitute's `sfnt` route now goes, for a Dingbats name the list lacks, through Table
  D.6's `CHAR` column (ADR 0318's route) to the `cmap`. A name the `cmap` misses is looked up in the
  face's CFF charset (§9.9.1, §9.6.5.2) before `post`; `D050000L` maps its own codes and names
  `a202` only there. The look, page 3 drawn with a throwaway example, deleted after: before, neither
  scissors; after, both, and the layout reports no Dingbats character unset.
- **An imported comment named like one the page holds** (ADR 8327): A1347's option 1 is a reported
  §7.5.6 replacement "passing through the restriction policy". Deletion exists, but the import route
  (`interact::import`, run when a host supplies the file) asks no level for anything it applies. A
  replacement there could not become an `ask`, so ADR 4176's refusal stays. Option 1 is built once
  the import asks the reader's level before applying it.
- **Held by** `pdf-model` `tests/shown_annotations.rs` (an inline element in a section and one in the
  root, each reference taken out, nothing reported) and `pdf-font` `substituted.rs` (a Dingbats name
  reaches a face's `cmap` by Table D.6, and a face's CFF charset by name).
- **Ledger**: §14.7.5.3 and D.6 stay `implemented`, each with the new tests and a sentence.
- **Teaching**: stamped after reading whole: the glyph walk's Stages 1 and 2 (Stage 1 gains the
  `sfnt` route's sentence), the copy walk's Stages 2 and 4 and its whole walk (unchanged), and the
  form walk's Stages 3, 5 and 6 and its whole walk (Stage 6 gains ADR 8325).
- **Left**: ADR 8327's held import; host gestures for resize.

**Gates.** `final.sh` (`-p` the 33 reverse dependencies of `pdf-font` and `pdf-model`; the corpus walk,
`raster_golden` and `drawn_while_read` in `gates`), run once, stamps equal: fmt 0, clippy 0, bins 0,
Windows lint 0, nextest 0 (10 092 of 10 092; audit-diff failed 0, expected 0), rustdoc 0, conformance
100, its one failure this paragraph's placeholder, corpus walk 0, `raster_golden` 0, `drawn_while_read` 0.
Conformance alone, rerun on this record: 0 (559 of 559).
