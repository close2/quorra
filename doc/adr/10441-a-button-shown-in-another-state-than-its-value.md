# 10441 — A button shown in another state than its value is said

Status: accepted. Session 3378. Finding 3363-N01, in part. Clauses: ISO 32000-2 §12.7.5.2.3, §12.7.5.2.4, §12.8.2.2.2 Table 257.
Amends ADR 10385.

## Context

Level 2 permits a field to be drawn again, and nothing asked whether the drawing shows the field's value. A form may so hold one answer
and show another.

## Decision

1. **A check box or a radio button is asked.** "The value of the V key shall also be the value of the AS key", so one that an update
   put in another state than its field's value names is said, beside the level. The level is not moved: Table 257 ranks the writing,
   and names no condition on what is written. One that differed when it was signed is not the update's.
2. **Any other field is not asked, and the report says so.** The words an appearance draws are codes of its fonts, and `pdf-signature`
   reads no fonts.

## Not chosen

*Comparing text now.* It belongs in `viewer-core`, over a text reading of one appearance stream that `pdf-model` does not offer: the
one it has reads a page. A script that formats a value (`AFNumber_Format`) makes the two differ in an honest file, so the difference
can only be said. The design is in finding 3378-N01.

Test: `what_an_added_object_needs::a_button_shown_in_another_state_than_its_value_is_said`.
