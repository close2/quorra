# 3452 — A press waits for its page, and the window does not

2026-12-27 to 28, `pdf-viewer-lane7`, `round-3452` on `a76cb9e0c`. Stopped after item 1 at the orchestrator's word: tokens are
scarce, and one joined train runs the walks.

- **Review 3453 of round 3416, C01 to C10**: all mended, each in the place the review names. ADRs 10619 and 10620 are
  corrected in place; the wire is `PDFVCF44`, with two notices for a read that has been left.
- **Round 3425's patch for the C interface** (`quorra_window_print_losses`, `QUORRA_PRINT_HELD_EACH`) is in the tree. It mends
  `a_c_program_drives_the_abi`'s red. The .NET layer has its two names.
- **3360-N01 and the other half of 3386-C02**, [ADR 10734](../adr/10734-a-press-waits-for-its-page-and-the-window-does-not.md):
  no press holds the window. It is kept, and decided or given up after a second, never both; the same in the GTK, Qt, C
  and `quorra` windows.
- **Found on the way.** A look that took a read in and had no command of its own left what waited behind the read to
  the next drain, in the GTK, Qt and C windows. It goes on at once now.
- **Not begun**: 3377-N02 and N03, 3224-S07, 3416's empty frame after `Command::Focus`, 3429-C02 to C04,
  `seed_confined_wire.py`, a fuzz target for the two notices, and the reds `xfa_form_boundary` and `repair_census`.
- **Question.** None; Q2943 is unused, as are ADRs 10735 to 10741.

**Gates.** On the finished code: fmt 0; clippy with warnings as errors on the eight crates touched, all targets, 0;
their tests 3381, 3380 passed, and the one that failed (`shift_a_converts_in_the_worker_and_shift_escape_ends_it`, its
60 s wait run out under a load of 250) passes alone. Conformance 610, 606 passed: `xfa_form_boundary` and `repair_census` are the
base's reds, the stamps are stale by files of others beside mine in every stage, and `records` names older
files as well. No walk, no fuzz run, no .NET build and no Windows lint: left to the joined train.
