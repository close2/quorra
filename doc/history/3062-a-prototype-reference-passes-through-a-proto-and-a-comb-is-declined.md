# 3062 — A prototype reference passes through a `proto`, and a comb is declined by name

2026-12-19, `pdf-viewer-lane7`, branch `round-3062` on `main` `284cc3b16`. ADRs 8693, 8694; ADRs 8695 to
8700 and Q2562 are unused.

- **A2533** (ADR 8693): `xfa_form::template::prototype::by_som` resolves a `use` or `usehref` expression
  as written, and where that names nothing, again with every `proto` transparent; the element found
  there is the reference's. Recorded as a reading where XFA 3.3 is silent on `proto` and SOM together,
  not as derived from page 96; A2533's known-issue check is cited (nothing upstream, nothing to post).
  Layout targets and scripts are unchanged: they resolve over the template's containers, which hold
  no `proto`'s members. The `THROUGH_PROTO` reason is gone; A2533's `Owes` is cleared.
- **The comb** (ADR 8694): with Designer's date style now inherited, `xfa_bug1721600` drew its comb's
  merged value as a line of text across the next column. Nothing read a `comb`; `Widget::comb` now
  does, and a field or a draw with one is declined by name (page 657: one character to a cell, tines
  from the border's bottom edge), empty or not, since an empty comb still shows its tines.
- **Census** (before: round 3055's final census, on the source `main` holds): linked generated 27 →
  29 with A2533 alone (`xfa_bug1716816`, `xfa_bug1721600`; the prototype row, 6 documents, gone;
  `xfa_issue13633` now held by auto-hyphenation alone, its hyphenation style arriving), then 27 → 20
  with the comb: its row holds 12, the two above and 7 that were drawn with their combs as plain
  text and no tines (`xfa_bug1717668_2`, `_3`, `xfa_bug1720888`, `xfa_issue13213`, `xfa_issue13597`,
  `xfa_issue13634`, `xfa_issue14150`). Corpus 4 → 4. Looked at: both newly generated page ones
  whole before the comb decline — every Designer style applied, `xfa_bug1716816` (empty) right,
  `xfa_bug1721600` (filled) right but for the comb's value.
- **Tests**: `by_som::tests::a_proto_is_reached_by_its_tag_and_passed_through` (fails on the old
  source), `a_proto_is_passed_through_only_where_nothing_is_named_as_written`,
  `a_layout_target_or_a_script_does_not_pass_through_a_proto`; `layout::tests::a_comb_is_declined_by_name`;
  `an_unfollowed_prototype_reference_is_declined_by_its_text` now uses another document's reference.
- Left: the comb itself, the census's first row (`doc/todo/78`); a signature's signed state (8);
  TIFF and GIF. Ledger: no row moved (none cites the files). Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its reverse dependencies, 33; fuzz; pdf-model's walks; the
census), one run (both stamps equal): fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (9958 of
9958; audit-diff: 0 failed, 0 expected), doc 0, conf 100 (562 of 563, this paragraph's placeholder),
fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0, census 0 (the figures above), audit_diff 0.
Conformance alone on this record is the report's.
