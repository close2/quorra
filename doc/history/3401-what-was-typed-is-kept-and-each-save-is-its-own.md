# 3401 — What was typed is kept, and each save is its own

2026-12-27, `pdf-viewer-lane7`, `round-3401` at `07d9a8fc5`. Findings 3174-H16, H17, H18, H23, H24, H25, 3206-W08 and 3349-F01.
ADRs 10546 to 10550. ADRs 10551 to 10553 and Q2896 are not used.

- **F01.** Each save has a number, and the word that it is on disk names it. With two in flight, one failing, an edit between them, or a
  close while both wait, the mark says what is in no file. The confined protocol went one step, to `PDFVCF41`.
- **H24.** A note's editor in both GTK windows and in Qt follows the note. The two windows that draw their own text read the value at each key
  and had no such fault; the Windows host has no note editor; there is no macOS host.
- **H23.** U+0000 is shown as U+001A in GTK's controls, notes and rows, and a key changes only what it changes. The C interface puts the
  document's character back too. Found beside it: Qt's editors turned every no-break space of a value into a space.
- **H16, H17, H18, H25.** The header states every array's length; no bytes need no pointer; floats that are no number are refused;
  `QUORRA_DUPLEX_INHERIT` gives the document's sides back. The list above `quorra_owed_text` was complete already.
- **W08.** One function cuts every name made from another. Found beside it: a conversion wrote over an earlier file of its name, which
  two cut names could share; it takes the next free name now.

- **A test that tested nothing.** `save_of_a_file_on_disk`'s signed store named no anchor, so nothing was ever stored; it trusts one now.

Left: `pdf-vfs`' listing names are not cut (another round's file); `quorra_set_free_text` cannot tell a document's U+0000, since no question
names a free text by number; a worker can still say a document is not dirty.

**Gates.** fmt 0, clippy 101 at `pdf-model/src/pdfua/filing.rs:101` (the base's) and 0 with that lint allowed, bins 0, rustdoc 0, .NET 0,
fuzz 0. Windows lint 101 at the same line and at `viewer-core/tests/report_beside_the_document.rs:138` (the base's), 0 with the two allowed.
Tests 6419 of 6421: one expected value of a new test was wrong and is mended (`pdf-transform`'s library tests and clippy 0 after it),
one device test of `viewer-gtk` ran out of time under load and passes alone. conformance 100: only stage 1 of
`how-a-page-lands-on-the-screen.md`, stale by files this round did not touch. Walks: `gate`, `split_corpus`, `drawn_ahead_in_strips`,
`selection_census`, `accessibility_census` 0. `turn_path` 101 (`find_page` 15.78, `named_space` 34459.57; no crate of this round is in it).
`launch_path` 101 (three figures, the same in rounds beside this one). `confined_path` 101 on 22 figures: 21 are outside at the base too, measured;
the 22nd is this round's, `save_kib` of `made/a-form-in-a-large-file.pdf` at 0.672 over 0.671, the eight bytes of a save's number.
