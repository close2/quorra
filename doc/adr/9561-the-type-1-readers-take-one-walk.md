# 9561 — The Type 1 readers take one walk

Status: accepted. Session 3179. Review 3167 findings F02, F08, F09. Clauses: ISO 32000-2 §9.9; Adobe Type 1 Font
Format sections 2.3, 2.4, 6.4, 8.4. Builds on ADRs 7237, 7373.

## Context

The judge of a Type 1 program called itself for each array filled as another's element, so 1.4 MB of
`1 array dup 0 ` overflowed the stack and ended the process. Each bracket left open was searched for to the end, each
`readstring` searched back to the start, each pass over `Subrs` found one more entry that finishes a glyph, and each
accented glyph searched every name. A charstring's departure copied the glyph's name, of any length, also where it
was then dropped.

## Decision

**No bound is needed where the work can be linear, so none is stated.**

- The arrays being filled are a list, not a call each. An array that is an element is kept without its own elements,
  which nothing judged reads.
- The tokeniser tells each opening bracket where it closes, one list of openers a kind, and remembers the name the
  last `{` followed.
- Which `Subrs` entries finish a glyph is followed from those that state `endchar` back along the calls.
- Glyph names are looked up in one index, the first glyph of a name kept, as a search finds.
- A departure is built only where there is room to keep it.

Tests: `hostile_cost_tests::nested_array_elements_are_judged_without_recursion`,
`brackets_left_open_are_matched_in_one_walk`, `each_readstring_does_not_search_back`;
`a_chain_of_finishing_entries_is_followed_once`, `the_bases_of_many_accented_glyphs_are_not_each_searched_for`,
`a_departure_past_the_number_kept_copies_no_name`.
