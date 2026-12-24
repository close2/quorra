# 9884 — Every clip over a strip's mark keeps its rows

Status: accepted, 2026-12-23; the built part is `pdf-render`'s `strips.rs` (`clip_segments`).
Context: ADRs 0137, 0139, 1837.

## The question

A page drawn in strips is cut only between rows no oblique edge crosses, since an edge cut at a strip's
border is not always converted to the same coverage. The walk that marks those rows for a mark's clips
stopped after sixteen links and still recorded the links it had seen, so the clips further out were never
marked, under that mark or any later one. Clips nest as deep as a page's `W` operators do.

## Decision

**The walk goes to the root.** It ends at the root or at a clip already seen, whose own ancestors were
marked when it was. So each clip of a page is visited once, and no bound is needed to keep it cheap.

## What was not chosen

A larger bound. Any number leaves the clips past it to be cut through, silently.

## Consequences

A page with more than sixteen nested clips may be cut in fewer places. No page's cost rises beyond one
visit for each clip.
