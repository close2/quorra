# 3351 — A new object takes no number the file names, and no mark is dropped

2026-12-26, `pdf-viewer-audit3351`, `round-3351` at `4d2711019`. ADRs [10334](../adr/10334-a-new-object-takes-a-number-the-file-does-not-name.md) to
[10338](../adr/10338-a-save-looks-for-every-mark-before-it-hands-over-a-file.md). Mends `3350-C01` to `C05`.

- **C01, C05.** What a writer adds is numbered past every number the file defines, frees, states by `/Size` or names by a reference. In a file cut short the first
  addition had become the lost page, form or part of the page's text. No writer defines the object a lost reference names.
- **C02.** A copy of a rebuilt file with usage rights in an object of their own is written. The rule against a copy that lacks something had counted the
  permissions the copy leaves out on purpose.
- **C04.** A page an import makes of the document's own template takes notes, boxes, markups and files, and they are saved, moved, deleted, undone and redone
  as on any page. An annotation in the form data itself reaches such a page as well. Where no save could write a mark, it is refused before it is made.
- **C03.** A page read in part is written with what was read, also where its `/Annots` is an object of its own.
- **The class.** Every save looks for each mark in the objects it is about to write, and hands over nothing where one is missing. Reading the
  written bytes back was refuted. A test does it instead, for every act on every kind of page of eight kinds of file.

**Gates.** Run by train Y's clerk on the train's merged tree, not by the round. `cargo fmt --all --check`, `clippy --workspace --all-targets -D warnings`, the Windows lint and
`rustdoc -D warnings`: exit 0 after the clerk's mend. The card-free workspace tests: 15530 run, one census of asked page trees red and mended; the crates the mend
touched, run again: 7369 passed. The device workspace tests: 17125 passed. `gates --train`: `save_round_trip` red on two floors one below their
population and green once they were raised to 958 and 956; the writer, merge, split, pages and optimize corpora green.
