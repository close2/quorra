# 3360 — A key goes to what was under the hands, and one place owns the front

2026-12-26, `pdf-viewer-lane7`, `round-3360` at `7a6062bc5`. ADRs [10370](../adr/10370-a-card-takes-only-what-was-pressed-at-it.md),
[10371](../adr/10371-a-letter-waits-until-it-is-known-who-has-the-keyboard.md), [10372](../adr/10372-one-place-owns-which-document-is-in-front.md),
[10373](../adr/10373-a-drag-ends-when-its-tab-is-left.md), [10374](../adr/10374-what-waits-is-held-with-the-file-in-the-tab.md),
[10375](../adr/10375-a-print-that-waited-prints-its-own-document.md) and
[10376](../adr/10376-the-confined-window-counts-a-new-file-before-it-plays-what-waited.md). Mends `3367-C01`, `C02`, `C03`, `C07`, and `3359-C01` to `C09`.

- **What 3355 could not run.** Every suite of the viewer crates, the confined GTK window's included. One red was the join's: the table of who may ask a
  file for its pages did not know the second place in `writing.rs`. The file is what is meant there, and the table says so.
- **3367-C01.** A question, the password card, the archive card and the print panel take only a key pressed after a frame of them was on the screen. The
  toolkit windows' dialogues drop what comes before their first paint.
- **3367-C02, C03, C07.** In the confined quorra window `r` waits as every letter does, a click ends the lost keyboard as it is carried out, and a worker
  that ends under a click leaves the keyboard lost.
- **3359-C01, C02, C09.** `in_order::Order` says which tab comes to the front with each command. A file that opens in a tab behind renews that tab alone.
- **3359-C03, C04, C05.** A print that waited shows its own document and what waited behind it comes after; a drag ends only as its tab is left; what is
  for a tab is held with the file in it.
- **3359-C06 to C08.** The confined GTK window lets its gestures, its note's editor and its archive choice go with the file they were for.
- **A crash found by the suite.** In the confined GTK window a note's editor taken down under the pointer raised GTK's arrival over the page inside the
  same call, on a window already borrowed, and the program ended. An arrival then is let go, as a leave is.
- **The join's lints.** Clippy is red on the base in `pdf-model` and `pdf-transform`, in files round 3366 is writing and mends; it was run here over the
  viewer crates alone, where a test's pairs taken by hand and a name one letter from its neighbour were mended.
- **Not built: how long a press may wait for a page (ADR 10192).** A press behind a page being read holds the window until the page is read. Reading one
  page was timed in the first pages of 159 of the largest cached documents, on a loaded machine: 150 stayed under two seconds, the longest that ended
  took 23, and one passed forty. That is a hang. The smaller rule
  to build: the window waits a bounded time, about a second, and past it says the press was not done because the page is still being read.

**Gates.** Each once, over the nine viewer crates and `print-windows`. Green: `fmt`, rustdoc, clippy with every target (those ten crates alone), the worker
programs, the suites (3478 tests; one ended the program, mended above, and `viewer-gtk`'s suite then ran again whole and green), the Windows lint of the crates that
build there, `dotnet-check`, the fuzz targets' check, `fixed_documents`, `corpus`, `launch_path` by its counted rows. Red, none of it this round's: the Windows lint of the whole
workspace stops at `pdf-model`'s lints; the engine suite's `a_keystroke_script_that_sets_rc_false_rejects_the_character` ran past its 100 ms on a loaded machine and passed alone;
conformance has three (seven unmarked defaults in `pdf-syntax` and `pdf-model`, a quotation without its clause in `pdf-signature`'s tests, twenty
teaching stages of other rounds' files); `accessibility_census` on `issue15716.pdf` and `selection_census` on four documents, as round 3347 found them;
`turn_path` on `find_page_kinstructions`, 15.75 under its band (Q2821). Not run: `raster_golden`, `drawn_while_read`, the clock rows.
