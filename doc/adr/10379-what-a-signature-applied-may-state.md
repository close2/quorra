# 10379 — A signature applied is one value shown by one annotation, and states nothing that acts

Status: accepted. Session 3363. Findings 3362-C04, C06 and C07, and three found by the rule of ADR 10378. Clauses: ISO 32000-2
§12.5.2, §12.5.6.19 Table 191, §12.7.4.1 Table 226, §12.7.5.5, §12.8.1 Table 255, §12.8.2.2.2 Table 257. Extends ADRs 9970 and 3938.

## Context

Level 2 permits signing. The comparison asked whether an added signature field held a new signature and not what else it held. So
such a field could carry an action or a layer, a second widget over any text of a page, or a kid of its own that no list names.
Beside it, a change to a field's own entries (the options of a choice, the lock of a signature field) passed at level 3 as "an
annotation modified", since a field and its widget may be one dictionary.

## Decision

1. **An added signature field states the entries of a list and no other** (`STAMP_ENTRIES`, `SEAL_ENTRIES`). `/A`, `/AA` and
   `/OC` are not on it. `/AR.SigFieldData` is: a widespread program writes it, no clause names it, and it holds a string.
2. **One signature has one annotation that shows** (§12.7.5.5), counted by the signature and not by the dictionary, so two
   dictionaries of one value are one. Widgets that show nothing are not counted. An annotation stands on one page (§12.5.2).
3. **A signature names the bytes it covers.** Table 255 requires `/ByteRange` of every signature that is a field's value. An
   object with a `/Contents` and none, a note among them, is no signature applied, and what is no signature under a signature
   field's `/V` is a change.
4. **An entry of the field is the form's.** A field's dictionary may change at level 3 only in what its widget states
   (`WIDGET_ENTRIES`). A choice's options, a length, a name, a lock are placed by nothing.
5. **A field whose widget leaves its page is not an annotation deleted**, whether or not the update also alters it.

6. **A field that waited for its signature may be locked as it is signed.** Its `/F` may gain Print, Locked and LockedContents
   (Table 167, bits 3, 8 and 10) and lose or gain nothing else. Signing programs set them, and none of them changes what is drawn on
   the screen. A field already there gains nothing in `/F` by any other way at level 2.
7. **An added field's `/DR` names what its own seal draws**, as its `/AP` does, so a form named by both is one use and not two.

## Not chosen

*Letting a field that was waiting for its signature gain a tooltip or a field flag as it is signed.* Two held files do (`/TU`, `/Ff`),
neither certified. It is not on level 2's path today either, and it can be added to the list with its reason.

## Consequences

Of 1030 held files read, one adds a signature field with entries of nobody's (`/ImgSrc`, `/W`); it is not certified, so it has no
level to be refused at. Three have a new signature that two fields name; none of them is certified.

Of 29 certified held files compared before and after, one changes its verdict. `MOZILLA-343756-1.pdf` (level 2) goes from refused to
permitted by point 6: its waiting field was signed and its `/F` went from 4 to 132. None goes from permitted to refused.

Tests: `revision::tests::what_a_change_was::an_added_signature_field_states_nothing_that_acts`,
`one_signature_shown_by_two_widgets_is_not_one_signature_applied`, `an_added_signature_field_has_no_kid_but_its_own_widget`,
`a_field_signed_is_not_placed_on_a_second_page`, `an_entry_of_the_field_is_no_modification_of_its_annotation`,
`a_field_taken_off_its_page_is_no_annotation_deleted`, `what_people_do_to_a_signed_file::`
`a_field_signed_is_locked_and_may_name_what_its_seal_draws`, and `every_change_is_permitted_or_reported`.
