# 9798 — A button's value selects its appearance where the file states no /AS

Status: accepted. Session 3231. Review 3223 finding T03. Clauses: ISO 32000-2 §12.7.5.2.3, §12.7.5.2.4, §12.5.5, Table 166.
Replaces point 1 of ADR 3416 for check boxes and radio buttons; it stands for every other annotation.

## Context

ADR 3416 draws nothing for an `/AP` of states with no `/AS`, and says so. It argued from §12.5.5, whose "reasonable
behaviour (such as displaying nothing)" is for a state that has no appearance. It did not read §12.7.5.2.3: "The V entry in
the field dictionary … holds a name object representing the check box's appearance state, which shall be used to select the
appropriate appearance from the appearance dictionary." `/AS` replaces that answer only where the two "are not equal".

The form's description did read `/V` there, and took any name but `Off` as on, without asking whether this widget has a
state of that name. So a radio set with `/V /b` and no `/AS` was drawn empty and described, announced and submitted with
every button on.

## Decision

- One function names the state a check box or radio button shows, `Field::shown_state`, and the page, the form's
  description, a save and a submission ask it. `/AS` where the file states it; else the state of the value.
- The state of a stored value is found as the state of a value this program sets is: the name `/V` holds where `/N` has that
  state, else `Off`; and with `RadiosInUnison` clear, the first button of the set that has it, since "at most one radio
  button in a field shall be set at a time".
- The missing `/AS` is still said: as a repair where a state was drawn, and as before where nothing was.
- An `/N` that is one stream has no states, so a value has none to miss. The old test asked the stream's own dictionary.

## Consequences

The converter's `selects_no_appearance` leaves button widgets out already and needs no change. An archive written from such
a button has no `/AS` where the source had none.

Tests: `pdf-model` `radios_in_unison`, `a_button_with_no_state_of_its_own_…`. `issue15557.pdf` still draws nothing: its
states are null, and it states no value.
