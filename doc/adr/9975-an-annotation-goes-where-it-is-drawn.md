# 9975 — An annotation goes with the region it is drawn in

> **Amended by ADR 10094**: an annotation the reader did not draw whole, not only one that drew
> nothing at all, is named in the report where the annotation stays.

Status: accepted. Session 3273. Review 3272 findings C13 and C16. Clauses: ISO 32000-2 §12.5.3 Table 167, §12.5.6.4, §12.5.6.6 to §12.5.6.13,
§12.5.6.23. Amends ADR 3725.

## Context

A redaction took an annotation by its `/Rect`. On a page with `/Rotate` a note turns about the corner of its `/Rect` and is drawn
beside it, and so is any annotation with `NoRotate`. A line, an ink stroke, a polygon, a text markup and a callout state
their marks in default user space, whatever `/Rect` says. What such an annotation drew in the region stayed, with its
appearance and its text, and nothing was said.

## Decision

1. **The reader is asked where it draws the annotation**: each one is interpreted alone on its page, and the boxes of its marks inside
   their clips are held against the region. An annotation goes where a mark or its `/Rect` meets it.
2. A mark whose extent cannot be said counts as one that meets the region.
3. **The words of an annotation that goes are looked for elsewhere in the file** as the page's own are: what was drawn, its
   `/Contents`, the text of its `/RC`, and the text a choice field shows for its value.

## Not chosen

Reading each subtype's points in the redaction: that would be a second answer to where an annotation is drawn, and would
have to follow every change of the first.

Judging by the marks alone: another reader may draw it in its `/Rect`, and the rectangle is where it answers the pointer.

## Consequences

A stroke's box is judged and not its line, so an ink stroke drawn around a region goes with it; the report names each
annotation taken. An annotation that keeps its size on the screen (`NoZoom`) is judged at the size it has at 100%. An annotation
only print shows is judged by its `/Rect`. A page costs one interpretation for each of its annotations that the region's
box does not already take.
