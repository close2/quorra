# 8181 — A sibling an import gave no value keeps its inherited value on save

Session 2997. Status: **accepted**, built in `crates/pdf-model/src/view/writing.rs`
(`ViewState::writes_its_own_value`, used by `keep_inherited`). Context: ADR 1796, ADR 2995, ADR 3965, ISO 32000-2
§12.7.4.1, §12.7.6.3, §12.7.8.3.2. Answers review 2387's Y09. Test: `pdf-model` `forms_suite`
`reset_beside_a_valueless_import::a_sibling_an_import_gave_no_value_keeps_its_inherited_value_on_save`.

## Context

A reset of one kid removes the nonterminal parent's `/V` (§12.7.6.3, "its V entry shall be removed"), and
`keep_inherited` moves that value onto every sibling §12.7.4.1 makes inherit it, except a field a later pass writes
a value of its own onto. It counted every imported field as such a field. Since ADR 3965 an FDF field that states
no `/V` replaces only what it states (§12.7.8.3.2), so no `/V` was written there either, and the saved sibling read
nothing where the view showed the inherited value.

## Decision

A field is left to a later pass only where that pass writes a `/V`: a typed value, or an import that stated one, in
either case not withheld as a password's (the same `obscured` predicate the passes use). Every other inheriting
sibling is given the parent's value, as before ADR 3965.

## Consequences

A password field whose typed value is withheld keeps the inherited value the file already gave it, moved one
dictionary down, which is the file's own statement rather than one this program chose.
