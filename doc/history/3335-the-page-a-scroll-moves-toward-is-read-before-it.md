# 3335 — The page a scroll moves toward is read before the scroll reaches it

2026-12-26, `pdf-viewer-lane7`, `round-3335`. The owner's `doc/questions/A2806` on finding 3303-P04. No clause is touched: no mark changes.

- **Measured first.** A scripted scroll down twelve pages, slower than a page is read, found the page it uncovered unread at 11 of 11 boundaries on
  the base, and finds none now. The script counts ticks and no clock takes part. The row is `tests/scroll_reads_ahead.rs`'s, held at none; no band moved.
- **A command that leaves the page wanted lets its read run** (ADR [10246](../adr/10246-a-read-ahead-runs-on-while-its-page-is-wanted-and-follows-the-scroll.md)). One table names every command, and what the command did is
  looked at after it: a jump, an edit, a layer, a setting or a close cancels.
- **The read follows the scroll.** After a scroll up it is of the page above. Every host that reads ahead begins it beside a scroll, the confined
  worker by itself.
- **A page reached during its read is not read again** (ADR [10247](../adr/10247-a-page-reached-while-it-is-read-ahead-is-not-read-again.md)). The read becomes the one the screen waits for, with the page drawn beside it.
- **Found beside it.** A page that did not fit the memory budget was read again after every frame. It is read once until a kept page goes.
- **Walked by hand and tested**: a turn of direction at a boundary with the page above read and unread, a jump and an edit during a read, a scroll
  faster than reads, several pages on the screen, both ends of the document, one page, a column and spreads, the confined worker and the C interface.
- **Seen red**, each part taken out: every command cancelling, 5 tests; the look afterwards, 1; a page reached first, 2; the direction, 3; the room
  not found, 1; the worker's own start, 1, and its wait, 1; the C interface's start, 1.
- **Not run**: `quorra`, GTK and Qt scrolled in a real window. Their loops were read, and the rules they call are what the tests drive.

**Gates.** Exit 0: fmt, clippy with all targets, the Windows lint, the script engine's tests, rustdoc, the .NET bindings, the fuzz build,
`raster_golden`, `drawn_while_read`, the corpus, and the counted launch path. The others, by cause:

- The crates and their dependants, exit 100: 3411 of 3412 passed. `viewer-gtk`'s `page_one_s_marks_are_drawn_on_the_graphics_device` ran past its two
  minutes on the loaded machine; run alone it passed, exit 0.
- Conformance, exit 100: 600 of 602 passed. `repair_census` is red on `pdf-model`'s `found_pages.rs`, which is commit `7447200be`'s, and the teaching
  stamps on stages other rounds' files made stale.
- `turn_path`, exit 101: `find_page_kinstructions` below its floor, a win the base has too (`doc/questions/Q2821`).
- The two toolkits' launch, exit 101: every row is a clock, and the runs ended NOT JUDGED under the machine's load.
