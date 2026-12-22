# 9718 — Two font bounds are cuts, and a cost test names a counter that counts

Status: accepted. Session 3216. Review 3212 findings R06, R07. Amends ADRs 9560 and 9562. Clause: ISO 32000-2 §9.9.

## Context

ADR 9560 takes nothing apart of an sfnt whose records claim more than four times its bytes, and ADR 9562 replaces no Font
DICT where the DICTs locate more than 64 MiB of Private DICTs. Both answered as though there were nothing to repair.
A glyph that then draws wrong or not at all had no reason on any channel.

The test that a `cmap`'s records are not each compared with all asked the cost counter for "cmap offsets compared", and
no code added to a counter of that name. It read zero whatever the search did.

## Decision

1. **`font/sfnt-table-bytes` and `font/cff-private-dict-bytes` are bounds**, recorded on the document where a font
   is loaded, with what was asked and the figure. The validator lists both and the window says both (ADR 9717).
2. **A bound is recorded only where a repair would have been looked for**: a substituted face is not the document's
   program, and nothing is recorded of it.
3. **An archive that asks for a program as this reader draws it is refused by the bound's name**
   (`NotAsRead::PastABound`), not by "nothing was misstated", which nobody looked for.
4. **What a cost test counts is the comparison itself.** The offsets a `cmap`'s records are sorted by are a type whose
   ordering counts, and the Type 1 reader's tokens are read only through two functions that count, so a search written
   another way is counted too.
5. **`cost::of` refuses a counter nothing reached.** A test that expects zero has to reach the counter first, by
   adding nothing if need be.

With the search of all against all put back, the test fails at 2 147 385 345 comparisons; the bound it holds is 65 535
records at 55 comparisons each.

Tests: `hostile_cost_tests::a_directory_past_its_bound_is_a_cut`, `font_dicts_past_their_bound_are_a_cut`,
`the_records_of_a_cmap_are_not_each_compared_with_all`; conformance's
`every_bound_is_read_by_the_validator_as_not_fully_read`.
