# 9663 — An object is the page's own only through resources that are

Status: accepted. Session 3197. Found by round 3192. Clauses: ISO 32000-2 §7.7.3.3, §7.7.3.4, §7.8.3, §12.5.6.23. Builds on
ADRs 1196 and 0255.

## Context

A redaction overwrites an image or a form in place only where the redacted page alone draws it. The proof counted the
references to the object and to the page's `/Resources`, and read that entry on the page only. A dictionary the page
inherits, or one a form names together with another page's form, holds an object referred to once that several pages
draw, so clearing it in place cleared it for all of them.

## Decision

The resources in force (`InForce`) carry their own proof with the names: whether they are the page's, and whether only the
stream now running names them. A dictionary the page inherits is an ancestor's and is not private. An object is owned
where it is referred to once **and** its category table and every resource dictionary down to it are. A soft mask's group
is reached through an `/ExtGState` table, a state and a mask dictionary, any of which may be shared, so what it draws is
always copied.

The listing of images had a sibling: a form with no `/Resources`, drawn by another form, was read against the outer form's
instead of the page's, which is what the interpreter reads it against.

Tests: `redaction_walk_state::an_image_reached_through_a_shared_dictionary_is_cleared_for_one_page_only`,
`an_image_in_a_shared_soft_mask_is_cleared_for_one_page_only`;
`images::tests::a_nested_form_with_no_resources_is_read_against_the_page_s`.
