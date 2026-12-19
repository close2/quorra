# 8837 — A radio set named through a direct parent is filed under its `/Kids`

Session 3073. Status: **accepted** and **built**. Amends ADR 5925. Context: ISO 32000-2 §12.7.5.2.4,
Table 226 (`/Parent`), Table 229 bit 26; review 2496 finding B10. Code:
`crates/pdf-model/src/appearance.rs` (`Field::an_earlier_button_answers_to`, `FirstHolders`). Test:
`pdf-model` `forms_suite` `hostile_forms::a_radio_set_named_through_direct_parents_asks_each_kid_once`.

## Context

ADR 5925 files each set's first holder of each state under the object a widget names as `/Parent`,
and keeps the walk for a widget with no indirect `/Parent`, arguing that its kids are then its own
bytes and the walk linear in the file. That argument fails for a `/Parent` written in place whose
`/Kids` is a reference: Table 226 does not require `/Parent` to be indirect, so 20 000 widgets can
each carry a direct copy of the field naming one shared 20 000-entry array. The walk then resolved
5 × 10^7 kids from a file linear in the set. Planted on `main`, the test's child was killed at its
10 s processor bound.

## Decision

Where no indirect `/Parent` keys the set, the answer is filed under the `/Kids` array when the
dictionary that states it writes it as a reference. The first holders are a function of the array
alone, and a parent and an array are distinct objects, so the two keys cannot meet. A `/Kids` written
in place in every copy is the file's own bytes, so that walk stays and is linear in the file. The
first holder chosen is unchanged.

## Consequences

The direct-parent set draws in 1.2 s of processor time, as the indirect one (0.9 s) does.
