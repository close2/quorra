# 8799 — A scalar `bfrange` destination stops at 255 as a sequence does

> **Amended by ADR 10218**: a reader of text chooses the character the range counts on to; the file still states none.

Session 3075. Status: **accepted, built** (`pdf-font`'s `tounicode.rs`, `Span::defined_high`).
Audit 2331 finding N03; ADR 2972 (the sequence destination).

## The decision

ISO 32000-2 §9.10.3 states a `beginbfrange` with a string destination by its *last byte*: "the last
byte of the string shall be incremented for each consecutive code in the source code range", which
"shall not be incremented past 255; otherwise, the result of mapping is undefined". A destination
that is a sequence stopped at 255 (ADR 2972). A destination of one scalar was stored as a span and
answered by adding `code - low` to the scalar, which carries past the byte: `<00> <02> <00FE>` gave
code 2 U+0100. One sentence had two answers, one of them unstated.

One answer: the span's `high` is cut at insertion to the last code whose byte stays at or below 255.
While the byte does not carry, adding to the scalar *is* incrementing the last byte — for a surrogate
pair too, since the low surrogate's low byte is the last byte — so the arithmetic that answers a code
inside the span is unchanged. The codes cut off are the ones the clause calls undefined; leaving them
unmapped is its answer, the sequence path's, and not a repair. `ToUnicode::mappings` lists the cut
span, so a writer that re-emits a map writes the defined part.

## Proof

`tounicode::code_length_tests::a_scalar_destination_stops_at_255_as_a_sequence_does`: `<00FE>` and
`<006600FE>` over `<00> <02>` define codes 0 and 1 and leave code 2 unmapped alike, `states` is false
for code 2, and the listed span ends at 1. It failed before the change (code 2 read U+0100).
Not counted: whether a corpus `/ToUnicode` relied on the carry.

## A consumer

`pdf-archive`'s `private_use_codes` reads `ToUnicode::mappings`, so a span that would have carried out
of its last byte into the Private Use Area — `<10> <20> <DB7FDFF8>`, U+EFFF8 upward into U+F0000 — no
longer reports one: the codes that reached the area were the undefined ones. The test that held the
carrying span (`the_private_use_codes_are_read_off_the_statements`) now holds a span inside the area
and states that the carrying one reports nothing. Whether ISO 19005-2 §6.2.11.7.3 should be read as
also asking about the undefined codes is not decided here; it is asked as Q2586.
