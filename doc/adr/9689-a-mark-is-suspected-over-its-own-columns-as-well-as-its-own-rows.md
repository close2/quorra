# 9689 — A mark is suspected over its own columns as well as its own rows

Session 3207. Status: **accepted**, built in `render-cpu::area`. Completes ADR 1837 across the page; ADR 5798 had moved
the measure's first column to the mark's own.
Clauses: ISO 32000-2 §10.7.4, §8.5.3.3, §8.5.4.

Whether a mark is measured as the set it fills or by the quicker winding sum is decided by looking for an overlap
anywhere in it, because an overlap inside one pixel can show nowhere but in the rows beside it (ADR 1837). The rows
above and below a surface were asked about; the columns right of it were not. A crossing past the last column is folded
on to one cell, where an overlap's deposits cancel, and a surface as tall as the mark returned before looking. Two bands
of 0.4 overlapping by 0.3 inside one pixel were 128 on the page and 204 in a window that cut off the part of the mark
that gave the overlap away. A nested clip converted over its own columns did the same to the clip above it.

**Now** the suspicion is taken over the mark's own columns, from its first on the page to its last, wherever the surface
ends. Where the surface cuts columns off, its own rows are asked about too, since the accumulator that draws them folds
what it cannot hold.

**Kept.** A mark no surface cuts costs one comparison more. A mark whose whole span is past the cell budget is asked over
the surface's columns, as before: there a window may still part from the page, and strips of one page do not, which is
the guarantee `strips::drawn_row_by_row` reads.

**Cost.** A mark cut on its right is accumulated once per surface over its own box, at most the cell budget of 2^22, and
the answer is kept, so all regions of one mark share one entry where each column span had its own (ADR 6309). Counted
with callgrind on one ring drawn through a 512 by 512 window: at 1 500 pixels across, 36.5 to 62.8 million instructions;
at 2 000, 31.5 to 84.7 million; at 4 000, past the budget, 28.8 to 26.2 million. So a window deep inside a large mark
pays about thirteen instructions for each cell of the mark's box. A page drawn whole cuts no mark but those that leave it.

Tests: `render-cpu::window_on_the_page_grid` (a window, and a nested clip), and `area`'s memo test, whose reference now
takes the mark's columns.
