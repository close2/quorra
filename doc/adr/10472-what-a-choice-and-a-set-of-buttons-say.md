# 10472 — What a choice and a set of buttons say

Status: accepted. Session 3383. Findings 3382-C04, C08 and C09, 3387-C06. Clauses: ISO 32000-2 §12.7.5.2.4, Tables 229, 233 and 234. Amends ADRs
10435 and 10441.

## Context

Two honest ways to fill in a list were refused, and two ways to have a button say another answer than the form were not said.

## Decision

1. **`/I` written alone is a choice** where it named what the value names before and still does. Table 234 requires the entry "when two
   or more elements in the Opt array have different names but the same export value", so of two such items the other is chosen by it
   alone.
2. **An empty `/I` beside a typed text is one**, in a combo box that takes one (Table 233, bits 18 and 19), where the text is no
   item's name. No item is then selected.
3. **A set of radio buttons is asked as one.** Where the field holds a value whose state one of its buttons has, and none is on, the
   page shows that nothing was chosen, and the report says so. One that is off beside the one that is on says nothing. **The same of a
   value that no button has a state for**, of check boxes as of radio buttons: the form holds an answer and no button shows it. Not
   said are an empty name, which is no answer; a set of which one button states no `/AS` and has the state, since it shows it (ADR
   9798); and a box of a name of its own that takes such a value from the field above, which may speak of the box beside it.
4. A check box with a name of its own that takes its value from the field above (Table 226) is asked where that value changed.
5. A button whose widget changed in another way in the same update is asked too, at whatever level that is ranked.

## Consequences

A program that writes into `/V` a text that is no state, an export value from `/Opt` say, and leaves its buttons off has that said.
Nothing is refused for it.

An `/I` that disagrees with the value stays refused: a reader that goes by it shows another answer.

Tests: `what_an_added_object_needs::an_item_is_chosen_by_its_place_and_a_typed_text_by_none`,
`::a_value_no_button_has_a_state_for_is_said`, `::a_set_of_radio_buttons_with_a_value_and_none_on_is_said` and
`::a_button_shown_in_another_state_than_its_value_is_said`.
