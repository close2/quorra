# 7938 — An arrow on a multiple-selection list moves its cursor, not its selection

Session 2966. Status: **accepted and built** (`Choosing::cursor`, `App::arrow_on_choices`,
`App::space_on_choices`, `ChoiceList::with_cursor`; test
`an_arrow_on_a_multiple_selection_list_keeps_the_selection`). Answers
`doc/reviews/2375-form-interaction-audit` F08.

ISO 32000-2 Table 233 bit 22, `MultiSelect`: "more than one of the field's option items may be
selected simultaneously"; Table 234's `/I` holds them "sorted in ascending order". quorra's arrow
replaced the whole selection with the one option it stepped to, so a person who had chosen three by
pressing and then scrolled with an arrow kept one, and the next commit wrote that.

The clause states no key. This host takes a native multiple-selection list's: on a list with bit 22
set, an arrow moves a cursor kept apart from the selection (drawn as a ring round its row), Space
toggles the option under the cursor as a press on that row does, and Shift and an arrow adds the
option the cursor reaches. The first arrow steps from the selection, as ADR 1786's step does. A
list selecting one option keeps ADR 1786's arrow, which selects. Every selection made this way is
sent with `Command::Keys` round it where an arrow made it, for Adobe's `event.keyDown` (ADR 1786),
and is committed at once where Table 233 bit 27 asks (ADR 7937).
