# 3537 — A window holds a seat

2026-12-31, `pdf-viewer-lane3`, branch `round-3537` from round 3535's 819bb3ba7.

- **The seat** ([ADR 11565](../adr/11565-a-window-holds-a-seat-and-not-a-viewer.md)). The crate `viewer-seat` has one type, `Seat`, with one side, a viewer in this process. GTK's, Qt's and the C interface's windows hold one through `WindowState`; the C interface's bare viewer and `quorra`'s own window each hold one too. `quorra.h` did not move.
- **What it says is what is known** ([ADR 11566](../adr/11566-what-a-seat-says-is-what-is-known.md)). Where a deed is refused or done out of an answer, the seat can say *not yet*: a clean copy and *Take Them Out…* then say so and do nothing.
- **The waiting is tested** ([ADR 11567](../adr/11567-the-windows-waiting-is-tested-with-a-viewer-nobody-has-heard.md)): a print whose pages nobody has answered for, in GTK, Qt, the C interface and `quorra`. Qt's found a fault: the dialogue that says the pages are being counted would have come after four seconds and not after 0.4. It is given its first value now. No window can reach that wait today.
- `asking_copies_nothing`, the test that a question about a frame copies no pixels, asks a seat now and stands in `crates/viewer-seat/tests/`. [ADR 10458](../adr/10458-an-answer-is-lent-or-owned-and-pixels-are-always-lent.md) names it where it stood.
- One audit test, `crates/viewer-qt/src/host/tests/choice_commit_audit.rs`, got one `.into_iter()`, because a command's events come back as a list. It expects what it did.

**`launch_path`, the base against this tree.** 49 figures in their bands on both sides, no band changed. Of the 41 counted: KiB read and calls to read the same; instructions within 0.005 % either way; the live heap of an open the same; the live heap with page one between 0.49 % less and 0.02 % more. The clocks were not run.

Left: the confined side as a second variant, with its edge to `viewer-confined`, `stop` and `confinement`; keeping a press that came to *not yet*, which is given up with a sentence; and in `quorra` its own dispatch, opening, turning and tabs, which go through the seat and are otherwise as they were.

Teaching walks. Read again whole: the page walk's stage 7, the form field walk's stages 2 and 6, the text walk's stages 3 and 5, the signature walk's stage 5, and the whole-walk section of the first three. The page walk and the signature stage say now that a window asks its viewer through a seat.

**Gates.** On the final tree: `cargo nextest run` of `viewer-seat`, `viewer-core`, `viewer-host`, `viewer-ui`, `viewer-gtk`, `viewer-qt`, `viewer-ffi`, `viewer-accessibility` and `viewer-device` under a virtual display: 4095 passed, 11 skipped; `cargo clippy --workspace --all-targets -D warnings`, the formatting and the documentation of the seven crates touched, private items with it, without a finding; the conformance suite 613 of 613, and its `records` test again after this paragraph. Before the last edits, which were to tests, comments and these walks: the Windows lint and `tools/dotnet-check.sh` without a finding, and `launch_path` as above. Not run: a walk, `raster_golden`, `turn_path`, `confined_path`. The Windows check of 3f9c7bdc7 had not ended when this was written.
