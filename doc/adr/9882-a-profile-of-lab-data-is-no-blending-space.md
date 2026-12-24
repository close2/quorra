# 9882 — A profile of Lab data is no blending space

Status: accepted, 2026-12-23; the built parts are `colour/queries.rs` (`rgb_identity`) and `icc.rs`
(`is_lab_data`).
Context: review 3202, finding L06.

## The question

ISO 32000-2 Table 145 has a transparency group's `/CS` exclude "Lab and lightness-chromaticity ICCBased
colour spaces", and §11.3.4 gives the reason: compositing each component by itself gives nothing
meaningful there. The name `/Lab` was refused. An `/ICCBased` space of three components was taken for an
RGB blending space whatever its profile held, and a profile's header may say its data are `Lab`.

## Decision

**The profile's own data colour space is asked.** One that says `'Lab '` has no RGB identity, so the
group is composited and reported exactly as one that names `/Lab` is. The colours painted in such a space
are converted through the profile as before; only its use to blend in is refused.

## What was not chosen

Listing every lightness-chromaticity signature the ICC defines (`'Luv '`, `'Yxy '`). ISO 32000-2 §8.6.5.5
allows an `/ICCBased` space's data to be Gray, RGB, CMYK or Lab, and any other is no such space at all.

## Consequences

A group whose `/CS` is such a profile is blended in the space around it, and the page says so.
