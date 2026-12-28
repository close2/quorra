# 10498 — An entry a locked field inherits is its own, whatever object holds it

Status: accepted. Session 3391. Finding 3390-C02. Clauses: ISO 32000-2 §7.3.10, §12.7.4.1, §12.8.2.4, Tables 226, 228, 232 and 234.
Extends ADR 9703.

## Context

A field that states no `/V` has that of the field above it. A lock on such a field said that it changed where the field above was written
again, and nothing where the value is an object of its own and that object was: no field's dictionary had moved, and the object belonged to
the field above alone, which the lock does not name. ADR 10470 has the comparison permit this change from level 2 on, so a certified
file with a changed locked value passed both judgements.

## Decision

1. **What an entry names belongs to every field that takes the entry**, and not only to the one that states it. The entries are the
   eight a field may inherit: `/FT`, `/Ff`, `/V`, `/DV`, `/DA`, `/Q`, `/MaxLen` and `/Opt`. What such an object names in turn, a member
   of an array say, is the field's likewise.
2. A field that states its own takes nothing. One it states as null is not stated (§7.3.7).
3. The field above is the one `/Parent` names, whether or not the form lists it. Where a file has another field list this one in its
   `/Kids`, that one is taken as well: a reader may go by either.
4. A field written in its parent's array, where §12.7.4.1 asks for a reference, has what it names counted as its own too.
5. Each object above is asked once for what it states, and each entry is followed once, however many fields take it.

## Consequences

What a lock covers is wider, and a change is reported that was not. An honest update would meet that where it fills in a field whose value
an unlocked field above holds and a locked one takes: the locked field does show another value then.

Whose lock it is makes no difference: a field's `/Lock` states its fields as the transform does (Table 236), and what a signer's
program copies into the `FieldMDP` transform is what is compared.

Tests: `what_a_change_was::an_object_a_locked_field_inherits_is_its_own` and
`::what_a_locked_field_takes_from_beside_the_form_is_its_own`.
