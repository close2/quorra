# 10499 — An object an update wrote unreadably is a change nobody ranks

Status: accepted. Session 3391. Finding 3390-C03, and what stood beside it. Clauses: ISO 32000-2 §7.3.9, §7.3.10, §7.5.7, §12.8.2.2.2.
Completes ADR 9959; amends ADRs 10440 and 10470.

## Context

This reader has two answers for an object it cannot read where the table files it: the last writing of that object whose header it can
read, or null. The comparison took either for what the update says:

- an action written again as a script in a damaged dictionary read as null, and so as an action taken away, permitted at level 3. A value
  passed so at level 2, and an appearance as one that is not there;
- where the signed object has a header of its own, that one was read in its place, and the update counted as having written it again
  unchanged, permitted at every level. A page object could be replaced so.

A program that repairs what this one gives up on shows what the update wrote. ADR 9959 has this rule for an object no table moved.

## Decision

1. **An object the updates wrote and this reader could not read is one nobody can rank**, at every level, and the report says that a
   later update wrote it in a way this program cannot read.
2. It is so where the reader finds the object nowhere, and where what it finds is an older writing than the one the entry is for: it stands
   in the signed bytes although the entry points past them, or a damaged dictionary of that number stands after it. `Document::found_at`
   answers where an object was found, and is asked only of a changed object that reads as null or was not found at its entry.
3. **An entry that is some bytes off its own object leads to it all the same**: the object found stands among the updates.
4. An object that nothing leads to stays outside the document, readable or not (ADR 9957).

## Not chosen

*Asking the log of repairs.* It holds a bounded number of sites, and says that an object did not parse once and not which writing.

## Consequences

An honest update refused by this is one whose program wrote a broken object, or an entry for an object that it never wrote and that the
document names. Nothing can be said of what such an update did. An object damaged when it was signed, and left as it was, is no change.

Tests: `what_reads_otherwise::an_object_an_update_wrote_unreadably_is_not_taken_away` and
`::a_signed_object_read_in_place_of_a_damaged_one_is_changed`.
