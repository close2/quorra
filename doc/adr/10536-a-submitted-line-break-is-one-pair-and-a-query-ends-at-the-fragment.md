# 10536 — A submitted line break is one pair, and a query ends at the fragment

Status: accepted. Session 3397. Findings 2343-C09, 3206-W18. Clauses: ISO 32000-2 §12.6.4.8, §12.7.5.3, §12.7.6.2.

## Context

§12.7.6.2 leaves its HTML Form format to HTML 4.01 and its address to RFC 3986. A value's line break, which §12.7.5.3 lets a file spell as
a carriage return, a line feed or both, was sent as it was spelt. A GET put the form's data at the end of the address, after any fragment.

## Decision

1. HTML 4.01 section 17.13.4 says "Line breaks are represented as "CR LF" pairs" of the encoded form, and has a part of `multipart/form-data`
   end its lines so too. Each break of a value is one pair, in both. A file's own bytes are not touched.
2. RFC 3986 section 3.4 ends a query at the first number sign or the end of the address. The data goes before a fragment. A
   question mark after the number sign belongs to the fragment and opens no query.
3. An address that ends in `?` or `&` gets no second separator.
4. The position that `/IsMap` asks for is part of the query as well and goes before the fragment. §12.6.4.8 has it "appended to the URI to be
   resolved", and its example has no fragment; after one, the position would never reach the server it is meant for.

## Consequences

FDF and XFDF bodies keep their own rules for a line break.

Tests: `every_line_break_of_a_value_is_sent_as_one_pair`, `a_query_joins_an_existing_one_rather_than_starting_a_second`,
`is_map_puts_the_cursor_before_a_fragment`.
