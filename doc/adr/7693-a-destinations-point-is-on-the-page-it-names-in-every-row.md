# 7693 — A destination's point is on the page it names, in every row

Session 2936. Status: **accepted**. Context: review 2340's O01, ADR 0162 (the eight forms become a
magnification and a corner), ADR 0118 (one arithmetic for a page's origin). Reads ISO 32000-2
§12.3.2.2 and Table 149, and Table 29's `/PageLayout`.

## The defect

Table 149 puts a destination's point "at the upper-left corner of the window" of the page the
destination names. `Open::scroll_to` wrote the horizontal scroll as the point's distance from the
named page's own left edge, while `layout::lay` reads the scroll from the left edge of the page's
*row*. In the four two-page arrangements a destination on the right-hand page therefore landed on
the left-hand page whenever the row was wider than the window, which is any `/XYZ` zoom past fit,
any `/FitH`, `/FitR` or `/FitBH`. `window_corner`, which supplies the current value for a null
`left`, had the same error the other way.

## The decision

- `layout::left_in_row` answers how far a page's raster stands from its row's left edge — the
  rasters of the pages before it and a gap after each — from the same `measure` that `lay` and
  `settle_scroll` use, so there is still one arithmetic for where a page is (ADR 0118).
- `scroll_to` adds it to the horizontal scroll it writes; `window_corner` takes it off before
  reading the point back. A null `left` kept across a spread is the same page coordinate on the page
  the jump lands on, which is what "the current value of that parameter" is.
- The vertical scroll needs nothing: pages in a row share their top edge, and the vertical scroll is
  measured from that edge.

## Tests

`crates/viewer-core/tests/destinations_in_a_row.rs`: both pages of a `TwoPageLeft` spread, the
right-hand page after `TwoColumnRight`'s cover page, a null `left` kept across the spread, and
`/FitH` on the right-hand page. Each expected origin is worked from the clause and the fixture.
