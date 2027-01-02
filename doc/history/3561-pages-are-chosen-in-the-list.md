# 3561 — Pages are chosen in the list of pages

2027-01-02, `pdf-viewer-lane7`, `round-3561` on `f7a4af4fd`. ADR 11705; 11706 to 11714 and Q3018 are unused.

- **One set of rules** (`viewer_host::page_choice`): a press, Shift, Ctrl, Ctrl+A, the arrows with Shift, a drag round pages, and *Choose Pages* with
  the odd, the even, the empty ones, those of one size, a range and the others. GTK, Qt and quorra's own window tell it what was pressed and show
  what it answers; the C interface has eight calls for the same. The commands say how many pages they are for.
- **The list stays where it was after a change.** It gains and loses rows at its end and the others are filled again.
- **Found by driving it.** The search of commands did not find *Delete 3 Pages*, the name the menu shows: a number among the words is understood now.
  After a deletion away from the page in front, the choice fell back to that page and the list ran to it, so a second press would have deleted a
  page out of sight: now the page that stands there is chosen. After the undo the pages that came back are.
- **Looked at** in photographs of the three windows: several chosen each way, a drag round, a move, a deletion and its undo in a scrolled list, the
  range dialogue, and all three in 360 by 560 with large text; GTK in dark. `tools/drive-windows.sh --step pages_chosen` does it in three windows,
  asks the accessibility bus how many are chosen, and reads the saved file.
- **Not done.** The grid and dragging. A page without `/Thumb` has no picture in the list, and in Qt's a rectangle has to touch the name. The Windows
  window does not make the calls. Qt in dark was not looked at.

**Gates.** `final.sh`, one run: fmt, clippy with warnings as errors, the workspace check, the workers, the Windows lint, rustdoc and the fuzz targets'
check exit 0. Tests of `pdf-model`, `viewer-core`, `viewer-seat`, `viewer-confined`, `viewer-host`, `viewer-ffi`, `viewer-ui`, `viewer-gtk` and
`viewer-qt`: 8585 passed, none failed. The script engine's tests exit 0. The drive's step: 24 lines in three windows, all *works*. No corpus was walked.

**Conformance is red in one test**, the teaching walks' stamps: 609 passed, one failed. 23 stages were stale on the commit this round began on. One
more became so here, *How a signature is verified*, stage 4: it was read again whole, nothing in it had to change, and it is stamped. In the others
only the sentences this round's files touch were looked at; one was added to and none is stamped.

**`turn_path` and `launch_path` refuse this machine**: its processor names itself EPYC 7551 now, and the clock bands are of an EPYC 7301. They were run
again with that name put into the bands' files for the run and taken out after it: both exit 0. That says something of their counted rows and
nothing of a clock. Whoever keeps the bands has to take them again.

**`confined_path` is red as on its base.** Eight figures stand past an upper edge, all instructions of the worker. Round 3564 measured the commit it
began on that day and has the same eight to within 0.2 per cent. No band was moved.
