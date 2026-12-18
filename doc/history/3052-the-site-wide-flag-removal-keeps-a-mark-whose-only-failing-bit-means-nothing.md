# 3052 — The site-wide flag removal keeps a mark whose only failing bit means nothing

2026-12-18, `pdf-viewer-lane4`, `round-3052` (`main` at 371590e60), a normal round (lane 4). ADR 8621.

- **`as-if-printed` and `6-3-2-t02-fail-a`.** The profile removes what paper lost. Its site-wide
  removal took `-a`'s `Line` stating `/F 5`, a mark that prints, for an `Invisible` bit that Table 167
  gives no meaning on a standard subtype. `prepare_hidden_annotations` now splits off
  `HiddenAnnotations::permitted` (`in_place::already_permitted`) before any policy is asked. Those
  annotations stay under removal, show and shapes alike, written with that bit clear. A popup whose
  parent leaves still goes with it. Where the removal then takes nothing,
  `hidden_for_good::met_by_removing_nothing` makes the row mechanical, so no untaken loss is reported.
- **The report heading.** Removals are filed by cause: for a subtype, or for an `F` entry (each line
  giving the stated `/F`). Kept annotations whose only change is that bit are listed apart from ones
  shown after being hidden.
- **Witnesses.** `-a` at part 4 under `as-if-printed` and `refuse-any-loss`: the row is mechanical,
  the line is written `/F 4`, and veraPDF 1.30 finds both outputs compliant. This reader draws the
  output identically to the source, and poppler's raster agrees.
- **Corpora.** Both censuses (veraPDF, and the real producers' files) are line for line the same as
  round 3050's final source: `-a` already converted under `as-if-printed`, by the removal.
- **Next group.** Every `not-built-yet` group of two or more veraPDF witnesses is argued or the
  owner's (Q2551). Among the single ones, `6-6-2-3-3-t02-fail-c` (2b, both profiles) is a converter
  defect. It refuses `metadata/extension-schemas-embedded` with the `NOT_ASKED_FOR` sentence its
  constant says is never reported, though the row fails in the source. Recorded in `doc/todo/72` §4
  item 2, not built.
- Test: `a_printed_line_stays_under_the_site_wide_removal` (`/F 5`, `/F 21`, and `/F 5` beside a
  hidden `Square`) at 2b and 4. It was not run on the old source, which removed the line, so the
  assertion that the line is kept would fail there. Ledger: no row changed (ISO 19005 rows are not
  ledger clauses). Teaching: the whole walk and Stages 1–5 of `how-a-document-becomes-pdfa.md` were
  re-read whole. Stage 2 names the new pass in its list, its chart and its note; Stage 3 says a removal
  takes only what its reason is about. All six are stamped. Audit files: none.

**Gates.** `final.sh` over `pdf-archive-convert` and its 14 reverse dependencies: fmt 0, clippy 0, bins 0,
windows 0, nextest 0 (3711 passed), audit-diff 0 (failed 0, expected 0), doc 0, conformance 100 (560
of 561: the records gate read this paragraph's placeholder), gates bins 0, `archive_corpus` 0 (8
passed, the counts above), fuzz 0. The stamps are equal. This paragraph was filled in after the run,
and conformance alone was rerun on the record: 0.
