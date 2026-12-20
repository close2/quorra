# 3109 — A layout target that is no SOM expression is warned of, and the layout goes on

2026-12-20, `pdf-viewer-lane7`, branch `round-3109` on train D's `497767138` (the brief's `05135788a` with its
teaching stamps re-read), then fast-forwarded to `main` `6d0ed4587` (3092's record trimmed). ADR 9070; ADRs 9071
to 9077 and Q2609 are unused.

- **What slice 1 still owed** (`doc/todo/78` section 4b's item 1): the census on clean source showed it nearly
  done. TIFF and GIF decode (ADRs 8813, 8814) and no census row names either; the only image rows are four
  external `href`s, which are never fetched by design. SOM-named break targets, overflow targets and leaders are
  resolved (ADRs 8230, 8253, 8254, 8261); plain-text tab stops are set (ADR 7926). Fax TIFF stays untaken: no
  document in either corpus holds one. One row was left: `xfa_bug1718735`'s root subform states
  `<break before="pageArea" beforeTarget="som(#pageArea)">`, declined as text that is no SOM expression.
- **Built** (ADR 9070, superseding that entry of ADR 8253's declines): XFA 3.3 page 361's *Invalid break
  target* recommends "a warning" and "the next available pageArea or contentArea"; page 366 says the same of an
  overflow target, and page 323 asks a warning and no leader for an invalid leader or trailer. Text the
  grammar does not read (`Construct::NotSom`) names nothing, so `paginate::locate` and `leaders::named` send it
  down those paths; each warning's sentence now names it. The text fixes this; reading `som(X)` as `X` (page
  227's `usehref` form) is not taken, since no page gives a break target that form (page 633). Constructions
  of the grammar the resolver does not follow stay declined.
- **Tests**: `paginated` gains `a_target_that_is_no_som_expression_is_warned_of_and_passed` (`som(Y)`,
  `som(#pageArea)` and a spaced target warned under pages 361 and 323 and a new page of the current area
  taken; `R..Y` declined under page 103); the declined-by-name test moves its SOM case to `..`; Example 9.28's
  overflow test adds `som(E.F)` among the warned.
- **Census** (both corpora, `Scripts::Withheld`; before: this branch's clean source): linked 27 → 28 of 53,
  `xfa_bug1718735` now generated (1602 commands); its row (1 document, 1 saying) is gone. Page one rendered with
  a throwaway example (deleted) and looked at whole: the N-400's first page as its producer laid it out. Corpus
  4 of 7, unchanged; `form1`'s existing break-target warning carries the new wording.
- `doc/todo/78` section 4b states the targets, leaders and plain-text tabs as built and drops slice 1 from the
  order. Ledger: no row cites the files. Owner audit files: none edited. Stamps: none named after the base move.

**Gates.** `final.sh` (the same `-p` set as 3092; fuzz; pdf-model's walks; the census), one run, both stamps
equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (10138 of 10138; audit-diff 0 failed, 0 expected), doc
0, conf 0 (563 of 563, `records` left out), fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0, audit_diff 0,
census 0 (28 linked, 4 corpus). An earlier run failed 355 tests for want of the specifications: the branch switch
had left `doc/specs` an empty submodule directory, restored as this lane's link. `records` was run alone after the fast-forward: 3 of 3.
