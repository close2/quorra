# 7694 — `/FitBH` and `/FitBV` show the box from its edge

Session 2936. Status: **accepted**. Context: review 2340's O02; ADRs 0162, 2814 and 2964 decide
`/FitBH`'s `top`, the bounding box and the centring of `/FitB` and `/FitR`, and none decides the
direction a `/FitH`-like form leaves free. Reads ISO 32000-2 §12.3.2.2, Table 149.

## Table 149, by cell

| form | stated | null | the other direction |
|---|---|---|---|
| `/FitH top` | `top` at the window's top edge | "the current value of that parameter shall be retained unchanged" | not stated as a parameter: "fit the entire width of the page within the window" |
| `/FitBH top` | as `/FitH` | as `/FitH` | "fit the entire width of its bounding box within the window" |
| `/FitV left` | `left` at the window's left edge | retained | "fit the entire height of the page within the window" |
| `/FitBV left` | as `/FitV` | as `/FitV` | "fit the entire height of its bounding box within the window" |

The null rule names `top` (or `left`) and nothing else, so it does not reach the other direction,
and the row's own sentence decides it: the magnification makes the box exactly as wide as the
window, and the entire width is within the window at exactly one position — the box's left edge at
the window's left edge. So the other direction is the fitted box's edge: the page's for `/FitH` and
`/FitV`, the bounding box's for `/FitBH` and `/FitBV`.

## What was wrong, and what is built

The other direction was the value retained from the view before. For `/FitH` the clamp hid it on a
single page — a page-width magnification leaves no horizontal room — but in a spread (ADR 7693) the
row is two windows wide and the clamp no longer brings the page's edge in. `/FitBH` magnifies past
the page's width, so a retained left put part of the box outside the window.

`Open::apply_view` now sets that direction to the edge (`destinations::edge_corner`, in the display
list's space where the box is) and counts it as decided. The stated or retained coordinate is read
as before.

## Tests

`destinations_in_a_row.rs`: `fit_bh_puts_the_whole_bounding_box_width_in_the_window`,
`fit_bv_puts_the_whole_bounding_box_height_in_the_window` (both box edges at the window's edges),
and `fit_h_on_the_right_page_of_a_spread_shows_that_page_whole`. The owner's
`destinations_residual_audit.rs` tests of the stated coordinates stand unchanged.
