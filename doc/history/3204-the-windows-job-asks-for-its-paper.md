# 3204 — The Windows job asks for the paper it was laid out for, and says what is cut

2026-12-22, `pdf-viewer-lane6`, branch `round-3204` on `land-O` `727b54134`. ADRs 9669 to 9673; no question. Reviews 3200
(P01, P02, P05, P06, P08) and 3170 (C19). All six readings were right.

- **P02** (ADR 9669): `dmOrientation` is read; the sheet lies as the dialog or the queue has it, and the ticket states
  it. `placement.rs`' two landscape tests are red with the turn taken out.
- **P01** (ADR 9670): each page is added with its own ticket. Sibling: a turned page asked for a custom paper 11 by 8.5
  inches, and on a landscape queue a standing one would have been turned; each sheet now states its portrait size and
  how it lies, in the ticket and in the `DEVMODE`. Off Windows a source test holds the argument.
- **P05** (ADR 9671): the driver is asked what paper it answers each sheet's with before anything is drawn, and a sheet
  that does not fit is a loss in the job's one decision. Its test is red with the comparison taken out.
- **C19** (ADR 9672): a `DEVMODE` is refused unless its two stated sizes sum to its length. The test was red on the old
  source. Siblings, through the same check: the package route's ticket and the dialog's answer.
- **P06** (ADR 9673): a failed package job is cancelled; sibling: a failed `EndDoc` is aborted. A source test only.
- **P08** (ADR 9673): the ranges are swept in order. On the old source the test asked for 10 GB and died under its limit.

**Only CI will have run**: every call in `abi/`. Its `print-windows` job gained four checks: `--paper=auto` over a Letter
and an A5 page and over a turned page (`printed_check` now compares every page's size); the turned page on a landscape
queue by both routes; and a Letter form on a Statement queue through GDI, refused with status 5 and printed at
`losses:warn`. The turned page as the old job printed it scores 0.840 against that check's 0.9. No check spools a
package that fails part way.

**Gates.** `final.sh` on the final source: fmt, clippy, bins, the Windows lint, nextest (2948 passed, 11 skipped, none
failed, so nothing to hold against `expected-failures-current.json`), rustdoc and the fuzz check all 0. Conformance without
`records` 100: 571 of 572, the one failure `every_stamped_stage_was_read_after_its_files_last_changed`, which names no file
this round changed; those stages were not re-read here and are not stamped. `records` alone, after this paragraph: 0.

**Left.** A queue whose paper has no name here is known to its device, so its size could be the sheet's instead of a loss.
P07 and P16, the broker; P04 and P14 and 3170-C07, C17, C18, the press route; P03 and P09, the writer; Qt's loop.
