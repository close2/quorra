# 10141 — A page stands on a whole device pixel

Status: accepted. Session 3307. Review 3303's P03, its first step. Extends ADR 1865 from what a toolkit
window shows to where the viewer says a page is.

Code: `crates/viewer-core/src/layout.rs` (`whole`, `along`, `anchor_top`, `gap_at`).

## Context

A page is drawn on a grid of its own, a whole number of device pixels each way, and was then placed at
whatever fraction the centring and the scroll gave: half a pixel where the slack beside it is odd, any
fraction after a touchpad's scroll, and a different one for each page of a column where the display's
scale made the gap between them a fraction. The toolkit windows rounded that place before showing the
page (ADR 1865), so what the viewer answered and what the window showed were half a pixel apart. `quorra`
drew the page at the fraction, and stood in for it at the rounded place, so text could move by half a
pixel as the frame replaced its stand-in.

ISO 32000-2 says nothing about how a page meets a window's pixels. This is a choice.

## Decision

**A page's edge stands on the whole device pixel nearest the place the centring and the scroll give it,
and the gap between two pages is a whole number of them.** It is decided in the arrangement, so every
window, every question about where a page is, and every pointer answer read the same place.

**The scroll keeps its fraction.** Only the place is rounded, so eight scrolls of a quarter of a pixel
move a page by two. A zoom about a point holds the point to within half a pixel, as it did in the windows
that rounded.

What it buys beyond the edge being sharp: between two steps of a scroll every page moves by one whole
number, so the view reached is the view left, moved, wherever the two overlap. A stand-in, which is the
last frame moved, and the frame that replaces it then agree (ADR 0391).

## What it costs

A page may stand half a pixel from where the arithmetic puts it, and a gap up to half a pixel from eight
logical ones. No instruction worth counting.

## What shows it

`crates/viewer-core/tests/whole_pixel_places.rs`: a column and a spread on a display of 1.1, scrolled by
fractions down and back, with every page on a whole pixel at every step and no page moving against
another; quarters of a pixel adding up; a centred page.
`crates/render-raster/tests/a_moved_frame_is_the_frame_there.rs`: on each coverage lane a frame moved by whole rows is the frame drawn
there, to one level, and half a pixel further it is not.

**Pixels move in a window** wherever a page stood on a fraction. No document's raster changes: a page's
own target has no place in it.
