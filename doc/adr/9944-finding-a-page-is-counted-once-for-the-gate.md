# 9944 — Finding a page is counted, once for the gate

Status: accepted. Session 3264. Review 3263 finding C07. Amends ADR 9609 (its list of what stays uncounted). No existing band moves; one
new one is taken. Clauses: ISO 32000-2 §7.7.3.1, §7.7.3.2, §7.7.3.4. Code: `crates/render-raster/tests/turn_path.rs` (`count_the_finding`),
`tests/support/flat_pages.rs`, `doc/checks/turn-path.toml` (`find_page_kinstructions`).

## Context

A row's figure is the difference of two children, and both have looked the page up where the first of them stops. So finding the page
was in no row, and ADR 9609 did not list it. A lookup that walked every page before the one asked for would have made each turn deep in
a long document dearer, with every row inside its band.

## Decision

**The lookup has a count of its own**, taken by the same difference on a document the gate writes: 4000 pages under one page tree node,
the last of them found with the page before it found already. It is made as `viewer-core` makes it, through a `Pages` made for the
gesture.

**Not in the rows.** To move the lookup behind the point where the first child stops would have moved ten bands, and in documents
whose trees are shallow the cost it was moved for would not show.

## The band

Six pairs of children read 6367.38 to 6367.51 thousand instructions. The band is that range widened by one per cent, 6303 .. 6432.

**The lookup is a walk over the leaves before the page.** The same 4000 pages under nodes of 63 read 102.8. `find_leaf` passes over a
subtree by its `/Count` (§7.7.3.2) and has to look at each leaf, about 1.6 thousand instructions each. So the cost this row guards is
one a turn in a flat tree pays today, and it was in no row. Whether a document should remember where its leaves are is a question for
`pdf-model`, not settled here; a change that answers it moves this band on purpose.
