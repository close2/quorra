# 10470 — What an annotation names goes and changes with it

Status: accepted. Session 3383. Finding 3382-C05. Clauses: ISO 32000-2 §7.3.10, §7.5.6, §12.8.2.2.2 (Table 257). Extends ADR 10434.

## Context

ADR 10434 admits an object that an added annotation names, a file, a sound or an action, by the table that describes it. Taking the
annotation away and freeing what it named, or writing its action again in place, was refused at every level. Table 257 permits
"annotation creation, deletion, and modification" alike, and a producer that wrote the action in the annotation itself met no refusal.

## Decision

1. An object of the signed revision that an update freed or wrote again is placed as the annotation's **where every entry of that
   revision that names it has it be one and the same part** (`part::Part`). The walk of the signed revision hears each part's entries
   by the table that ADR 10434 has for an added one, `Part::place`, so the two directions have one answer.
2. What it is now has to be that part still, or nothing: freed, or written as null. One this reader could not read is neither (ADR
   10499), and nor is one at another generation, which no signed entry names (§7.3.10). What an update names it by is asked as every other
   name an update writes.
3. It is ranked at level 3 as the annotation's change is, and an action or a script written again is said as one that came with the
   annotation is (ADR 10469).
4. **A field's value that is an object of its own is filling in**, level 2, where only `/V` entries of fields that are no signature
   fields name it. The appearances of those fields are then theirs to be drawn again.
5. Of a widget that is its field too, only the entries the annotation has are its parts. The scripts of `/AA` that a field runs to
   compute or check its value are the form's, and changing one stays a change no level permits.

## Not chosen

*Following the update's names back to an annotation.* The update may name an object anything; what it was is the signed revision's to
say (ADR 9701).

## Consequences

A file that is also in the document's own list of files, or an action the document opens with, is not the annotation's, and freeing it is
reported. A field's `/I`, `/TI`, `/Lock` or `/SV` that is an object of its own and is written again in place is refused, as before.

Such a value is as much that of the fields that inherit it, and a lock on one of them says that it changed (ADR 10498).

Tests: `what_goes_with_an_annotation`, and the objects 21 to 27 of `every_change_is_permitted_or_reported`.
