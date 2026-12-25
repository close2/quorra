# 10063 — An appearance the page does not show is not in the picture

Status: accepted, 2026-12-24; built in `fenced/staying.rs` (`Unshown`). Amends ADR 9980 point 4. Context: review 3290,
finding C11. Test: `tests/archive/the_picture_is_always_had.rs`
(`an_appearance_the_page_does_not_show_is_kept_where_it_is_sound_and_named_where_it_is_lost`).

## The question

Where an annotation's appearance holds a fault, its marks go into the picture of its page and it keeps an appearance
that draws nothing. ISO 32000-2 section 12.5.5 lets an annotation state several, one for each of its states, and the
picture holds the one `/AS` names. All of them were emptied, so a check box lost its tick, and the report said its marks
were in the picture.

## Decision

1. **A state that is not shown and holds no fault keeps its stream.**
2. **One that holds a fault draws nothing and is named**, in the report, its JSON and the file's history, and counted on
   the statement page (`PhotographedPage::states_emptied`).
3. **Which state is shown is what the page shows**, `pdf_model::shown_state`: a button that leaves `/AS` out, which Table 166
   requires, shows the state its field's value names (ADR 9798), and that one is in the picture. Test:
   `the_state_of_a_box_that_states_none_is_the_one_its_value_names`.

## What stays open

Where only a state that is not shown is at fault, the page is still kept as a picture. Emptying the state alone would
answer the requirement and keep the page's text as text, but a site's steps answer a row by the pages they picture, and
none of them empties a stream. That is a step of its own to add, with its own loss.
