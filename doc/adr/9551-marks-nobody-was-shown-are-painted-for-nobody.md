# 9551 — Marks nobody was shown are painted for nobody

Status: accepted. Session 3178. Review 3166 findings A01 and A05. Clauses: ISO 32000-2
§7.7.3.3, §8.11.3.2, §8.11.3.3, §12.5.3; ISO 19005-2 and ISO 19005-4 sections 6.3.1, 6.3.2. Builds on ADRs 1099,
1123, 1942, 8621, 8942.

## Context

An annotation of a subtype PDF/A forbids goes, and `preserve` puts its normal appearance into the page's content
or on an appended page. Nothing on that path read the annotation's `/F` or `/OC`. So a `Sound` its producer had
marked `Hidden`, or put in a layer that is off, was drawn on the page for everybody.

## Decision

**The profile's answer at `annotations/printable-and-visible` decides for a forbidden annotation that row also
names.** Where the answer removes such an annotation its marks go with it, and the report (`marks_not_kept`) and
`xmpMM:History` name it, in a file that already claims its target too. Where the answer shows it, marks some
device drew are kept (`Print` clear, or `NoView` with `Print`), and an annotation drawn on neither the screen
nor paper is refused by name, or named unkept where the row's `on-failure` is `discard`: painting it would show
everybody what its producer showed nobody, and dropping it is a loss the profile does not take.

**Optional content stays optional.** §8.11.3.3 gives an annotation the `/OC` §8.11.3.2 gives marked content, so
the marks are written inside `/OC /PreservedLayer BDC … EMC` with the annotation's own entry under
`/Properties`, on the page and on an appended page. A layer that is off stays off and can still be turned on.

**The page the marks go back to** (A05). An annotation the same conversion un-hides counts among those standing
over the marks, so they take an appended page (ADR 1123). A `/Contents` holding something that is no reference
sends them there too, and one naming an array object is read as that array: it was nested inside a new array,
which made the output fail.

**Cost and what is left.** `as-if-printed`'s flag answer removes a `NoView` annotation that has `Print` set,
which a printer did draw; that answer is the row's own for every subtype and is not changed here.

Tests: `pdf-archive-convert`'s `hidden_marks::` (nine; every one failed before).
