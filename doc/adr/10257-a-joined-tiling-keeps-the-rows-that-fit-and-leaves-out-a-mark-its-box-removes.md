# 10257 — A joined tiling keeps the rows that fit, and leaves out a mark its box removes

Session 3336. Status: **accepted, built**. Clauses: ISO 32000-2 §8.7.3.1, Table 74. Findings 3337-C06 and 3337-C07, both
against ADR 10202. Context: ADRs 0477, 1507, 4485.
Code: `crates/pdf-model/src/content/pattern/joined.rs`, `crates/pdf-model/src/content/list_budget.rs`,
`crates/pdf-render/src/joined_sites.rs`. Tests: `hostile_budgets`'
`a_tiling_past_the_pages_bytes_keeps_the_rows_that_fit` and
`a_tiling_whose_box_leaves_no_mark_lays_nothing_and_refuses_nothing`; `fine_tilings`, "a rectangle over half the cell and
one past its box".

## The two faults

1. **The page's bytes were asked once a band.** A band is up to sixteen times sixty-four lattice rows. One that did not
   fit was dropped whole, and where it was the first, the tiling drew nothing: the cell's own marks had been taken off the
   list, and the caller was told they were drawn.
2. **A mark wholly outside the box kept the cell from being joined.** The box cut it to an empty path, which has no first
   `m` to repeat, so the whole cell went back to 65 536 copies and its upper rows were refused.

## The decision

1. **The bytes are asked for each row, beside the segments, before the band is laid.** What is asked is all the row will
   be charged: its segments, and the commands, clips and clip paths of the band's blocks. Asking is separate from
   refusing (`list_would_pass` beside `list_past`), because a refusal spends the page. Where not one row
   fits, nothing has been laid or charged and the caller puts the cell back.
2. **A fill cut to nothing is left out.** Where nothing is left the cell paints nothing at any number of sites, so
   none is laid and nothing is reported.

An image is counted as a command a site, which is what a block at the fill's edge lays. A whole block lays one, so a page
of images within a third of its bound may stop some rows early. It is said, and the edge stays straight.
