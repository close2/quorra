# 11182 — The places of what a redaction took go with it

Status: accepted. Session 3478. Finding 3420-N01. Extends ADR 10699, which names a drawing its places still spell. Clauses: ISO 32000-2
§12.5.6.23, §8.4.2, §8.4.4, §9.4.1, §9.4.2. Code: `crates/pdf-transform/src/redact/positions.rs`.

## The question

A mark's place is stated by operators of its own: `cm`, `Td`, `Tm`, a clip. The mark went and they stayed. One says little; a plan of
two hundred symbols, each placed by its own `cm`, is still there as two hundred points.

## Decision

An operator of place goes where nothing that is left rests on it. That is asked once a stream, after its marks are cut.

1. **Between a `q` and its `Q` with no mark left**, every `cm` and every path that only clips goes. `Q` restores what they set.
2. **In a text object with no text left after a removal**, every `Td`, `TD`, `T*` and `Tm` goes, and the gaps that stood for the text.
3. **Between two pieces of text that are left**, what a later `Tm` replaces goes, and several `Td` become their sum. Where a `Tm` stood
   first it becomes the one matrix the next text needs. A gap on the line of text that is left stays, since it moves that text.
4. **`TD` leaves its leading** where a later line of the stream may read it, and there no moves are summed.
5. Fonts, colours and marked content stay: a later mark may rest on them.
6. **A clip taken so is not counted** among the rectangles the report says are left.

## What is left

A `cm` outside such a `q` stays, because every later mark is placed through it: a producer that undoes each `cm` by its inverse still
leaves the places. A picture blanked in part keeps its place, since it is still drawn. A tiling pattern's cell is not asked.

Not chosen: writing each mark that is left with a matrix of its own. It would rewrite what nobody marked.

Tests: `the_places_of_what_was_taken_go`, nine shapes, each compared outside the region pixel by pixel; and
`a_drawing_made_of_rectangles_is_named`, whose bars of a shading now leave nothing.
