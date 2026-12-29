# 11185 — The items chosen in a list may be an object of their own

Status: accepted. Session 3478. Finding 3383-N01. Extends ADRs 10435 and 10470. Clauses: ISO 32000-2 §7.3.10, §12.7.5.4 (Table 234),
§12.8.2.2.2 (Table 257). Code: `says_the_value_of` in `crates/pdf-signature/src/revision/part.rs`.

## The question

A choice field says its value a second time in `/I`, and says in `/TI` which option is seen first. Written in the field, they change with
the value and are filling in. Written as objects of their own (§7.3.10 permits it of any entry), the same update was called a change
no level permits.

## Decision

**An object that nothing but the `/I` or `/TI` of choice fields names is judged as the entry is**: by the value the field has after the
update. So another item beside another value is filling in, and another item beside the same value is refused, unless the field names
two items of one export value, as before. `/Lock` and `/SV` stay refused; they are no filling in.

No file of the corpora is known to do this.

Test: `the_items_chosen_that_are_an_object_of_their_own_are_filled_in`, four updates permitted from level 2 and six refused at all.
