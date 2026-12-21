# 3120 — The back of Q084: a vertical code onto a0 is damage, printd reads an XFA picture, the sweeps close two exits

2026-12-21, `pdf-viewer-lane5`, branch `round-3120` off `main` (`6d0ed4587`). ADRs 9158, 9159; ADRs 9160 to
9165 and Q2620 are unused. Audit Q084's open lows, from the back; each re-checked against the code first, all
thirteen still open.

- **O01** (`pdf-ccitt`): T.4 4.2.1.3.1 puts `a1` to the right of `a0`, so a vertical code onto a real `a0` is
  `Damage::OutsideTheLine`; only the imaginary `a0` may be met. The audit's trace said `[5, 5]`; the decoder
  delivered the line all white, dropping the empty black run. Test `a_vertical_code_onto_a0_is_damage`.
- **J08** (ADR 9158): `util.printd`'s `bXFAPicture` is written by `xfa-form`'s own picture writer through
  `pdf_model::aform::print_xfa_picture`, with no `localeSet`, so a locale's names are refused by name.
  `surface.rs`'s `XFA` rows cite the JavaScript exclusion instead of Annex K's permission.
- **G04** (ADR 9159): `parallel_walks.rs` reads every member's `test-support/` and takes raw strings out
  whole. A library's `src/` stays outside, stated with its cost. **G05**: `Noted::` is a recorder only in
  `xfa-form`'s files. Both planted tests extended; the census stays clean.
- **W07**: GTK's free text view and remove-a-file list are `LabelledBy` their prompts (`chrome_tests`).
  **W09**: Qt's `dropEvent` ignores a drop while `busy_`, says so on the status line, and gives the terminal
  its copy once the host is free (`sayWhenFree`). `window_checks` drops a file while busy.
- **K11**: seven `viewer-device` tests and four in `render-raster`'s `abutting_marks.rs` panic with "does not
  skip" when no adapter is found, as the crate's other device tests already did (ADR 0004).
- **Documents**: R10's refusal is a constant with its continuations (test: single spaces). R11 cites §8.7.4.5.2
  and ADR 0150. C05 and C06 are restated from §11.5.2/§11.5.3 and §11.3.5.3 (and pdf-render's `SoftMask::value`,
  which made the same claim). D05's four quotations are now verbatim. K13: render-gpu is the comparison backend.
- **W05** is left `open` for lane3. Queue: thirteen marked. Ledger: 7.4.6, 8.5.4, 8.7.1, 8.7.3.1, 8.7.4.5.2,
  11.3.4, 11.3.5.3 and 11.5.2 `implemented`, 10.7.4 and 11.5.3 `departed`, before and after. Owner audit files:
  none edited. Stamps: none named.

**Gates.** `final.sh` (the twelve changed crates and every dependent, 49; fuzz; pdf-model's walks), one run, both
stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0 (13740 of 13740; audit-diff 0 failed, 0
expected), doc 0, fuzz 0, corpus 0, raster_golden 0, drawn_while_read 0. **conf 100**: my own edit had taken
`-p conformance` off the stage, so it ran the whole workspace without Xvfb. 116 GTK tests could not start GTK,
and one `viewer-ui` window test failed under no display. None of the failures was conformance's own (361 of its
tests passed in that run). With the stage corrected in `final.sh` and run alone on the same source: conf 0 (563
of 563, `records` left out). `records` was then run alone.
