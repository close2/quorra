# 3559 — An archive is seen beside the document before it is kept

2027-01-01, `pdf-viewer-lane5`, `round-3559` on `6b24da635`. ADRs 11693 to 11697. Of ADR 11054 the second round, and what ADR 11053 still owed.

- **Two documents are compared by what is seen** (ADR 11693), in the worker that compares signed versions: every page drawn twice and held against each other by the
  rule of ADR 11397. `BeforeAndAfter` is the window's half, for every task that writes a document anew.
- **A loss opens its page** (ADR 11695) in GTK, Qt and quorra's own window: as it will be, and as it is now while the space bar or the pointer is held, or with a tick.
  The pages that look different are listed while one reads, and one that nobody announced says so. Looked at in the narrowest window, in letters twice as large and, in
  GTK, dark: a page drawn by Qt was tinted under its frame, GTK's was shrunk, and values were cut off in large letters. All three are mended.
- **`archive --show-changes`** (ADR 11694). Over the corpora, at `as-shown`, five documents had a page that looked different and was not announced.
- **They had one cause, and it is mended** (ADR 11696): a line, a highlight or a drawing by hand that reaches past its `/Rect` was written into a form that cut it off.
  The box and the `/Rect` are now as large as the marks.
- **Answers are kept as a profile, and the dialogue is a command** (ADR 11697). A test runs the copied line in a shell and holds its file against the dialogue's.
- **Through the C interface** `quorra_smaller_picture`, `quorra_window_smaller_hold` and `quorra_window_smaller_back`, and the .NET declarations. The Windows window does
  not use them yet.

**Left.** The Windows window's own drawing of the page. A loss that is a part of the file and not of a page, smoothing for one, names no page; the converter could name
those the picture is drawn on. *Make Smaller…* and black-out do not use the comparison yet.

**Gates.** On `fef4fd19d`, over the eleven crates that changed: fmt, clippy with every warning an error, the workers, the Windows lint, 9978 tests passed and none failed,
the `engine` feature, rustdoc, and the fuzz targets built. The conformance suite had two red there, the census of silent defaults over four lines of `reach.rs` and two
stamps of the walks; the lines are marked, the stages stamped, and the whole suite is green after it. Nothing but comments changed in the code since the tests. The
steps `archive_in_steps` and `archive_seen` of `tools/drive-windows.sh` work in GTK, Qt and quorra's own window; the confined windows do not have the dialogue. `archive_corpus` was not run
and is owed after ADR 11696. The launch and turn walks are the merge's: nothing is read at a launch that was not read before.
