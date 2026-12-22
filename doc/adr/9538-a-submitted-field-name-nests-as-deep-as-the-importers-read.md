# 9538 — A submitted field's name nests as deep as this program's importers read

Session 3176. Status: **accepted** and **built**. Context: ISO 32000-2 §12.7.4.2, §12.7.6.2, §12.7.8.3.1;
review 3170's C13. Code: `crates/pdf-model/src/submission.rs` (`refuse_names_past_the_nesting`,
`Node::places`). Test: `pdf-model`'s `tests/hostile_values.rs`,
`a_name_of_a_hundred_thousand_parts_is_refused_by_name`.

## Context

An FDF nests a `/Kids` dictionary, and an XFDF a `<field>`, for each partial name of §12.7.4.2's fully
qualified name. The writer built one node for each full stop in the name and recursed over them, so one
`/T` of `a.` a hundred thousand times ended the process when the form was submitted.

## Decision

A field whose name has more than `MAX_FIELD_DEPTH` (64) partial names is left out of an FDF or an XFDF and
named on `Submission::owed`. §12.7.4.2 states no most, so the figure is this reader's: it is the depth its
own FDF and XFDF importers follow a field tree to, so nothing is sent that this program could not read
back. An HTML form nests nothing and still carries the name.

Siblings are found through a map from partial name to place rather than by a search, which made n fields
under one parent n^2/2 comparisons. The order written is still the order first met.
