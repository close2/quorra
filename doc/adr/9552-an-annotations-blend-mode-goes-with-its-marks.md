# 9552 — An annotation's blend mode goes with its marks

Status: accepted. Session 3178. Review 3166 finding A02. Clauses: ISO 32000-2
§11.6.6, §12.5.2 (Table 166), §12.5.5. Builds on ADRs 1123, 9551.

## Context

Table 166's `/BM` is the mode an annotation is painted onto the page with. The relocation wrote `q cm Do Q`, so
marks painted with `Multiply` covered what they had shown through, and the report said they drew as before.

## Decision

**The mode is set by an `/ExtGState` before the `Do`, over one transparency group.** §12.5.5 composites the
appearance as a group whether or not its stream states a `/Group`; a form without one is therefore invoked by a
wrapper form that states `/Group << /S /Transparency >>`, its `/BBox` the annotation's rectangle and one unit
round it. The producer's stream is not edited. On an appended page there is nothing under the marks to blend
with, so the mode is not written and the row's subject says so.

Tests: `hidden_marks::the_annotations_blend_mode_goes_with_its_marks`, by pixels, with and without a `/Group`.
