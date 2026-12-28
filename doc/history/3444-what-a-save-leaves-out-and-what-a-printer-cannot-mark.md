# 3444 — What a save leaves out, and what a printer cannot mark

2026-12-27, `pdf-viewer-lane4`, `round-3444` at `f845e0c2a`, handed over on `b8e422ab8`.

- **A2855.** A trailer entry that a save after a signature left out is named in the report, and so is what such a save took out of the
  document security store. No verdict moves: the census over 1345 files reads the same before and after. ADRs 10709, 10710.
- **3188-S2, 3212-R01.** Where a page goes on a sheet whose edges the printer cannot mark is one function in `print-job`. Qt's window
  fits to it for the first time; GTK's turns the margins with a landscape sheet. ADR 10711 amends 9605.
- **Reviews 3446 (G1) and 3454** were mended in the same worktree and are commits of their own.
- **Left.** The Windows print worker and the print without a dialogue do not use the rule yet. 3426-C02, C03 and C04, 3407-N02, review
  3455's G1 and an attacker's pass over this round's changes were not started; the owner asked for finished code first.
- **Question.** None. Q2936 and ADRs 10712 to 10716 are unused.

**Gates.** On this worktree: clippy with `--tests` of `print-job`, `pdf-signature`, `viewer-core`, `viewer-host`, `viewer-gtk` and
`viewer-qt` exit 0 (the base's own `filing.rs` expectation set aside); the tests of `print-job`, `pdf-signature`, `viewer-gtk` and `viewer-qt`
1606 passed; `viewer-host` whole with `viewer-core`'s notes and printing 986 passed; rustdoc of `print-job` and `pdf-signature` exit 0;
`conformance` 607 passed and 3 failed, on the base's `colour.rs` defaults, on records' gates and on teaching stamps. No walk, no counted
launch or page-turn row and no Windows lint ran: the owner asked for one joined run for the whole train.
