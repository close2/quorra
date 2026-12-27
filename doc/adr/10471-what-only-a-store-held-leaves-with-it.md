# 10471 — What only a store held leaves with it

Status: accepted. Session 3383. Finding 3382-C06. Clauses: ISO 32000-2 §7.7.1, §12.8.2.2.2 (Table 257), §12.8.4.3. Amends ADRs 9957
and 10440.

## Context

One program writes the signed document's store again with a certificate more, and a later one writes a store of its own and names that.
Table 257 sets both updates apart at every level. Together they were refused at every level: the first store was a changed object of the
signed revision, and the current store did not hold it. The table of changes had this among its refusals that are too strict.

## Decision

An object that the signed revision had in its document security store and nowhere else, and that the document leads to no more, is
outside the document (§7.7.1), as an object that an update added and a later one left is. Whether the document leads to it is walked from
the trailer and from the store the catalog now names, through everything the signed store held, changed or not.

This takes the place of ADR 9957's second decision for such an object. That one never calls an object the signed revision defines
outside the document, since an earlier hand may have shown it, and since no longer being led to is itself the change. Neither holds
of a store: nobody was ever shown what only it held, and §12.8.4.3's data serves a check of the signatures, which the store that took
its place now serves.

**The signed store has to be one of the ways to the object.** That no other way leads there is not enough: an annotation's `/P` or a
structure element's `/Pg` may name a number that nothing defined, and an object an update defines under it was held by no store. It is
judged as an object that is named (ADR 9957, decision 3, takes only the *use as a page* from such an entry).

A page is the exception it is elsewhere: a reader that finds none in the tree looks for the objects that say they are one (ADR 9957),
in a `/Type` that may be an object of its own.

## Not chosen

*Asking the state that the update left which wrote the object* (ADR 10357 does so for an extension). It opens a state of the file for
each such update, needs a bound, and comes to the same answer: nobody is led to what the object says.

## Consequences

A store that an update puts under such a dangling number is a store. Left for another by a later update, it is refused, as it was
before this decision: an entry of the signed revision names it. No such file is known.

A store may be freed as it is left. That the new store holds less than the old one is not said here; it waits for Q2855 with a store that
is emptied in place. A store the catalog still names, freed or null, stays a change.

Tests: `what_goes_with_an_annotation::a_store_written_again_and_then_left_is_no_change_to_the_document`;
`what_the_document_leads_to::an_object_a_signed_entry_names_as_its_page_is_not_outside_the_document`,
`::a_page_whose_type_is_its_own_object_is_a_change_as_well`; `every_change_is_permitted_or_reported`, whose second list has one reason less.
