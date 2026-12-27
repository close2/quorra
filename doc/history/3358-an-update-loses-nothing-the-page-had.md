# 3358 — An update loses nothing the page already had

2026-12-26, `pdf-viewer-audit3358`, `round-3358` at `0cfac7412`. ADRs [10362](../adr/10362-a-writer-puts-a-value-back-where-it-stands.md) to
[10366](../adr/10366-what-an-import-brings-has-no-place-in-the-structure-tree.md). Mends `3353-C01` to `C08`.

- **C01.** An object may be only a reference to another. The writers took one step and began an empty list, so a note took every annotation off such a page. One
  function now answers the object that holds a value, and every writer of an update, a copy, a transform and a signature store asks it.
- **C02, C06.** The cross-reference stream of an update no longer takes a number in use where the file's numbers reach the end of a table, and a `/Size` that leaves no
  room is not trusted.
- **C03.** A page added to a file whose tree leads to no page is refused by its own name, and the whole copy is offered.
- **C07.** The guard at saving also asks after moved and retyped annotations and files taken out. What it does not ask is written down.
- **C04, C05.** A page added by form data takes the PDF/UA claim with it. An imported annotation does not keep its key into another file's structure tree.
- **C08.** The matrix has a row for a file of chains, a second save, and a file on disk.
- **Found beside it.** A structure element whose `/K` names an array object kept the element of a deleted annotation or page. A merge of a page named
  through a chain made an empty page.
- **`3329-C07`, `3332-C05`** were mended already, and a test holds them.

**Gates.** Run by train Y's clerk on the train's merged tree, not by the round. `cargo fmt --all --check`, `clippy --workspace --all-targets -D warnings`, the Windows lint and
`rustdoc -D warnings`: exit 0 after the clerk's mend. The card-free workspace tests: 15530 run, one census of asked page trees red and mended; the crates the mend
touched, run again: 7369 passed. The device workspace tests: 17125 passed. `gates --train`: the merge, split, pages, optimize and writer corpora green,
`raster_golden` green; the two whole script corpus walks are due and were not run.
