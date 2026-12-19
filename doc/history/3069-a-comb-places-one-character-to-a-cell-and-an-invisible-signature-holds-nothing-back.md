# 3069 — A comb places one character to a cell, and an invisible signature holds nothing back

2026-12-19, `pdf-viewer-lane7`, branch `round-3069` on `main` `d4dacc92a`. ADRs 8749, 8750; Q2569; ADRs 8751 to 8756
are unused.

- **The comb** (ADR 8749, superseding 8694's decline): `template::Comb` resolves page 657's cells — `numberOfCells`,
  else the `text` value's `maxChars` (page 863, read only under a comb), else one. `WidgetFrame::comb` (`CombFrame`)
  divides the widget's region into equal cells, `WidgetFrame::tines` places the tines, and `pdf-model`'s drawing strokes
  each across the region's full height with the widget border's bottom edge, butt-ended. The value is one line, each
  character centred in a cell, a combining character (`LB9`'s `CM`/`ZWJ`, `text::combines`) in its base's cell, excess
  past the right edge (page 657's overprint). Choices where page 657 is silent: `hAlign` places the run of filled
  cells; no border drawn, no tine (page 488: the comb "is part of this border"); a rich or right-to-left value is
  declined by name (`COMB_UNSET`), the tines drawn.
- **A signature's signed state** (ADR 8750): every signed field the census's eight held-back documents carry has
  `/Rect [0 0 0 0]` and the appearance `% DSBlank`, which ISO 32000-2 §12.7.5.5 says a processor "shall treat" as not
  visible. `generated::signed` now counts a signed field only where its widget (merged or its one kid) is visible:
  not zero height and width, neither `Hidden` nor `NoView`. A visible one is still declined by name
  (`SIGNED_VISIBLY`): drawing its appearance stream in the XFA widget's region is not built.
- **Census** (before: this branch's base, both corpora): linked generated 20 → 28 with the comb (its row, 12 documents,
  gone; newly generated `xfa_bug1716816`, `xfa_bug1717668_2`, `_3`, `xfa_bug1720888`, `xfa_bug1721600`,
  `xfa_issue13213`, `xfa_issue13597`, `xfa_issue13634`), then 30 with the signature (its row, 8, gone;
  `xfa_annual_voting_survey`, `xfa_candidate_petitions`); corpus 4 → 5 (`xfa_filled_imm1344e`). Each of the eleven
  newly generated page ones was rendered and looked at whole: ten are full pages; the combs show their cells
  and tines (ECHR's dates, PIT-37's year, form 941's EIN, HMRC's EORI). `xfa_bug1721600`'s junk date value runs past
  its comb across the next column, as page 657 permits. `xfa_filled_imm1344e` is its header and its own
  "JavaScript has been disabled" text alone, its parts shown by scripts that do not run at level `off`: Q2569 asks
  whether the switch shows such a page. Top rows now: TIFF 5, GIF 4, tiled-flow alignment 3.
- **Tests**: five in `layout::tests` (cells and tines, `maxChars` and one cell, a combining character and excess,
  `hAlign`, rich text; replacing `a_comb_is_declined_by_name`), one in `drawing::tests` (the tines), and
  `generated::tests::only_a_visible_signed_signature_holds_back_a_signature_widget` (fails on the old source);
  `switch::tests`' signed fixture gained a visible `/Rect`.
- Left: TIFF and GIF images; a visible signed signature's appearance; `paginate.rs` moves a widget's region and check
  box with its piece but not an open list's `selected` rows (seen, not touched). Ledger: no row moved (none cites the
  files). Owner audit files: none edited.

**Gates.** `final.sh` (`-p` xfa-form and its reverse dependencies, 33; fuzz; pdf-model's walks; the census), third
run (both stamps equal; the first two stopped for a switch test's fixture and three unescaped quote brackets): fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (9980 of 9980; audit-diff: 0 failed, 0 expected), doc 0, conf 100 (562 of
563, this paragraph's placeholder), fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0, census 0 (30 linked, 5 corpus),
audit_diff 0. Conformance alone on this record is the report's.
