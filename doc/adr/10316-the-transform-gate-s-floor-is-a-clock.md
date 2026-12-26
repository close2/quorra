# 10316 — The transform gate's floor is a clock

Status: accepted, 2026-12-26. Context: ADRs 9366, 9415, 0801. Code: `crates/quorra-transform/tests/gate.rs`, `tools/daily-clocks.sh`.

## The question

The transform gate renders two hundred pages and holds the pages a second to a floor of 40. On a machine with a load over one hundred it read 10.8
and failed. The floor was asserted first, so the two parts that do not depend on the machine, the pixels and the inventories, were never judged.

ADR 9366 leaves every clock of the merge to the day's run on a quiet machine. This one had been missed.

## Decision

The floor is judged where `PDFVIEWER_TRANSFORM_CLOCKS` is set. `tools/daily-clocks.sh` sets it, once a day, and so does `gates --merge --clocks`.
Without it the figure is printed, the log says that no clock row was judged, and the pixels and the inventories are held as before.

The floor did not move.
