# 3555 — An errand begins without a document

2027-01-01, `pdf-viewer-lane4`, `round-3555`, on 4d38c2001.

The start page, the dialogue of *Make Smaller…*, the chooser of an archive file and *Black Out…* were there before. New is that the start page leads to them and that something follows them.

- **Three tiles on the start page** ([ADR 11657](../adr/11657-an-errand-is-done-in-the-window-without-a-document-and-no-page-is-drawn.md)), in GTK, Qt and `quorra`'s own window, from one table: *Make Smaller…*, *Make an Archive Copy…*, *Black Out…*. The first two are done in that window and no page is drawn; the third opens the document with the tool in the hand.
  `--errand smaller file.pdf` leads to the same dialogue.
- **The line at the end** ([ADR 11658](../adr/11658-what-can-be-done-with-a-written-file-stands-in-the-line-that-says-so.md)): *Open · Show in Folder · Send… · Next…*, for every command that writes a file, without a document and with one.
- **The C interface has both** ([ADR 11659](../adr/11659-errands-through-the-c-interface-are-a-window-never-given-a-size.md)), with the .NET declarations. The Windows window does not draw them yet.
- **Found by the drive**: GTK's start page did not hear a key let go that had gone down in one of its dialogues, so the next dialogue took the next Enter for that key held down. It hears it now. In `quorra` a tile was chosen by a press and carried out by a second one on a button; now one press does it, as on a button.
- **Not driven**: a file dropped on a tile, which the drive's tool cannot carry. The rule behind it is tested without a window. A `quorra` window is not told where a file falls, so there it belongs to the card that is up.

Left for the next round: the Windows window, and *Keep These Steps…*.

**Gates.** Clippy of `viewer-host`, `viewer-ffi`, `viewer-gtk`, `viewer-qt` and `viewer-ui` with `-D warnings`, the Windows lint, rustdoc of the five and `tools/dotnet-check.sh`: exit 0; rustdoc after three links were mended. `cargo nextest` over the five: 2617 run, 2617 passed. Conformance without the records: 610 run, 609 passed;
the other was a citation in a comment, which was mended and passed then. `launch_path`: exit 0, 49 figures inside their bands. `tools/drive-windows.sh --step errand_tiles`: GTK, Qt and `quorra` 4 works each, 0 wrong. `--step errands`: GTK 0 wrong; in Qt and `quorra` the two lines of what was changed after a
signature were wrong in a run without `pdf-difference-worker` beside the programs, and were not run again with it, which in GTK made the same two right; every other line works.
