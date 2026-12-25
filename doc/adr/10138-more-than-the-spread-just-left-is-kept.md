# 10138 — More than the spread just left is kept

Status: accepted. Session 3307. Review 3303's P04, its third half. Extends ADRs 4228, 4245 and 9201;
`doc/questions/A1203`'s conditions stand.

Code: `crates/viewer-core/src/open/kept.rs`, `crates/viewer-core/src/viewer/read_ahead.rs`.

## Context

ADR 4228 kept one page off the screen and ADR 4245 one spread, priced for a turn: the page left is the
one a turn back wants. A scroll leaves a page at every boundary, so a scroll back over pages it had just
shown read every one of them again. In a column of twelve pages scrolled to its end and back, ten ticks
of the way back read a page.

## Decision

The pages left before the spread just left are kept too, longest left first, inside the budget the kept
pages already have: what the memo leaves of the figure a host states (ADR 9201).

**What goes first, when the room is short, is what is least likely to be wanted**: the pages left
earlier, longest left first; then the pages read ahead, the last read first; then the spread just left.
A read ahead may take the place of a page left earlier and never that of the spread just left, so what
a turn finds is what it found before.

**A page left earlier is charged whole**: its display list and the rasters its interpretation holds. The
spread just left and the read ahead are charged as ADR 4228 charges them, by the list, because there are
at most two spreads of them. A row of pages has no such bound, and a scanned page's list is a few hundred
bytes beside the megabytes its picture holds. Where the memo holds the same raster it is counted twice,
which keeps fewer pages than there is room for and never more.

At most sixty-four pages are kept this way whatever they cost, so that finding one stays a walk of a
short list and an empty page, which costs nothing, does not make the row endless.

The memo comes first, as ADR 9201 has it: after a read that fed the memo, the kept pages are fitted to
what it leaves.

## What it costs

Memory a host already said it would spend. No page is read that was not read before, and nothing runs on
the launch path. The drop is what it was: a change of ink drops every page kept, because each was read
under the ink that has gone, and a budget of zero keeps none.

## What shows it

`crates/viewer-core/tests/read_ahead.rs`: `a_scroll_back_over_pages_left_reads_none_of_them_again` counts
the ticks of the way back that read a page, ten before and none now;
`a_change_of_ink_drops_every_page_left` and `a_memo_budget_of_zero_keeps_none_of_the_pages_left` are the
two bounds. `viewer/read_ahead.rs`'s `the_pages_left_earlier_are_the_first_to_go` holds the order.
