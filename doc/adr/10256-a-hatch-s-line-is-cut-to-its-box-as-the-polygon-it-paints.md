# 10256 — A hatch's line is cut to its box as the polygon it paints

Session 3336. Status: **accepted, built**. Clauses: ISO 32000-2 §8.4.3.3 Table 53, §8.7.3.1 Table 74, §11.6.2. Closes the
first point ADR 10202 left open.
Code: `crates/pdf-render/src/joined_sites.rs` (`outlined`, `cut_to_its_clips`). Tests: `render-raster`'s `joined_sites`,
three figures of a line the box cuts, one for each cap; `pdf-model`'s `fine_tilings`, "a ruled line".

## Context

Past the bound on copies a tiling's sites are joined into blocks, and a box that cuts a fill is cut into the fill. A
stroke kept its clip, "because what a stroke covers is the backend's to compute". Every plain hatch is such a stroke:
its lines run from edge to edge of the box, so each block carried a clip of a thousand rectangles.

## Decision

**A stroke of one straight line is stated as the rectangle it paints, and that is cut to the box.** Table 53 has a butt
cap "squared off at the endpoint of the path" and a projecting square one go half the line width further, so
the outline is four corners in the space the width is stated in. It takes the stroke's paint, blend and mask.

It is done only where the clip then goes. A stroke whose box is not a rectangle in its own space stays a stroke.

**What stays a stroke, and why:**

- a round cap, whose outline is curved;
- a second line or a dash, whose pieces can cover one pixel twice where they meet, which a rasteriser would sum;
- a width of zero and stroke adjustment (§10.7.5), which are a device pixel's to say;
- a line of no length, which has no direction to be wide across.

## The measurement

An A4 page ruled every `s` points with lines a fifth of `s` wide. Software Vulkan and the processor, a release build, on a
machine other work was running on. The device's column is the first frame, `examples/lane_diff`'s analytic lane.

| step | list built, before and after | clips | processor's frame | device's first frame |
|---|---|---|---|---|
| 0.5 pt | 3.14 s, 0.15 s | 2944, 1 | 1.82 s, 1.10 s | 5.44 s, 0.17 s |
| 1 pt | 0.26 s, 0.05 s | 768, 1 | 0.85 s, 0.82 s | 1.00 s, 0.23 s |

At half a point the program that draws one page peaked at 311 MB before and 26 MB after. **The card's own
figures are owed**: it was hung for the whole round.

The page's ink at half a point goes from 62.00 to 63.67 of 255, where a grey that covers a fifth, drawn on the page
the same way at two points, reads 64.00. The clip was what took the rest: its boxes are finer than a pixel, and a mark and a clip are met by their two
coverages. At one point and two the ink does not move.
