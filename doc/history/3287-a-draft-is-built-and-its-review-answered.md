# 3287 — A draft is built and its review answered

2026-12-24, `pdf-viewer-lane4`, `round-3287` at `0d6195613`, a snapshot of rounds not yet landed. It builds the draft of round 3286 (ADRs
10034 to 10041) and answers all of review 3288, three of the draft's doubts and one old finding of the XPS writer.

- **C01** (ADR 10042). What a page lookup reads is filed at the entry it was read at, whatever other threads note meanwhile.
- **C02** (ADR 10043) did not hold as worded: no second password was asked and no current file was shown. A locked file's signed revision and
  comparison failed instead, and are opened by the file's own key now. The storing of revocation data failed the same way and is mended
  by the same function, with no test of its own.
- **C05** (ADR 10044). A document a link opens is asked about its requirements, and the host keeps the file while the question stands.
- **C04.** The Windows report, the Qt dialogue and the notes of GTK and Qt say that pages sharing a sheet are printed smaller (ADR 10039).
- **C03** (ADR 10045). A table past the search's bound is unsettled in the PDF/UA-2 check, and is not passed.
- **A page from a second file** is asked about when that file comes (ADR 10046).
- **`Locked` is asked of a subordinate** whose group's primary an import replaces (ADR 10034). An arriving annotation with no `/IRT` still leaves
  the group of the subordinate it replaces; its own file says so, and that stays.
- **A submission** carries `/T`, `/NM` and the dates of an added annotation, and a note's `/Open` that a script closed (ADR 10036).
- **3174-H10** (ADR 10047). A raster mask past the budget is drawn in bands. 3174-H22 was gone with the draft and has its test now.
- **Tests the draft lacked.** A will-print script's value is drawn; it shows only while the print waits for an answer, since a print that begins
  draws again anyway. The element share of a page on a sheet. `/DS` and the bound of H12 were seen red.
- **Not taken.** 3200-P09: each small region draws the page's marks from the first. Leaving marks out needs their reach and the same cut
  in the black and spot planes, which is a round of its own. 3278-L01 waits for round 3274.
- **Red without its fix.** Each new test, except those that name what is new (the two of `serialize_encrypted`, the report's of C04 and
  `a_signed_revision_is_never_opened_from_the_current_files_bytes`) and H12's `every_cell_of_a_long_column_names_the_header_at_its_top`, which is a control.
- **Found and left.** `confined_transport::Host::explain` samples a dead worker's status. Where the pipe breaks before the status is there, a killed
  worker is taken for a broken connection, and the window ends with its edits instead of starting another. `pdf-sandbox` waits; this does not.

**Gates.** The chain gave fmt, clippy, bins, doc, dotnet, fuzz, raster_golden, drawn_while_read, corpus, writer_corpus, turn_path and launch_path 0;
no clock row was taken. Two files were edited while it ran, so its first and last stamps differ. windows and engine 101 (a stale caller in
`end_to_end.rs`) and nextest 101 (E0463: the orchestrator deleted build units) were run again: windows 0, engine 0, nextest 100, 13619 of 13621.
Its two failures: a `QLabel` of this round made outside `plainLabel`, mended, then viewer-qt 130 of 130; and
`the_signatures_report_is_said_once` in viewer-gtk, the defect left above, which passed alone five times.
Conformance 100, 597 of 598: the teaching stages the base made stale. The page walk's 1, 2, 3, 7 and whole, the form's 2, 3, 5, 6 and whole, the
text's 1, 2, 3, 5 and whole, the signature's 3, 4, 5 and whole, the glyph's 1 to 4 and whole, and all of PDF/A are not stamped.
save_round_trip 101: this machine has no poppler-glib. With Debian's package unpacked in scratch it is still 101, and the base alone is too, on
the same `issue9418.pdf`, which this poppler opens and the test's list says it cannot. 88 saves are refused here, 89 on the base, 23 in the list.
