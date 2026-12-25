# 10083 — A host is handed the fields a person can reach

Session 3297. Status: **accepted**. Extends ADR 3966 from `/OC` to the flags of ADR 9757.
Context: ISO 32000-2 §12.5.3 (Table 167), §12.6.4.11, §8.11.3.3.
Code: `crates/pdf-model/src/form.rs` (`fields`). Test: `crates/pdf-model/tests/actions.rs`
(`a_hidden_widget_is_no_field_of_the_page_until_it_is_shown_again`, failed first).

`form::fields` is what a host lays its controls from, moves the keyboard through and tells
assistive technology of. It left out a widget its `/OC` hides and kept one that is `Hidden`, by the
file's flag or by a hide action: a person could tab into a field that is not on the page. Table 167
says of the flag "do not render the annotation or allow it to interact with the user".

The flags were left unread because `ToggleNoView` changes with the pointer, and a list that
followed it would change as the mouse moved. That is a reason about one flag. `annotation::withheld`
already asks the right question of both: whether the screen neither shows the annotation nor lets a
person reach it. A widget the pointer brings into view can be reached, so it is in the list at all
times; one that is `Hidden`, or `NoView` with no toggle, is not.

`form::delegated_widgets` is built from the same list, so no widget loses its appearance for a
control that was not handed over.

A hidden field keeps everything else: its value is saved, imported, reset, submitted and set by a
script. `save_round_trip` fills a field `fields` lists, and two corpus documents have none but a
`Hidden` one; it shows every widget first, so its population is what it was.
