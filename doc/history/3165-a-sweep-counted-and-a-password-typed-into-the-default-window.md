# 3165 — A sweep counted, and a password typed into the default window

2026-12-21, `pdf-viewer-lane3`, branch `round-3165` on `main` a7599dc94. ADRs 9519 and 9520 (9521 to
9526 unused); no question.

- **The Miri job** (ADR 9519). The test CI never saw end is
  `collapsed::tests::a_grid_of_many_hairline_rules_is_one_fill_and_decided_in_a_sweep`, added by
  a15b2412a: in run 50830889837 the test before it ends at 15:13:41 and the job is cancelled at 16:27.
  It does not hang. On Miri's clock 1, 8 and 32 rules cost 0.096, 0.63 and 3.06 s, and it planted
  120 000. The same commit's `the_sweep_agrees_with_comparing_every_pair` cost 0.22 s a draw over four
  thousand draws. The first now counts tree nodes for sixteen rules and the second takes twenty-five
  draws under the interpreter only. Eleven mutants of the sweep all fail at those figures. The shipped
  code is unchanged, and so is its native cost; the native test lost its five-second clock.
- **The whole crate under Miri**, on CI's nightly: 341 passed, 19 ignored, 1 328.5 s of virtual time beside
  the 1 311.5 s (338 passed) of the last healthy job, run 50746998902. The two tests are 1.5 and 5.6 s
  of it. Run as five processes side by side, the four longest tests each alone, and summed.
- **2375-F13** (ADR 9520). `quorra` types into a password field: `typing/obscured.rs` holds what was
  typed, in a `Secret`, while the field has the keyboard; the page draws the bullets, the caret and
  the selection are offsets into them, a password this window did not type is replaced whole, `/MaxLen`
  is held at the insertion, and copy and cut are consumed and said. Two tests in `window/headless.rs`
  read the value as a submission would carry it.
  Eight mutants fail them, the old refusal put back among them.
- **`--trace` printed what was typed** into any field (`edit SetField { … }`); it prints a count now.
- **Files other trains touched**: `app.rs` gained one field and its initial value.
- Ledger: §12.7.5.3 stays `implemented`; its note, code and tests name the new module. Teaching stages
  re-read whole and stamped: the form walk's Stage 2, which gained the password exception, and the
  selection walk's Stages 3 and 5, which needed no change.
- **Left**: `quorra-confined` still declines a password field (ADR 9520 says why). 2375-F01 and F03,
  the aim by point and the prefix cut of an ordinary field, stay open and were not touched. No owner
  audit file edited; `expected-failures-current.json` is empty and stays so.

**Gates.** `final.sh` over `pdf-render` and `viewer-ui`: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0
(577 of 577; audit-diff failed 0, expected 0), rustdoc 0, conformance 0 without `records` (567 of 567),
fuzz 0; the two stamps are equal. `pdf-render`'s reverse dependencies were not run: its change is all
under `cfg(test)`. One sentence of ADR 9519 was corrected after that run and conformance without
`records` run again: 0 (567 of 567). Then `records` alone, on this paragraph: exit 0.
