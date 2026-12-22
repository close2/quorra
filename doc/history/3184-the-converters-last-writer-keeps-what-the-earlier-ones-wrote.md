# 3184 — The converter's last writer keeps what the earlier ones wrote

2026-12-22, `pdf-viewer-lane4`, `round-3184` off `round-3178` (7394722b4). ADRs 9592 to 9598, Q2683.

- **3186-M01, fixed first** (ADR 9598, amends 9558): a field or an action written directly in an array that its own
  `/Kids` or `/Next` names was entered for ever, in the validator and in the converter. Each array is now read once;
  no depth bound came back. Tests: three in `table/interaction.rs`, one in `deep_field_trees::`; three of the four
  ran until killed on the old code, and the fourth guards against a fix that hides a script.
- **F1 of review 3168, fixed.** R01, R02, R12 (ADR 9592): an appended page stays in a repaired page tree, relocated
  marks go over a photograph and not in its place, and a removed resource stays removed. R06 and R03 (ADR 9593): the
  parent tree gains, then loses, and each node is read once. Tests: `the_last_writer::` (seven), every one failing on
  the old code; three in `removed_structure`, whose old behaviour was argued and not run.
- **F3 of review 3166, fixed.** A09, A11, A12 (ADR 9594) and A10 (ADR 9595). A14 waits for Q2666.
- **F4 of review 3168, fixed.** R04, R05, R13 (ADR 9596); R19, R20 (ADR 9597). R13's set for popups has no counted
  test.
- **Q2683**: `as-if-printed` removes an annotation hidden on screen and printed. A fourth flag shape would keep it;
  it is the owner's to say, so nothing was built.
- **Found, not fixed: `pdf-archive/src/reach.rs` (another lane's file).** The walk of a page's lent names overflows the
  stack on a soft mask whose direct `/G` names that mask again, and never ends on a direct Type 3 font whose
  `/Resources` name the dictionary it stands in. Both reproduced on files of a few hundred bytes; both older than 9558.
- **Also left**: runs of spaces in three sentences of `pdf-archive` (`table/graphics.rs`, `editions.rs`); a name tree
  whose `/Kids` is an array object is not followed by `sites.rs::Holding` nor pruned by `rewrite/catalogue.rs`.
- **The corpora**: against 3178's runs, no line of either moved, so no corpus file witnesses any of
  these findings; the constructed files do.
- Teaching: the PDF/A walk re-read whole; stages 3 to 5 corrected.

**Gates.** All exit 0, one run on the final source: fmt, clippy, bins, windows, nextest over `pdf-archive`,
`pdf-archive-convert` and every dependent (5469 passed), audit (failed 0, expected 0), doc, conformance (563), fuzz,
both archive corpora. This record's gate paragraph was written after them and `records` run over it.
