# Q2683 — What does `as-if-printed` do with an annotation hidden on screen and printed?

Source: round 3178's leftover, round 3184; ADR 9551; `crates/pdf-archive-convert/src/in_place.rs` (`partition_flags`).
Status: **open** — answered when a file `A2683-…` exists beside this one.

## What the rounds found

ISO 32000-2 Table 167 defines `NoView` and `Print` separately. An annotation with both set is not drawn on the screen
and is drawn on paper. ISO 19005-2 section 6.3.2 and ISO 19005-4 section 6.3.2 ask for `Print` set and `NoView`
clear, so the row fails.

`as-if-printed` archives what a printed copy would have carried, and a printed copy carries this annotation. The
profile answers its flag shape, "hidden", with `discard`, so the annotation goes. The shape is one for `Hidden` and
`NoView` alike, whatever `Print` says.

## What the tree does meanwhile

The annotation is removed and named in the report under the loss `hidden-annotation`. An operator's own file can keep
it by answering the "hidden" shape with `preserve`, which also shows the ones no printer drew.

## The ask

Should a fourth shape, `hidden-on-screen` (`NoView` and `Print` set, `Hidden` clear), join the three, which
`as-if-printed` answers by keeping the annotation with `NoView` cleared, and `as-shown` by removing it?
**Recommended: yes.** It is what each profile's name says. The cost is that the archive then shows on the screen a
mark the producer kept off it, which is a change a person looking at both files sees; the report and the history
would say so, as they do for `hidden-on-hover` (`doc/questions/A2551`).
