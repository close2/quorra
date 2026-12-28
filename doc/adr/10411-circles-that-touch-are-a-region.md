# 10411 — A radial shading whose circles touch from inside is a region

Status: accepted. Session 3373. Review 3174 finding H15. Clause: ISO 32000-2 §8.7.4.5.4.

## Context

An XPS radial brush states an origin and an ellipse. Where one of §8.7.4.5.4's circles holds the other, the origin is the
point the two circles shrink to, and it lies inside the ellipse. Where the circles touch from inside, that point is the place
where they touch: it lies *on* the ellipse, and all the colours but the last meet there. What a consumer paints from an origin
on the edge is not stated, and a rounding step puts the origin outside.

## Decision

Circles that touch, to within the rounding of the numbers that state them, are not one brush. They are the named region that
circles standing apart are already, and the page prints them from the raster this reader draws.

## Consequences

A few shadings print as pixels that printed as a brush. Every brush that is written has its origin inside its ellipse.
