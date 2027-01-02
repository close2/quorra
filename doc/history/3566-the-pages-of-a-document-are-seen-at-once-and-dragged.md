# 3566 — The pages of a document are seen at once and dragged

2027-01-02, `pdf-viewer-lane7`, `round-3566` on `3a6ec04ad`. ADRs 11747, 11748 and 11749; 11750 to 11754 and Q3018 are unused.

- **Every page has its picture** in the list, drawn beside the window when its row is seen and as the page is now.
- **All Pages** gives that list the document's place as a grid, by command or by a double click on the panel's edge, with a slider.
- **Pages are dragged** in the list and the grid, with a line where they land and their number at the pointer; Alt with an arrow, `R`, Shift+`R`,
  Delete, Ctrl+X, Ctrl+C and Ctrl+V do the rest. What a deletion broke is a line with *Show* and *Undo*.
- **In GTK, Qt and quorra's own window**, over one set of rules; eleven calls over the C interface.

**5,000 pages** open their grid in less than a second the first time and in 0.08 to 0.40 s after that, which is as with 42 pages to within the
machine's noise (ADR 11748). GTK took two seconds at first.

**Found by driving it.** GTK went down as soon as the grid was filled: asking a row that is being made for the widget round it frees that widget.
A page turned on its side took a column from GTK's grid, by the theme's margins, and the pages above it out of sight. GTK reckoned a list as two
pages wide, by cells it keeps without a place, so the line stood upright beside a page. With all pages chosen, line and number had the colour
of the ground.

**Looked at** in photographs of the three windows: the line, the edge, a cut, a paste, a copy, a turn, a deletion with its line; 360 by 560, large
text, and dark in GTK and Qt, whose list had not been looked at in dark. `quorra`'s own window has no dark look. `tools/drive-windows.sh --step
page_grid`, `--step page_moved` and `--step pages_chosen` do it in three windows, and the second reads the saved file and opens it again.

**Not done.** Dragging between documents, which is a later item. The Windows window has the calls and no grid. In `quorra`'s own window the slider is
not on the accessibility bus. The line above the page lies over the first row of the grid until it is closed.

**Gates.** `final.sh`, one run: fmt, clippy with warnings as errors, the workspace check, the workers, the Windows lint, the script engine's tests,
rustdoc and the fuzz targets' check exit 0. Tests of `pdf-model`, `viewer-core`, `viewer-seat`, `viewer-confined`, `viewer-host`, `viewer-ffi`,
`viewer-ui`, `viewer-gtk` and `viewer-qt`: 8602 run, two failed. One was a test's list of the first tab's commands, which lacked *All Pages*. The other
was right: a tooltip of the Qt window was set without `plainTip`. Both are mended, and every test of `viewer-host` and `viewer-qt` was run again after
that: 1493 passed. The Windows window's C# did not compile, for a number of the wrong type, and is mended too. The drive's steps `page_moved`,
`pages_chosen` and `page_grid` in three windows: nothing wrong, and one line not offered, the slider of `quorra`'s own window. No corpus was walked.

**Conformance is red in one test**, the teaching walks' stamps: 609 passed, one failed. Twelve stages are stale, and the same twelve were stale on the
commit this round began on. Two more became so here, *How a page lands on the screen*, stage 2, and *How a signature is verified*, stage 4: both were
read again whole, nothing in them had to change, and they are stamped.

**`turn_path` and `launch_path`** ran on sixteen processors, with the name of this machine's processor put into the bands' files for the run and taken
out after it, so nothing is said of a clock. `turn_path`'s counted rows are all inside. **`launch_path` is red in one counted row of 49**:
`bug1815476.pdf`'s `peak_anon_mib` is 21.984 and its floor is 22.000. ADR 9782 records that this row falls under its floor on sixteen processors with no
change to the program. It was not measured on the commit this round began on, and no band was moved.
