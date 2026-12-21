# 9378 — A `Q` restores the text matrices only of the text object that saved them

Session 3147. Status: **accepted**. Context: ISO 32000-2 §8.4.2, §9.4.1, §9.4.2 as Errata
Collection 3 amends it (issue #368; ADR 3581 makes the agreed erratum the standard); ADR 0421;
review 2384 finding C06. Code: `crates/pdf-model/src/content/run/machine.rs` (`Saved`,
`SavedText`, `Leftover::into_composed`), `crates/pdf-model/src/content/run/graphics.rs` (`q`,
`Q`), `crates/pdf-model/src/content/run/text_ops.rs` (`BT`). Test: `pdf-model`
`text_state::a_q_restores_the_text_matrices_only_of_the_text_object_that_saved_them`.

## Context

The erratum has `q` and `Q` push and pop `Tm` and `Tlm` "within a text object". The interpreter
saved them at every `q` and put them back at every `Q` inside a text object, whichever entry it
popped. `q BT 50 50 Td Q (A) Tj ET` popped a state saved outside any text object and drew the `A`
at the origin; `BT 50 50 Td q ET BT Q (A) Tj ET` carried the first object's matrices into the
second, which §9.4.1 forbids: they "shall not persist from one text object to the next".

## Decision

A stack entry records the matrices only where its `q` ran in a text object, with that object's
number in the run. A `Q` puts them back only inside the same text object. Both streams above
break §8.4.2's nesting or Figure 9's, so which matrices survive is a repair's choice, and the one
taken keeps the matrices of the object in progress.

A divided stream begins each piece outside any text object and numbers text objects afresh, so
the entries a piece inherits are marked as belonging to none: the reading of the stream whole,
where an ended object's number never comes again.

## Consequences

Well-formed streams, where every `q` inside a text object is closed inside it, draw as before.
