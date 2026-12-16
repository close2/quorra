# 7825 — A hard hyphen at a line end divides a word on an untagged page

Session 2952, an audit round (review 2368, finding X06). Status: **accepted and built**
(`matches_at` and `Cursor::divides_a_line` in `crates/viewer-core/src/select.rs`; `Order`'s
`tagged`, filled by `Open::order_of` from the catalog's `/MarkInfo`; the tests
`select::tests::a_hard_hyphen_at_a_line_end_divides_a_word_on_an_untagged_page` and
`copy_and_find_agree::a_word_a_hard_hyphen_divided_at_a_line_end_is_found_on_an_untagged_page`).
Extends ADR 1100 §3.

## The question

ADR 1100 folds U+00AD in the search and leaves U+002D alone, because §14.8.2.3 obliges a tagged
document's writer to mark incidental hyphens as soft. A document that claims nothing makes no such
promise, and its incidental divisions are U+002D: `trans-` / `parency` was not found as
`transparency`.

## The reading

§14.8.2.3 distinguishes hard and soft hyphens only for a document conforming to tagged PDF, which
§14.8.1 says is one whose `/MarkInfo` has `/Marked true`. Outside that claim the standard says
nothing about what a U+002D at a line's end is.

## The decision, a choice

On a page of a document that does not claim §14.8.1, the matcher skips a U+002D that follows a
letter, is followed by whitespace holding a line break and then a lowercase letter, where the needle
does not ask for a hyphen there — with the break after it, as the soft hyphen is skipped. A capital
after the break begins a word of its own; a hyphen inside a line is the word's own; a needle that
states the hyphen is compared against it. Under the claim nothing changes. The readback and the copy
are not rewritten: the copy is the page's text, and the division is folded by the search alone. The
cost: a compound divided at its own hyphen (`well-` / `known`) is also found as `wellknown`, as every
common find bar finds it.
