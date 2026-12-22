# 9622 — A depth is no bound on a graph that branches

Status: accepted. Session 3191. Finding 3176-S2. Clauses: ISO 32000-2 §7.3.10, §12.5.5, §12.7.4.2, §14.7.2. Builds on
ADRs 2154, 3925, 9598.

## Context

Six walks followed references to a depth of 4, 32 or 64 and counted nothing. An array naming the next one twice, 32
levels deep, is a file of a few hundred bytes and four thousand million paths. A seventh, the redaction's walk of the
structure tree, had the same shape and was not in the finding: a `/K` array written as an object gives each element
written directly in it a place under every element naming the array.

## Decision

**A walk that only collects reads each object once.** The families an alternate colour space names (`icc.rs`), and an
annotation's appearances in the search of what a page draws (`undrawn.rs`), keep a set of what they read and need no
depth.

**A comparison remembers the pairs it has shown the same** (`merge.rs`, `same_value`). Its depth stays, because a cycle
is a value it cannot show to be equal.

**A copy has a budget, and past it there is no copy.** A copy holds a shared array once for each place naming it, so
remembering does not make it small. A font's entries copied into a file of their own are held to 2^20 values, sixteen
for each of a composite font's 65 536 glyphs. Past that the font is refused by name rather than embedded without what
was cut. The rule was written twice, in `pdf-font` and in the converter, and is now `pdf_font`'s `ResolvedCopy`.

**The structure tree is read whole or the redaction refuses.** It reads 2^18 elements written directly and 64 nested in
one another. Before, elements nested deeper were passed over in silence, and with them descriptions of what the
redaction removes. An array two elements share is still read under both, because each must be written without its
descriptions. A split (ADR 3925) is not made where such an array is met twice.

Tests: `an_alternate_that_leads_back_to_itself_is_read_once`,
`an_appearance_dictionary_that_names_itself_ends_the_search`, `a_value_whose_arrays_name_one_another_is_compared_once`,
`a_copy_of_a_graph_is_refused_past_what_a_font_holds`, `elements_an_array_of_their_own_holds_end_and_are_refused`.
