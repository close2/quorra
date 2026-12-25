# 10068 — A replacement is found by its place in the text and not by comparing

Status: accepted, 2026-12-24; built in `pdf-archive-convert` `fonts/photographed/pieces.rs` (`of_page`, `of_glyphs`) and `pdf-model`
`content/ledger.rs` (`Ledger::rewind`). Context: review 3292, finding C02. Test: `pieces_tests.rs`
(`a_page_of_replacements_is_looked_through_once`).

## The question

Each replaced sequence of a page was compared with each piece of its text, to find whether its glyphs are a piece already. Both
counts are the file's, and `/Span<</ActualText(a)>>BDC(x)Tj EMC` repeated deflates to almost nothing.

## Decision

What became of the glyphs under a span of the text is kept by the span, and a replacement looks its own up. Each glyph and each
replacement is looked at once.

| sequences of one glyph | looks before | looks now |
|---|---|---|
| 3 000, counted by the test | 4 501 500 and those of the glyphs | 6 000 |
| 200 000 | twenty thousand million | 400 000 |

The ledger's own list is in the order of the text with none inside another, so what a run takes back is taken from its end and not
looked for in the whole of it.

## Cost

A look is a search in a map, some eighteen comparisons for 200 000 entries.
