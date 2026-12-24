# 9988 — An array of numbers is read no further than an element that is none

Status: accepted. Session 3275. Review 3231's S01. Clauses: ISO 32000-2 §7.10.2 to §7.10.4, §8.6.5, §8.7.3.1, §8.7.4.3, §8.9.5.2, §11.6.5.2,
§11.6.5.3, §9.6.4. Code: `pdf-colour` (`function.rs`, `shading.rs`, `mesh.rs`, `colour/`), `pdf-model` (`image/`, `soft_mask.rs`, `type3.rs`,
`content/pattern/tiling.rs`, `xfa/generated.rs`).

## Context

Fourteen readers of a `/Decode`, a `/BBox`, a `/Range` and their like dropped an element that is no number and closed the gap. In these
arrays a value's meaning is its place, so every later value then stood for the one before it: `/Decode [/x 1 0]` turned a soft mask over.

## Decision

**Each of them stops at the first element that is no number.** What stands before it keeps its place. What follows is unstated, and the entry's
own rule for a short array holds: a default, a refusal by name, or a pair left at its default. Shading `/Coords` already read so.

Not chosen: refusing the whole array. An image's `/Decode` is honoured as far as it goes where it is short, and this is the same case.

`/Rect` in `view/script_annotations.rs` and in `pdfua.rs` read the old way still; both files belong to other rounds' work.

## What shows it

One test in each of `function.rs`, `shading.rs` and `tests/image_masks.rs`, which fail with the dropping put back.
