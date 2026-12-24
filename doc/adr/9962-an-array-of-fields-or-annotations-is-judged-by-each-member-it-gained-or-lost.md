# 9962 — An array of fields or annotations is judged by each member it gained or lost

Status: accepted. Session 3271. Audit 3270 finding C02. Clauses: ISO 32000-2 §12.8.2.2.2, §12.7.3, §7.7.3.3. Amends ADRs 3938
and 9702.

## Context

A page's `/Annots`, the form's `/Fields` and the catalog may change for several reasons in one file: a signature, then a
store, then a timestamp. The comparison is of the signed revision with the current one, and an object belongs to the last
update that wrote it. One pass asked whether everything the array gained was validation material and another whether it
was a signature's, and an array that gained both was neither. That is every file with a second signature that was
archived afterwards. Nor was an array recognised that the update made an object of its own.

## Decision

1. **Each member an array gained or lost is judged, and the array takes the weakest operation that covers them all**: a
   timestamp's field, then signing, then an annotation. A member that is none of those leaves the array unclassified.
2. **An array the update wrote as a new object is judged as the page or form that holds it**, against what that held.
3. **An update that added to such an array nothing but a store or a timestamp is not charged with the members earlier
   updates added.** They are judged in their own updates. A member taken away, and one no update wrote, are charged to it,
   because nothing else would report them.
4. An object written again as it stood is no data added, so it does not take the carve-out from an update.
5. The members both states hold must keep their order, which is the order annotations are drawn in.

## Not chosen

Comparing each update with the one before it. It would answer this at its root, and it is another comparison: the
standard asks what became of the document since it was signed, not since the last save.

## Consequences

Several shapes of PAdES B-LT and B-LTA files that no level could rank are now ranked. The census of signed files is
expected to move accordingly, and each file that moves is to be looked at.
