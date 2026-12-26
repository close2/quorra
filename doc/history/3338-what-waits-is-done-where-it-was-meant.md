# 3338 — What waits behind a read is done where it was meant, or not at all

2026-12-26, `pdf-viewer-lane7`, `round-3338`. Six findings of review 3337: C01 to C05 and C08. All six held when read against the code.

- **C02, C03: what waits carries what it was given for** (ADR 10262). A click on a box whose page has gone, and a press, a key or a control used after
  a change of tab, act nowhere else and are said. The document is known by its file as well as its name. The table in
  `what_waits_was_given_for.rs` has every kind of edit and of field, and does not compile while a new edit kind has no row.
- **C01: a box whose click waits keeps its tick** in GTK and Qt, and the second click is the other value.
- **C08: a close names the document whose edit waits**, by walking the queue with each change of tab in it.
- **C04: a caller of the C interface is told which change waits**, and when to read the values again (ADR 10263). The Windows application writes no older
  value into a control and takes no click from one.
- **C05: shadings and patterns a redaction writes afresh are numbered in one order** (ADR 10264). The rest of the transform crate was searched. One more
  place mattered: which of two unverified images a refusal names.

Found beside them, and mended with them:

- A change that waited alone ran after the read had moved the view, so it needed the check as well.
- A tab chosen during a read left the other document's controls standing over the page, and they stayed where the two were copies.
- In the Windows application a choice that went back to the first option while the change waited was dropped.

- **Not run**: the Windows application on Windows. Its types were built and its waiting-field cases run here.
- **Seen red**, each part taken out: what waits checked against what it was given for, 8 tests in the shared table, the C interface's window and
  `quorra`; the queue walked for a close, 3; the box's tick, 3; the controls of the tab that was left, 1; the mark and the second reading, 1; the
  numbering, 1; and the Windows application's rule, its cases.
- **The teaching walks.** Stage 6 of the form walk was stale by these files alone, was read whole and is stamped. Stage 2 of it says what a waiting
  command carries, and waits for a stamp with the stages that other rounds' files made stale too.

**Gates.** `fmt`, `clippy`, the Windows lint, the rustdoc, the engine's tests, the fuzz targets, the C# build, and the raster golden, drawn-while-read
and corpus gates: 0. The touched packages: 11125 of 11375, the redaction's tests among them. 249 of the 250 failures ran on no device: the mark
left when the shared graphics card was reset still stands, and what asks for the card is refused. The other, GTK's
`the_reading_through_the_worker_is_the_in_process_reading`, lacked the unsaved mark in a title under load, and passed alone five times of five.
In an earlier run two wall-clock bounds and one wait on a worker were missed under load; alone all three passed. Conformance: 601 of 602, red on the
teaching stamps alone.
**Owed, and the tree is not judged green without them**: the device tests, `turn_path`, `launch_path` and the toolkits' launch, none of them started.
