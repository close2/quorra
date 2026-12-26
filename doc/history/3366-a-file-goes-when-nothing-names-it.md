# 3366 — A file goes when nothing names it, and a page is found by any object that leads to it

2026-12-26, lane4, `round-3366` on land-Z `7a6062bc5`. Review 3361's C01 to C04, and what round 3358 left of reference chains.

- **C01 held.** What else names a file is asked of the whole document, by one function for the window's save and the transform (ADR 10396).
- **C02 and C03 held.** A file's name is compared as text. One act takes one entry, where the review proposes all of them (ADR 10397).
- **C04 held**, in both places the review names. The same comparison was mended in the listing of a page, the referrers of a deleted page and the
  document parts' bounds (ADR 10398).
- **A page is found by any object that leads to it** (ADR 10399).
- **A redaction of what a chain names is done**, for an image, its mask, a form and a font with its program. The output is that of the
  same file written without chains (ADR 10400).
- **3251-L04 is mended.** Both writers refuse a tree read short; `a_tree_read_short_is_neither_added_to_nor_taken_from` holds it.
- **Red first.** On the base's sources nine of the new tests of `pdf-model` failed and three of the six of `reference_chains.rs`. A file only an
  unreached object names passed there. Not run on the base: the transform's tests in `writer.rs`, the page listed twice (it guards the mend of C04),
  the window's test of two files of one name, and the unit test of `script_annotations`.
- **Reds of the base, mended here**: clippy in seven places of `7809b31fc` and the table of `one_way_to_ask_for_a_page.rs`.
- **Floors.** The save walk saves one document more, `poppler-742-0-fuzzed.pdf`, by `7447200be`; its two floors are raised.
- **Left.** The archive conversion through chains is lane5's. A removal carries a name as text, so of two rows that read alike the first goes.
- ADRs 10396 to 10400 used, 10401 to 10403 free. Q2865 unused.

**Gates.** On the final tree, exit 0: the workspace's tests (12167 passed, 88 skipped), the graphics engine's, the fuzz targets' build,
`fixed_documents`, `corpus`, `writer_corpus`, `merge_corpus`, `optimize_corpus`, `launch_path` (48 figures, 0 outside), and `save_round_trip`
once its floors were raised (958 saved, 0 disagreed). Its floors, one comment and this record changed after the others ran. `turn_path`
exits 101 on `find_page_kinstructions` alone (Q2821). Red by the base, and left:

- lints in the test files of `viewer-ffi` and `viewer-qt` (`6662c7a2c`); the layout of `revocation.rs` in `pdf-signature` (`6d87f11da`);
- two links in the documentation, `numbering.rs:68` (`fb116d3bf`) and `structure/hierarchy.rs:24` (`7809b31fc`);
- in conformance, a quotation at `what_an_added_page_is.rs:35` (`6d87f11da`), six sites of `repair_census`, the teaching stages the base left stale,
  and the records of 3351, 3352, 3355 and 3358, which state no gates.

Page-lands Stage 1 is stale by the base and by this round's `objects.rs`: it is to be read again at the merge. Not run: `raster_golden`,
since no reader that draws changed, and the clock rows.
