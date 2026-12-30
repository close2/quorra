# 3499 — Notices a person can read

2026-12-30, `pdf-viewer-lane3`, branch `round-3499`, on `e52015d09`.

- **The join.** Saving into the file, recovery and the bar of a task (3494, 3495) and the plain words of the windows (3496) are one tree. Four files conflicted. One sentence of Qt's and GTK's about a form's enlargement
  stood in both and is now `viewer_host::form::enlarged`. The row GTK gives back when a line has gone and the bar of a task lie over the same room and do not disturb each other.
- **One entry for each thing** ([ADR 11307](../adr/11307-notices-has-one-entry-for-each-thing-its-answer-first.md)). A signed form gave one block of thirty sentences. Now each signature is an entry: whose name it is
  in and its date, whether it fits the file, what that means; the facts are folded under *Details* in Qt and GTK, and stand beneath the short part in the own window and over the C interface. What holds for
  all signatures stands once after them. The form, damage, requirements, attached files, a page, a refusal and a warning have the same shape.
- **The core cuts its own report** by what it is about (`Viewer::report`), so no window looks for the beginning of a sentence. The terminal prints what it printed.
- **A line and its entry are one.** Before, a page that lost something was in the list twice, as the terminal's sentence and as the line's longer words, and so was damage.
- ***Copy* takes a whole entry**: a button in Qt and GTK, C in the own window.
- **The own window** broke every line of *Notices* to its card but the first of an entry, and no word longer than the card. Both are held now.
- **GTK's reading for a screen reader.** The test that failed once had found a fault. A reading carries the window's title, and one that crossed before the mark for unsaved changes was in the title was never
  given again: a screen reader went on with the old name. The confined window asks for a reading when its title has changed since the last.

**Gates.** Clippy over the viewer crates and `pdf-signature` exit 0, the Windows lint exit 0, rustdoc with warnings as errors exit 0, `tools/dotnet-check.sh` exit 0. Tests of those crates and
`pdf-script-worker`: 4,972 of 4,974 passed. One failure was a new test that asked a window without a screen for its size; it is mended. The other,
`the_last_picture_stands_until_the_size_wanted_last_is_drawn` of `viewer-gtk`, ran out of its 120 s at a load near 40, as in earlier rounds, and passed in eight of eight repeats; the cause is not known.
`viewer-gtk` and `viewer-ui` whole after that: 755 of 755 passed. Conformance whole: 612 of 612 passed.
Counted `launch_path`: exit 101 in three of three runs, on the two rows Q2949 asks about (the first frame of `xfa_filled_imm1344e.pdf` and of `PDF20_AN001-BPC.pdf`, both below their bands). In the first run the
open of `xfa_filled_imm1344e.pdf` was also outside, 173.765 thousand instructions against 173; the two others gave 172.739 and 172.764, as rounds before this one did. Why one run took a thousand more is not
known. No walk was run.
