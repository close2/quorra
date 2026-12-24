# 9878 — A soft mask reaches as far as its clip admits

Status: accepted, 2026-12-23; the built parts are `soft_mask.rs` (`chain_reach`) and `mask_cache.rs`
(`ChainBounds::meet`).
Context: ADRs 0476, 0783, 6381; review 3198, finding R14.

## The question

`render-cpu` asks how many rows a soft mask can be read on before it builds one. The answer was the
intersection of the bounds of the clips' paths. The clip mask itself is built from bounds that also
hold the room ISO 32000-2 §10.7.4 needs, under which a clip of no height still admits the pixels it
touches. So a mask could be built too short for the clip it was read through, and a mark lost its row.

## Decision

**The reach is the clip cache's own bounds, computed by the same step.** `ChainBounds::meet` is what
the clip mask's build uses, and the reach folds it over the chain. There is one derivation of what a
clip admits, and a change to it moves both.

## What was not chosen

Adding a row of outset to the second derivation. It would agree today and part again at the next change
to the first.

## Consequences

A soft mask may be built a row or two taller. No pixel that was drawn changes.
