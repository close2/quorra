# 3060 — ToggleNoView with NoView clear is kept under both shipped profiles

2026-12-18, `pdf-viewer-lane4`, `round-3060` (`main` at 670bd80ee), a normal round (lane 4). ADRs 8677, 8678; A2551.

- **A2551.** The owner: "Just make it visible in the 2 profiles." `annotations/printable-and-visible`
  gains a third flag shape, `hidden-on-hover`: ToggleNoView and Print set, Hidden, Invisible and
  NoView clear (Table 167: drawn at rest and printed, hidden under the pointer). `as-shown` and
  `as-if-printed` answer it `preserve`: ToggleNoView is written clear, the producer's other bits
  kept. The report files each such annotation under a heading naming the loss `hidden-on-hover`,
  with its stated and written `/F`. The file's `xmpMM:History` names each, and that entry is a
  condition of the rewrite. Not a third profile, and not a `Loss` variant: the shape row is the answer.
- **The shape is answered before either policy.** `as-if-printed` names only this shape, so every
  other annotation is still removed site-wide as before. Where nothing is then removed, the row is
  met by the flags written in place, and the no-cost readings (ADRs 6200, 8621) wait while one is kept.
- **A defect found on the way.** The packet is written only when a rewrite in `wants_metadata` asks
  for it. The flag rewrites now ask for it where an annotation is kept at this loss.
- **Witness.** veraPDF part 4 `6-3-2-t02-fail-e` (`/F 268` `Line`) converts under both profiles
  (exit 0), written `/F 12`. veraPDF 1.30.3: the source fails 6.3.2 test 2 only, and both outputs
  are compliant. Each output renders pixel for pixel as the source.
- **Test.** `a_line_hidden_only_on_hover_stays_under_both_shipped_profiles`, at 2b and 4, with and
  without a Hidden `Square` beside it. Run on the old source, it failed: `as-shown` refused.
- **`NOT_ASKED_FOR` audited** (ADR 8678). The fresh packet's return and the packet's are
  unreachable where their reason is read (argued in a comment at each). The information
  dictionary's was reachable at part 4 by a trailer `/Info` that is no dictionary, and it now names
  that cause. `an_info_entry_that_is_not_a_dictionary_is_refused_for_what_it_is` failed on the old
  line with the placeholder's sentence.
- **Next group.** None taken. `doc/todo/72` §4 item 1 records `-e` as answered, and item 2 has no open defect.
- **Corpora.** Census against round 3057's final run on the same `main`: veraPDF `as-shown` part 4
  converted 344 → 345, refused 34 → 33 (`-e`). Every other line, pdf.js and the producers' included, is the same.
- Ledger: no row changed (ISO 19005 rows are not ledger clauses). Teaching: the whole walk and Stages
  1–5 of `how-a-document-becomes-pdfa.md` were re-read whole. Stage 3 now names the shape. All six
  are stamped. Audit files: none.

**Gates.** `final.sh` ran over `pdf-archive-convert` and its 14 reverse dependencies. Exit statuses: fmt 0,
clippy 0, bins 0, windows 0, nextest 0 (3723 passed), audit-diff 0 (failed 0, expected 0), doc 0,
conformance 100, gates bins 0, `archive_corpus` 0 (the counts above), fuzz 0. Conformance failed one
test, the records gate reading this paragraph's placeholder. The start and end stamps are equal. This
paragraph was filled in after the run, and conformance alone was then rerun on the record: 0 (563 passed).
