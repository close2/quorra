# 3506 — Marks that cover the tails, a box one can see, and a list that waits

2026-12-30, `pdf-viewer-stack`, branch `round-3506`, on `join-6` (`689cd6a25`).

- **A mark over words covers them whole.** Over a font without a descriptor a highlight, an underline and the boxes of a selection ended at the baseline. The reach now comes from what
  else states it: the program's `hhea`, the published metrics of the fourteen standard fonts, `/FontBBox`, the program's own box, the standard font it resembles. No mark of a page moves
  ([ADR 11362](../adr/11362-what-else-states-how-far-a-font-reaches.md)).
- **A check box without a look is seen in the own window**, and a radio button; on the screen only, never on paper or in a file
  ([ADR 11363](../adr/11363-a-button-the-file-gives-no-look-is-seen-in-the-own-window.md)). A button without any appearance still has no name for being on, so a press turns nothing, in every window.
- **A list of unsaved changes whose document is never opened again** stands until a person throws it away. They are asked after thirty days where the file is gone from a folder that is there,
  after a year otherwise, once ([ADR 11364](../adr/11364-a-list-that-waits-for-its-document-is-asked-about-and-never-cleaned-up.md)).
- **`the_last_picture_stands_until_the_size_wanted_last_is_drawn`** was no slow machine. The test hands the window two sizes its real worker knows nothing of; a line above the page that came
  or went late made the worker send the page once more at the first size, and the test then waited for a size nobody would draw. One `Resize` put in there hung it each time. It waits for the
  drawing itself now, and does not turn the window's loop.
- ***About* is typed in the confined GTK window** as in the open one: the four rows, the title offered from page one, *Save This List*, *Take This Out*, and Undo.
- **The open of a document reads its catalog once less.** Keeping a person's page layout had it read a second time to tell a stated `SinglePage` from none.
  That was nine tenths of a thousand of the instructions the open of `xfa_filled_imm1344e.pdf` had gained.
- **Left.** The confined own-drawn window has no panels at all (ADR 0713), so there is no *About* to type in. The GTK window that once did not come up in 30 s left no log; its cause is not
  known. After a typed title, which is the first row, *About* is built again and scrolls to its top, in the open window too. In the confined GTK window a close still believes its worker about unsaved
  work (3401-N01, ADR 11196).
- **Question.** None; Q2982 is unused.

**Gates.** The whole tests of `pdf-font`, `pdf-model`, `pdf-archive`, `pdf-archive-convert`, `pdf-transform` and the seven viewer crates, their worker programs built first: 12,283 run, 12,283
passed. Clippy with every target and warnings as errors on eleven of these crates, without `pdf-transform`: exit 0. Rustdoc with warnings as errors, formatting, the Windows lint, `cargo check` of the fuzz targets: exit 0.
Conformance whole: 611 of 612 passed; the one was this paragraph, not yet written, and its test passes since. After the tests ran only comments were changed. Counted `launch_path`: exit 101 on the two rows
Q2949 asks about, both below their bands, `PDF20_AN001-BPC.pdf` at 9454.665 and `xfa_filled_imm1344e.pdf` at 3077.143; the 47 others inside, the open of
`xfa_filled_imm1344e.pdf` at 171.867 of 173 where it stood at 172.76. No walk was run.
