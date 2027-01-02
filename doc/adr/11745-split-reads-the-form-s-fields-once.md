# 11745 — `split` reads the form's fields once

Status: accepted and built. Session 3565. Finishes what ADR 8832 left of review 2500's W11. Clauses: ISO 32000-2 §12.7.4.1, §12.7.4.2, §14.7.
Code: `crates/pdf-transform/src/form_subset.rs` (`FormFields`), `crates/pdf-transform/src/split.rs`.

## Context

A piece takes the fields that its pages show (ADR 4023), and to know which, every piece read the whole field tree: each field's object, its name with its parents' names before it, its kids.
A form of P pages with N fields, split into its pages, cost P × N readings. The structure tree is read once already (`structure::Hierarchy`), and a piece passes over what its
pages do not reach by the span of pages each element states.

## Decision

`FormFields` holds the tree, each field after everything under it, and is read before the pieces. A piece decides over that list which cross, in one pass with no object read, and holds one
bit of an answer for each. The names of those left behind, and whether a reference names one, are read from the shared list. A document that is not split into parts, `merge`'s, has its
fields read where they are asked for, as before.

What is still done for each piece grows with the whole form in two places: that pass, and the line that names every field left behind, which is as long as what it says.

## How it is held

`split::tests::the_fields_of_a_form_are_read_once_per_split` counts the readings. The pieces of a tagged form of 400 pages are the same bytes before and after, and the instruction count of
that split stands at `FormFields`.
