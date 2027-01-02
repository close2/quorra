# 3557 — The pages of an open document in another order

2027-01-01, `pdf-viewer-lane7`, `round-3557` on `38a46347b` with the ninth train (`fc52258d8`) merged. ADR 11675; 11676 to 11684 and Q3020 are unused.

- **The design first** (ADR 11675). The order stands in the view state with the pages an import added, since the two answer one question: what
  is open. A page has three names: its place in what is open, a bare number that every window says; its place in the file's tree, a type of its
  own; and the page itself, which the log names and which follows it wherever it goes. An added page can be another file's already, so an order
  can hold pages of another document.
- **Deleted, moved, turned, duplicated**, for a set of pages, each one step to undo. The page in front, the way back, the selection and the finds
  follow their page. What led to a deleted page is counted and told once.
- **Saved as an update.** The longest run of pages that stand right stays where it is and the others are written. What a page inherited goes with
  it, labels and bookmarks are written only where they change, and the clean copy holds nothing of a deleted page.
- **In every window's table**: *Delete Pages* (Ctrl+Shift+D), *Rotate Pages*, *Duplicate Page*, *Move Page Up*, *Move Page Down*, for the page in
  front. The heading and the tab *Pages* appear with them. `tools/drive-windows.sh --step pages_in_order` does it in three windows and reads the
  saved file.
- **Three faults the tests found in this round's own work.** A node of the page tree was freed with a page, because the table of page numbers
  names nodes too. A comment deleted or moved on a page that is then deleted kept the document from being saved: a save asks that every edit is
  held, and that one had gone with its page. And a duplicate was refused for the same reason.
- **Not done.** Choosing several pages in the panel, the grid and dragging. The list of pages in the side panel begins at its top again after a
  change. A deleted page's structure elements stay in the file and say nothing. Nobody has looked at the commands on Windows.

**Gates.** `final.sh`, one run: fmt, clippy with warnings as errors, the workspace check, the workers, the Windows lint, rustdoc and the fuzz
targets' check exit 0. Tests of `pdf-model`, `viewer-core`, `viewer-seat`, `viewer-confined`, `viewer-host`, `viewer-ffi`, `viewer-ui`,
`viewer-gtk` and `viewer-qt`: 8500 passed, none failed. The script engine's tests exit 0. Conformance without `records` exits 0, and `records` was
run alone after this was written. Before that run, and after the last change to a source file: `corpus`, `raster_golden` and `drawn_while_read` exit 0, and
`pdf-archive-convert` passed 2011. The drive's step: 24 lines in three windows, all *works*. `turn_path` and `launch_path` exit 0 by their counted rows.

**`confined_path` is red, and was before this round.** Nine figures stand past an upper edge. The commit this round began on, built and run on the
same day, is past it in eight of them, by the same amounts to 0.03 thousand instructions and 0.01 MiB. The ninth is this round's alone: `frame_anon_mib` on
BPC, 3.715 where the band ends at 3.7 and the commit before has 3.668. That is one run of each, and other rows of memory differ by half a MiB
either way between the two, so it is not shown to be a cost of this round nor shown not to be. Every figure of the worker's instructions is in band. No band was moved.
