# 3225 — A screen reader is told what the page shows

2026-12-22, `pdf-viewer-lane5`, branch `round-3225` on land-Q `ef678c556`. ADRs 9757 to 9764; no question. Twelve findings of
review 3215, from a draft written without a compiler: two compile errors. Each new test was run on the base tree too; the ones
that pass there are named as guards.

- **A03** (ADR 9757): a widget the page does not show answers for no element. **Found on the way**: `present` ignored a hide
  action that *set* Hidden, so an annotation a script hid was still pressed, focused and announced.
- **A04** (ADR 9758): of two sequences over one text the inner one states the language.
- **A05, A14, A16** (ADR 9759): every widget an element names is a node, a field without an element takes the document's
  language, and an annotation's `/Lang ()` states that the language is unknown. The element tree is renumbered when a node is
  put in or taken out, so a cell keeps its `/Headers`; that was a written limit before.
- **A11** (ADR 9760): a page's content is looked up. A table of 3840 cells costs 389 M instructions, not 2538 M.
- **A10** (ADR 9761): rows on other pages are counted and not kept. The last page of a table of 1200 rows had no rows and has
  them. The count stops at 65 536 elements, not the draft's 262 144, which cost 4.0 G instructions a page.
- **A12** (ADR 9762): a page's lists are published up to 65 536 options.
- **A07** (ADR 9763): a printed field is announced as the field it was. Its `/Desc` is the name where the element has none, and
  the description otherwise; ADR 2978 made it the description always.
- **A08, A09** (ADR 9764): an element is read in its own order, and a line runs in any direction. Whether a glyph stands in a
  vertical line is the font's stated writing mode; the draft guessed it from the boxes. A vertical document of 940 lines of one
  character reads in 4.
- **A17**: documentation returned to its items; no test can see it.
- **Siblings.** `tools/pdf-retrieve` searched every glyph for each item and uses the index now.
- **Guards**, green on the base: `a_cell_the_parent_tree_leaves_out…`, `a_language_inside_replaced_content…`,
  `characters_a_line_apart…`. The first two fail with their fix taken out.
- **Left**, filed as 3225-S01 to S03: a field's value is copied to each of its widgets; nested empty `/Alt` sequences; a number
  of several digits in right-to-left text.

**Gates.** On the final source: fmt, clippy, bins, Windows lint, nextest (10187 passed), rustdoc, programs, `turn_path`,
`launch_path` (49 counted figures, none outside), fuzz check, `corpus`, `raster_golden` and `drawn_while_read` 0. No expected
audit failure exists and none was met. Conformance 100: 576 of 577, the teaching stamps alone, stale on the base since trains
N, O and P and owed to the merge. Both walks are 0 on the base tree too. The `records` test was run alone after this paragraph: 0.
