# 9781 — A cost test counts what the slow form would do

Status: accepted. Session 3229. Review 3213 findings E14, E15 and E24. Amends ADRs 7885, 8742, 8743 and 9718.
Code: `crates/pdf-font/src` (`cff_reals.rs`, `cmap.rs`, `type1_conformance.rs`, `type1_widths.rs`,
`type1_hints_restated.rs`, `type1_conformance/charstrings.rs`), `crates/pdf-syntax/tests/hostile_shapes.rs`,
`crates/viewer-core/src/viewer/allowance/tests.rs`.

## Context

A bound on hostile input is asserted by a count and not by a clock, because a clock fails under load. Several
counts were raised where the fast form does its work, so the slow form put back would have been counted as
nothing and passed: the bisection's own closure counted a `CMap` lookup, one addition of a list's length counted
a DICT's walk, the making of an index counted a search of glyph names, and the one call of a function counted a
loop that would call it again and again. One fixture named the third site of a high finding and never reached
it, because the file did not open and the test accepted that. One bound had no test at all.

## Decision

1. **A count is raised by the step the slow form could not avoid**: the comparison, or the read of one element.
   Where the elements are compared, their type counts in its own `PartialEq` or `Ord` (`GlyphName`, as ADR 9718's
   `Offset`). Where they are read, the reader is handed a type whose only reading functions count (`DictTokens`,
   as ADR 9718's `Tokens`), and the walk back for a `readstring`'s procedure goes through that one too. Where a
   function answers for one element, the function counts and not its caller (`Span::ends_before`, `ending`,
   `GlyphName::copied`).
2. **A cost test states a lower bound beside the upper one.** A search rewritten past its counter reads low, and
   fails.
3. **A fixture's element is found last by the slow form.** The base glyph of five hundred accented glyphs was the
   second name in the program, so a search of the names cost two comparisons a glyph and passed.
4. **A test of what an opened document answers opens the document**: `expect`, and an assertion that the call
   returned what the fixture holds.

The newtypes cost nothing in the shipped program but one list of name references in `seac_bases`, which a caller
asks for once a program.

## What this does not reach

A type cannot stop code in its own module from reading its field. The types make the counted way the one at hand,
and the lower bound catches the other.

`Declarations::lookup` in `crates/pdf-signature/src/xml.rs` and `look_up` in `crates/xfa-form/src/xml.rs` count
calls in the same way. They are left as findings: each map is asked by a borrowed key, which a counting key type
would have to copy.

## Tests

`cff_reals_tests::a_dict_of_many_reals_before_one_operator_is_read_in_one_pass`,
`cmap::tests::a_code_in_the_last_of_many_ranges_is_found_by_bisection`,
`hostile_cost_tests::brackets_left_open_are_matched_in_one_walk` and `each_readstring_does_not_search_back`,
`type1_widths::tests::the_bases_of_many_accented_glyphs_are_not_each_searched_for`,
`type1_hints_restated`'s test of a chain of five thousand entries, `a_departure_past_the_number_kept_copies_no_name`;
`pdf-syntax`'s `hostile_shapes::damaged_dictionaries_open_to_the_end_are_read_in_one_pass`; `viewer-core`'s
`allowance::tests::one_click_hands_over_one_budget_of_related_files`.
