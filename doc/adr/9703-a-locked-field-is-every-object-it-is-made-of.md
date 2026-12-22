# 9703 — A locked field is every object it is made of, and a walk that was cut says so

Status: accepted. Session 3210. Review 3201 finding T04. Clauses: ISO 32000-2 §12.7.4.1, §12.8.2.4, Table 259.

## Context

`against_field_mdp` looked only at field dictionaries. A locked field whose `/V` was an indirect object, or whose
appearance stream was rewritten, had not changed; one dropped from `/Fields` was not seen; and a field below the walk's
depth was read as no field.

## Decision

1. `revision/form.rs` attributes to each field the objects its value and appearances are made of, in both states, and a
   field is named by both states' names (ADR 2996 holds). An object several fields share is covered where any is.
2. **A field that left the form, or whose widget left its page, has been modified.**
3. An entry a field inherits is the field's: where an ancestor's moved, every field beneath it has moved.
4. **The walk's two bounds are said.** Where the form is deeper or larger than they allow, no change is *outside* the
   lock: it is undecided, which withholds the word, and the report says why. The signature walk says the same of a
   signature it may not have reached.
