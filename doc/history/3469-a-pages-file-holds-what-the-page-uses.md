# 3469 — A page's file holds what the page uses, and a mended file is said to be

2026-12-28, `pdf-viewer-lane5`, branch `round-3469`, on `e1808f531`. The first two items of the plan's stage 0 (`doc/questions/A2948`).

- **The split** ([ADR 11059](../adr/11059-a-piece-of-a-document-carries-what-its-pages-use.md), accepted;
  [ADR 11140](../adr/11140-a-page-s-file-holds-what-its-content-names.md)). The cause it named held: 1.45 MB of the page 500 piece were the fonts of the
  form's `/DR`. Two more ways to fonts nobody uses were found behind it, the class map and resources in common, and the time was the structure tree,
  walked for each piece. ISO 32000-2 into single pages: 310 MB where it was 1595 and qpdf writes 318; 19 s of processor time where it was 359.
- **The witness.** 1 123 pages drawn from the source and from the piece at 60 dpi, 52 of the standard and the rest of 673 corpus documents. One differs, and its
  piece is byte for byte what the program wrote before: `T02-02_003_page-tree-different-kids.pdf` names a page twice. No piece of the 673 grew.
- **The mended file** ([ADR 11065](../adr/11065-a-file-that-had-to-be-mended-is-said-to-be-and-can-be-mended-for-good.md), points 1 and 2). Every verb says what had to be mended
  and ends with 3; of the 673 documents 68 did not end with 3 before. 7 is a file that cannot be read, 8 a password that is needed, and
  `quorra-draw` ends by the same table.
- **Left.** Points 3 to 5 of ADR 11065, and 9, which waits for the check of ADR 11055; the window of ADR 11059's point 6. A split of the whole standard is not a gate:
  the counts are in the crate's tests. `Q2954` and ADRs 11141 to 11147 are unused.
- **Teaching.** The five stages and the whole walk of `how-a-document-becomes-pdfa.md` were read again and stamped; stages 2 and 5 were corrected for the statuses
  and the new warnings, and the running example was run.

**Gates.** On `e1808f531` with this round's changes: format exit 0; clippy of the five crates that write files, warnings as errors, exit 0; the workers' build exit 0; the
Windows lint exit 0; the tests of `pdf-transform`, `quorra-transform`, `quorra-draw`, `pdf-archive-convert` and `pdf-vfs` exit 0, 2 988 passed; rustdoc exit 0;
conformance exit 0, 609 passed. No walk ran, `split_corpus` among them: the brief asked for none, and the drawings above were this round's own look.
