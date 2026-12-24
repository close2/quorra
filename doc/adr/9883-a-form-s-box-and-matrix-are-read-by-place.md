# 9883 — A form's box and matrix are read by place

Status: accepted, 2026-12-23; the built part is `content/xobject.rs` (`in_place`).
Context: review 3223, finding T09; review 3231, finding S01.

## The question

`/BBox` and `/Matrix` were read by collecting the numbers of the array and passing over what was not one.
`[0 null 0 50 40]` has four numbers, so it was read as the box `0 0 50 40`, though the file states no
bottom edge and puts 0, 50 and 40 in other places.

## Decision

1. **Each place is read where it stands.** ISO 32000-2 Table 93 gives every place its own meaning, so an
   item that is no number leaves that place unstated and the entry unusable: no clip for a box, the
   default for a matrix. The page reports the entry as malformed, as it did.
2. **A longer array is still read by its first four or six.** Those places are all stated, and what
   follows them has no meaning to take from them.

## What was not chosen

Guessing which item was the stray one. Nothing in the array says.

## Consequences

Only a form with a non-number inside one of the two arrays changes. The same shape elsewhere, in a tiling
pattern's, a page's and a Type 3 font's entries, is read by other code and is still to be done.
