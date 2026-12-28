# 10410 — A printed mesh is joined within a stated number of tries

Status: accepted. Session 3373. Review 3174 finding H20. Clauses: ISO 32000-2 §8.7.4.5.5, §8.7.4.5.6. Extends ADR 3095.

## Context

The XPS writer states a mesh as elements, and moves a corner that lies along another triangle's side onto it, so that no
hairline shows between the two. It compared every side with every corner that starts where the side does. A fan is the figure
in which all of them do: a mesh of `n` triangles round one point costs `n²` comparisons, and a mesh is one short stream.
Deciding which elements lie apart compared every pair of them as well.

## Decision

1. **The corners that leave a point are kept by their direction and their distance**, so a side looks only at those that could
   lie along it, and tries at most `MOST_TRIED_A_SIDE` of them on average over the mesh.
2. **The elements are counted before their sides are joined**, against the count a page may hold already.
3. **Past either bound the shading is a region**: it is drawn as a raster and the report names it, which is what the writer
   does with every shading XPS cannot state. Nothing is left out in silence.
4. **Elements are compared in a sweep** down the page, each with those that share its height and no other.

## Consequences

An ordinary fan is joined as before. A mesh whose sides all lie along each other, which no producer has a use for, is printed
as pixels. The tests count tries and comparisons, not time.
