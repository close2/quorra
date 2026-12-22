# 9655 — The interaction rows follow what their clauses name

Status: accepted. Session 3196. Review 3172 findings V17, V18, V19 and V23. Clause: ISO 32000-2 §12.3.3, §13.6.3.3 and §8.11.2.1; ISO 19005-2 sections 6.4.3 and 6.9; ISO 19005-4 sections 6.5.1, 6.10 and B.2.2.

**An outline cut short is said** (V17). The outline reader stops at 32 levels and 65 536 items. Both stops were silent,
and the action rows judge the actions it reads. Each is now a cut at the first item not read, `model/outline-depth` and
`model/outline-items`. A `/Next` that leads back to an item already read is not a cut: nothing is unread.

**A signature widget on no page is asked section 6.3.3 whole** (V18). The row returned where there was no appearance
dictionary. It now asks the page rows' own functions whether one is required and whether its `/N` has the right form.
The converter rewrites no annotation that only the field tree reaches, so it refuses such a file by name.

**A 3D reference dictionary is followed one step** (V19). An annotation's `/3DD` may be a dictionary whose own `/3DD` is
the stream. Streams are counted by their object, so one shared by two annotations is one fault.

**An `/OCGs` entry that is no dictionary is no group** (V23). A reference to an object the file does not define is null,
and every `/Order` was failed for leaving it out. The filter stands in the row. `optional_content_groups`, which the
converter completes an `/Order` from, still lists such an entry, so a completed `/Order` may name it too, and it is null
there as well.

Tests: `pdf-archive`'s `interaction_document_rows`: `an_outline_past_a_bound_is_not_fully_read`,
`a_signature_widget_on_no_page_has_an_appearance_of_the_right_shape`,
`a_three_dimensional_stream_is_reached_through_its_reference_dictionary`,
`a_reference_to_nothing_in_ocgs_is_no_group`.
