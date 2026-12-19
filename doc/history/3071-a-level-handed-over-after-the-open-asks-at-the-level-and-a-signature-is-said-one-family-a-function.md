# 3071 — a level handed over after the open asks at the level, and a signature is said one family a function

2026-12-19, `pdf-viewer-lane3`, branch `round-3071` on `main` `2fa9cd6d3` (3067's merge). ADRs 8765
to 8768 (8769 to 8772 unused); no question. Lane 3. The first build was cold (the lane's target had
been deleted for the disk quota).

- **Scripts switched on after the open** (ADR 8765): not a defect. Opened at `off` and given `on` or
  `warn`, the worker and the in-process viewer both put the calculation's `app.alert` with the
  `Command::Scripts` itself: ADR 1616's late runner walks `/CO` over the values already there, and
  the entry typed afterwards "waits behind" that question. ADR 8727's attempt looked for it in the
  entry's events. `a_level_handed_over_after_the_open_asks_as_in_process` opens at `off`, hands over
  each of `off`, `on`, `warn` and *ask*, compares each step's notes and questions with the
  in-process viewer's, checks where the question crosses (the level; after the yes at *ask*; never
  at `off`, no call made), that a batch of four commands polls the window four times while it is
  held, and that the answered run resumes. No product code changed.
- **`notes.rs::about_one`** (ADR 8766): a sequence of calls, one family of §12.8's sentences each;
  the quotation's first line that sat at the foot of `range_notes` is back above its rest.
  `pades_departure_note` keeps a `too_many_lines` expectation as a list of cases (ADR 8767).
  Proved: a release probe sending `Command::Report` over the tree's 31 signed files (39
  signatures, 247 notes), byte-identical; callgrind median 831 689 195 to 831 715 848 (+0.003%).
- **`Rewrite::describe`** (ADR 8767): stays one match — a split reaches its arms only through a
  catch-all or an unreachable arm; todo 74 §16 lists it with the codec functions.
- **`prepare.rs::of`, first cut** (ADR 8768): `FailedRows::of` is the failed-rows phase. Proved:
  `quorra-transform archive` from `main` and from the change, 38 pdf.js files to 2b and 4, every
  output and message identical once dates and identifiers are masked; callgrind of `convert` in process, median
  651 398 192 to 651 378 717 (−0.003%).
  The rest of `of` is left, its next group named in todo 74 §16.
- **Ledger**: no row moves; the 69 rows naming `notes.rs` and the 12 naming `prepare.rs` cite
  files, unchanged. **Teaching**: re-read whole, the signature walk's whole walk and stages 1 to 5;
  stage 5's step 3 and maintenance note now name `about_one`'s functions; the rest unchanged;
  stamped.

**Gates.** `final.sh` over the three edited crates and their 14 further reverse dependencies:
fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (4 729 of 4 729; audit-diff 0, failed 0,
expected 0), rustdoc 0, conformance 100 (this paragraph's placeholder alone; 562 of 563); the two
stamps are equal. Then conformance alone, rerun on this paragraph: exit 0 (563 of 563).
