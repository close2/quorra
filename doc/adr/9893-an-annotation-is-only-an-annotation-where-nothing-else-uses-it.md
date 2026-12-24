# 9893 — An annotation that is something else too is ranked as something else

Status: accepted. Session 3251. Review 3236 finding S01. Clauses: ISO 32000-2 §12.8.2.2.2. Closes what ADR 9830 left
open.

## Context

Table 257's level 3 permits "annotation creation, deletion, and modification". The comparison ranked a changed object an
annotation when the signed revision reached it from a page's `/Annots`. One object may be reached both ways: a catalog's
`/OCProperties` that a page's `/Annots` also names is the document's layers, and an update could switch some off as a
permitted change to an annotation.

## Decision

**A changed annotation is permitted as one only where an annotation, or a field, is all the signed revision used the
object for.** The walk over the signed revision records an object named by an entry that is not one the standard has an
annotation or a field named by. The list of those entries is the standard's: an annotation's `/Popup` and `/IRT`, an
object reference's `/Obj`, the targets of the actions that take an annotation, `/CO`, a signature reference's `/Data`,
and the `/Annots` of a page reached from elsewhere. An object reached any other way is unclassified, and no level
permits that.

## Consequences

An honest annotation is reached by those entries and by no other, so its answer stays. That was read off the standard,
not counted: the census of signed files (ADR 9829) is to be run on this change, and a file it moves names an entry
missing from the list.
