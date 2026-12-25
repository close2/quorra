# 10094 — An annotation drawn in part is judged by what was drawn, and the rest is said

Status: accepted. 2026-12-25. Review 3295, as audited by review 3304 (finding C04). Clause:
ISO 32000-2 §12.5.6.23.

## Context

ADR 9975 asks the reader where an annotation draws, and counts a mark whose extent cannot be said as
one that meets the region. A redaction interprets each annotation and checks whether its marks meet
a region. But where the reader could not draw *part* of what the file states — a form or content
stream that does not decode, a `Do` on a subtype this reader does not draw, marked content that
hides and is left open — there is no place to judge whether what is missing lay in a region. An
annotation was taken as undrawn only when it drew nothing at all, so one that stayed with an
undrawable mark in it was kept without a word.

## Decision

1. **An annotation is drawn in part where any of its appearance's notes leaves a mark out**, not
   only where it drew nothing (`leaves_a_mark_out`). Such an annotation that stays is counted
   (`Taken::undrawn`), and the report says so so: it could not be drawn whole, so
   whether what is missing lies in a region was not judged.

2. **Which notes count as a mark left out is written out exhaustively**, so that a note added later
   is decided here rather than by default. Text, images, shadings, fonts, content, a damaged content
   stream, a nested annotation and the like count; a missing graphics-state resource, and the notes
   that mean a mark was drawn in another colour, grouping or shape of its own — colour space,
   overprint, soft mask, transparency group, optional content and the rest — do not. A keyword no
   table defines, a form that does not decode at all, and marked content left open are told apart by
   `pdf_model::content::leaves_content_out`, beside the sentences it reads.

3. **It is said and not removed.** The marks that were drawn were held against the region, and its
   `/Rect`; for what is missing the `/Rect` alone was. ADR 9975 counts a mark whose extent cannot be
   said as one that meets the region, and that stands: such a mark is in the drawing, and this is not.

## Not chosen

Taking every annotation the reader cannot draw whole. It would remove
annotations that have nothing in the region and that nobody marked; the person is told instead.

## Consequences

Test: `redact.rs::an_annotation_drawn_in_part_does_not_stay_unsaid`.

Extends ADR 9975.

## Still open

The states an annotation does not show now, and what is seen only while a layer is off, are not
judged (finding C05).
