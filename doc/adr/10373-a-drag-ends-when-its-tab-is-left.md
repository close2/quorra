# 10373 — A drag ends when its tab is really left, and only then

Status: accepted. Session 3360. Review 3359's C04. Amends the cost ADR 10348 stated.

Code: `WindowState::park_presentation`, quorra's `App::park`, `crates/viewer-core/src/viewer/pointer.rs`.

## Context

ADR 10348 ended a drag where its tab is parked, since the release goes to whatever is in front by then. A document
opened behind parks the front tab for a moment and gives it back in the same turn. The drag ended there too, with the
button still down over the same page: the annotation stayed where it was and the person was told nothing.

The viewer had the opposite fault. It kept the button's state for itself and not for the document, so a selection
begun in one document was continued by the next move in another.

## Decision

**Parking says whether the front is left for good or for a moment**, and only the first ends the drag.

**The viewer remembers in which file the button went down**, and a drag extends the selection of that file alone.

## What shows it

`crates/viewer-ffi/src/window/annotating_tests.rs`: a drag that outlives a document opened behind, beside the one that
ends with its tab.
