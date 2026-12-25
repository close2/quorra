# 10155 — A page that lost its reading is not shown from it

Status: accepted. Session 3313. Review 3312's C03, C06 and C07. Amends ADR 10139. What becomes of a page
that is changed while it is read is ADR 10181.

Code: `crates/viewer-core/src/viewer/layout.rs`, `anticipation.rs`, `geometry.rs`,
`crates/viewer-host/src/loading.rs` (`read_on`, `draws_beside_the_read`),
`crates/viewer-host/src/native_window.rs`,
`crates/viewer-ui/src/bin/quorra/dispatch.rs`.

## Context

Some pages are marked by the magnification they are read at: a tiling pattern's cell (§8.7.3.1), a layer
shown between two zooms (§8.11.4.5). A zoom takes such a page's reading away, and the page is read again.
Since ADR 10139 the view moves during that read, and two things followed from it. The window placed the
old marks at the new view, because a page being read still answered with a place. And a command that
waited for the read and then turned no page had the pages uncovered meanwhile read in place.

## Decision

**A page has a revision only while it has a reading.** Whatever takes the reading away while a read is out
takes the revision with it, so the page is unread in every sense the program asks: it is ground on the
screen, it is handed out next, and no old marks of it are placed. A page whose content half is kept
(ADR 2344: only §12.5.3's NoZoom annotations moved) is excepted, since its marks are still its own.

**What a read's landing leaves unread is always handed to a thread.** `read_on` leaves the pages uncovered
for a waiting command only where that command may turn the page, and a turn does not end by reading in place
while a read is still to be handed out (`Viewer::awaits_a_read`).

## What it costs

A page marked by the magnification shows its last picture, unmoved, from the first step of a zoom until one
read of it is in. From then on it is drawn at every step (ADR 10181).

## What shows it

`crates/viewer-host/tests/moving_beside_a_read.rs`:
`a_page_that_lost_its_reading_to_a_zoom_is_not_shown_from_the_old_one`,
`a_page_that_loses_its_reading_beside_a_read_is_handed_out_next` and
`a_tick_behind_a_read_reads_no_page_where_the_window_is_answered`.
