# 3407 — Every drawn glyph is still checked, and page one costs what it did

2026-12-27, `pdf-viewer-lane3`, `round-3407` at `0c26da5d4`. A build round on two counted rows of `launch_path` that round 3376's check of
every CFF glyph had put over their bands.

- **The check.** One loop over a charstring's bytes answers for a glyph that calls nothing and escapes nothing, and the walk is asked for the
  rest. What is refused, and by which name, is as it was
  ([ADR 10578](../adr/10578-a-plain-glyph-is-checked-by-one-loop-over-its-bytes.md)).
- **Beside it.** A bare CFF's own encoding is read in one pass, where it was searched from its start for each of the 256 codes.
- **Left.** The Private DICT is read again for each glyph drawn. Keeping it would take the first row below its band, so it waits for a round
  that may move one.
- **`opt_demo.pdf`'s `peak_anon_mib`**, which two other rounds read over its band on bases this one does not have. On this base it stands
  inside: ten medians of nine children read 4.06 to 5.32 MiB, and ten of the final tree 4.23 to 5.46. One child reads anything from 2.23 to
  7.49, at any width of rayon's pool. With one allocator arena the median is about one MiB lower, and a child whose device had allocated
  less before it was marked as up reads more.
- **`named_space_kinstructions`** reads 34,455.6 under a band that ends at 34,457, and is not this round's: at `723240737` it was 34,431.3. The one
  thing the commits since then add to a repeated `cs` is a copy of the list of what the space's reading said, empty or not, and to a mark a
  question about the output intent. That is some seven instructions a mark, read from the difference and not told apart by function,
  because the compiler folds both into their caller. Round 3409 has those files.
- **Question.** None. Q2902 is unused.

**Gates.** On the final source, one run. `fmt` 0, `bins` 0, `engine` 0, `doc` 0, `fuzz` check 0. `nextest` over `pdf-font` and what depends on it:
13,147 of 13,148 passed; `the_last_picture_stands_until_the_size_wanted_last_is_drawn` of `viewer-gtk` ran out of its time on the
loaded machine and passes alone in 2.6 seconds. Clippy over the same set and the Windows lint stop at an unfulfilled `too_many_lines`
expectation in `crates/pdf-model/src/pdfua/filing.rs`, which this round did not touch, so nothing above `pdf-model` was linted; `pdf-font` with its tests is clean by
itself. Conformance without `records`: 605 of 607, red on the base's default in `crates/pdf-model/src/content/colour.rs` (`repair_census`) and on
stamped stages other rounds' files made stale; the two sections this round's files touch were re-read and stamped. The fuzz target `font_draw`
ran 76 seconds from 24 CFF seeds without a finding. `launch_path`, counted: 0 of 48 figures outside. `turn_path`, counted: 1 outside,
`find_page_kinstructions` at 15.75, which was so before and waits for Q2821. `raster_golden`, `corpus` and `drawn_while_read` 0, with no line changed. The
`records` test, alone, after this paragraph: 2 of 3 passed, and
the third names six records of other rounds and not this one.
