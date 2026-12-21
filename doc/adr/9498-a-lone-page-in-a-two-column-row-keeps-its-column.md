# 9498 — A lone page in a two-column row keeps its column

Status: accepted. Session 3162. Answers review 2340's O04. Clauses: ISO 32000-2 §7.7.2 (Table 29
`/PageLayout`).

## Context

Table 29's two-column values put odd-numbered pages on one side. Page one of `TwoColumnRight` and
`TwoPageRight` stands alone in row zero, and the last page of an odd count stands alone in the `…Left`
arrangements. `layout::measure` counted only the pages present and `lay` centred the row, so a lone
page stood in neither column.

## Decision

A two-column row holding one page is measured with an empty slot beside it, and the page stands on
the side Table 29 names: the right for row zero of an odd-on-the-right arrangement, the left
otherwise. The standard does not say how wide the empty place is; it is taken as the page's own width
plus the gap, the facing page of a book being the same size. That is a choice, not a reading.
`viewer-core/tests/destinations_in_a_row.rs`'s `a_lone_page_in_a_two_column_row_stands_in_its_column`
failed by 80 pixels before.
