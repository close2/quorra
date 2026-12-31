# 3521 — What is marked is taken out into a new file

2026-12-30, `pdf-viewer-lane5`, `round-3521`. The second part of point 1 of ADR 10954, on a merge of the fourth and fifth trains into the first part.

- **The join**: 8e6242389 merged into `round-3514`'s commit. A copy a window is asked for is one type, `CopyTo`, for the clean copy, the password and this.
- **A mark over words takes those words and no letter beside them.** Measured on thirteen pages: at a line-high mark eight of them lost letters nobody had marked or could not be carried out at all, now none
  ([ADR 11449](../adr/11449-a-mark-over-words-asks-for-those-words-and-for-no-letter-beside-them.md)). The removal still takes every letter its region meets.
- **A mark that ends exactly where its word ends can be carried out.** The second reading of the written file took a letter that only touched for one left behind, by a rounding.
- ***Take Them Out…*** is lit in the Qt, GTK and own-drawn windows: a dialogue says what goes, what stays and what the new file is called, and the locked worker makes it from the document as it stands on the screen
  ([ADR 11451](../adr/11451-take-them-out-says-what-will-happen-before-it-writes-a-new-file.md)). The mark's colour is painted over the emptied place
  ([ADR 11450](../adr/11450-the-marks-colour-is-painted-after-the-removal-where-a-person-asked-for-it.md)).
- **The new file is opened and searched before the line says that the words are gone**, a word still in it is named with its place, and where one place cannot be emptied nothing is written and the page is named
  ([ADR 11452](../adr/11452-the-new-file-is-opened-and-searched-before-it-is-called-done.md)). *Open the New File* and *What Was Taken Out* stand on the line.
- **`quorra-transform redact --black-out`** is the same from the command line.
- **Two errands** in `tools/drive-windows.sh`, by mouse and by key: a word taken out everywhere, and the answer whether it is gone.
- **Not here**: the Windows window, whose header has no act for the dialogue, and the confined windows. Both show the row pale with its reason.


**Gates.** `cargo nextest` over the seven window crates, `pdf-model`, `pdf-transform`, `quorra-transform`, `viewer-accessibility` and `pdf-archive-convert`: 11230 passed. `cargo fmt`, rustdoc and the Windows lint: exit 0. Clippy: one
error, `too_many_lines` on `window_act` in `crates/viewer-gtk/src/host/input.rs`, which the join brought and round 3520 splits; without that lint exit 0. Errands of three windows: 38 work in each, the four of blacking out among them.
`corpus`, `raster_golden` and `drawn_while_read` in the `gates` profile: exit 0. `turn_path`: exit 0. `launch_path`: exit 101, on the two rows of `doc/questions/Q2949` alone, both under their bands. Conformance with its records:
612 passed.
