# 3336 — Five pages named by their commits, and a hatch without its clips

2026-12-25, `pdf-viewer-lane4`, `round-3336` at `e30928058`. The five red rows of `fixed_documents`, findings 3337-C06 and
3337-C07, finding 3303-P17, and what ADR 10202 left open. ADRs 10254 to 10257.

- **All five pages are right now, and the rows follow** (ADR 10255). The history between the last green run and today was
  halved by building it: four commits moved ink, each a decision the clause or the owner had made. Every row states its two
  figures. The one page that looks worse, `4605705.pdf`, was judged by its winding numbers worked out in 60 digits.
- **What the halving corrected.** Two causes named from reading were wrong or short: the free text's border came in with
  `bc16cdb7d`, not with the commit that wrote its ADR, and `4605705.pdf` had a third step nobody had named.
- **The new test for `4605705.pdf` was wrong first**: one far corner on the page did not lose the fill on the old
  converter. With far corners on both sides it does, and it was seen red on the commit before the mend.
- **An image placement's uniform and bind group are kept between frames** (ADR 10254). The image page's repeated frame makes
  4 buffers and 2 bind groups, as the median page does; it made 36 and 34. Three wrong caches were tried and each failed a test.
- **A joined hatch keeps the rows that fit in the page's bytes, and a mark outside the cell's box no longer stops the
  joining** (ADR 10257). Three tests red before.
- **A hatch's straight line is cut to its box as the rectangle it paints** (ADR 10256). An A4 page ruled every half point: the
  device's first frame on software Vulkan from 5.44 s to 0.17, the list from 3.14 s to 0.15.
- **`fixed_documents` was run by no merge.** `tools/batch.sh gates --merge` has the stage; the clerks' own list had not.
- **Question.** None. Q2835 and ADRs 10258 to 10261 are unused.

**Gates.** One chain, on the finished tree, over 44 packages. Exit 0: fmt, doc, clippy, bins, the Windows lint, `engine`, the fuzz
check, `fixed_documents` (73 rows), `corpus`, `raster_golden` with no page moved, and `drawn_while_read`. Exit 100: nextest, 15 669 of
15 670 with the graphics tests on software Vulkan; the one is `a_refused_release_leaves_none_of_the_others_held`, which asks for
the card and was refused by the marker of its hang. Exit 100: conformance, 601 of 602, on teaching stages stale over
`content.rs`, `pattern.rs` and `pdf-render`'s `lib.rs`, which this round did not change; one of them also depends on
`pdf-model/src/content`, which it did. None was stamped. **Owed on the card**: the graphics packages' tests, `turn_path`,
`launch_path` (neither was started), and the times of ADRs 10254 and 10256. No clock row was run.
