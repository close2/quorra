# 8783 — An XML prefix is looked up in its own stack

Session 3073. Status: **accepted** and **built**. Context: XML Namespaces 1.0 sections 6.1 and 6.2;
CLAUDE.md principle 3; review 2499 finding G07; ADR 6053. Code: `crates/pdf-signature/src/xml.rs`
(`Declarations`, `resolve`). Tests: `pdf-signature`
`xml::tests::a_prefix_declared_before_many_others_is_found_in_one_read` and
`xml::tests::the_innermost_binding_of_a_prefix_wins_and_the_outer_returns_after_it`.

## Context

`resolve` found a prefix by scanning every binding in scope from the innermost out. A root declaring
`x` and then D other prefixes, with E children in `x:`, read E × D bindings, bounded only by the entry
budget: about 2.7 × 10^11 for a trusted list. 4 096 prefixes and 4 096 children read 16 789 506.

## Decision

The bindings are a map from prefix to a stack of values, innermost last, with the order of
declaration kept so that an element's close pops exactly its own. A lookup reads the top of one
stack, so the innermost open binding still wins and an outer one holds again once the inner element
closes, which is section 6.1's scoping. The same fixture reads 4 097 bindings, one per element.
