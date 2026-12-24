# 3261 — Two rounds of written fixes, built and judged

2026-12-24, `pdf-viewer-lane4`, `round-3261` off `5072dd58a`, moved forward to `df4232afa` with the edits standing. Rounds 3255 (the clause fixes of reviews 3202 and the tests of review 3213)
and 3259 (fonts, page numbers, forms data, printing and the windows) wrote fixes they could test only in part; this round compiled, read,
mended and gated them together, and mended the walk lock first.

- **The walk lock** starved: a `--clock` run asked for a file its waiters kept read-locked, so nothing was granted for ninety minutes.
  A walk now queues before it holds the gate (ADR 9933). Cases 16 and 17 of `bounded.sh --self-test`, both red before.
- **Taken in.** Review [3259](../reviews/3259-the-rest-of-the-open-list-read-and-fixed.md); ADRs 9910 to 9913 and 9925 to 9932. Neither
  patch had a compile error; clippy refused twelve lines of 3259's and none of 3255's.
- **Judged, and changed.** ADR 9912's group counts markup annotations only, so a widget that writes `/IRT` and `/RT /Group` is neither
  moved nor deleted with a comment. Undo, a locked member, a member on another page, a reply inside the group and each window's delete
  hold as the ADR states them.
- **Mended.** A password typed during a print (3259-L02, ADR 9930). A field's script held as a stream was still decoded whole by the
  reader of one library call, which 3259's fix had missed and its missing test found (3259-F02). Qt sent an over-long value with carriage
  returns back as an edit when its field was left. A configured stop's test in `quorra-transform` assumed an answer reaches a second site.
- **3225-S01.** A page's fields say at most a mebibyte of text between their widgets, and say so (ADR 9934).
- **Tests of review 3213.** E25, E29, E33 and the other half of E32: a player that says a sound stopped must have stopped it, a field's
  name and value cross to C without a zero byte, and the corpus walks hold what they refuse by name.
  The lists were filled from this round's walks: every name and reason is the one earlier rounds' walks of the same corpus print, so no
  document joined them here. The walk over the PDF/UA samples reads from the input whether there is anything to remove or a second page to
  keep, and names the other fifty-three. 3202-L05 and L07 came with 3259.
- **Red without their fix**, by breaking the code under each: E20, E25, E28's cell and lattice, E29, E32's gate over the operations, E35's `redaction_is_removal`, the
  group's two conditions, the password in both windows, 3225-S01, the three script and embedded-file bounds, the attach and detach
  sentences, Qt's carriage returns.
- **Left.** 3202-L01, a supplied page's own widgets, which touches the display, the form's values and the save: a round of its own.

**Gates.** fmt, clippy, bins, the Windows lint, nextest (9859 passed over 15 crates), the engine tests, rustdoc and the fuzz check: all 0. After
the lists of names were filled, in test files of `pdf-transform` alone, fmt, clippy and both `pdf_ua_claim` suites ran again, 0. Conformance
without `records`: 594 of 594, the twenty-one teaching stages these files made stale re-read and stamped. Walks, all 0: raster_golden
(nothing moved), the held half of script_corpus (382 held, 0 moved, none without its line), corpus, drawn_while_read, split, pages, writer,
merge, optimize, both pdf_ua_claim, archive_corpus, turn_path (counted rows, 12 of 12 inside) and launch_path (49 figures banded). The whole
cache was not walked by script_corpus. An earlier nextest run on a loaded machine missed one clock bound,
`a_close_during_a_frame_returns_without_waiting_for_it`, at 4.564 s; in the rerun of what failed, and in the run above, it passed. `records` alone 0.
