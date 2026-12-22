# 9637 — Two fonts over one descriptor are two programs where they disagree

Status: accepted. Session 3193. Review 3167 finding F07. Clauses: ISO 32000-2 §9.10.3, Table 119, §9.2.4,
§9.7.4.3, §9.8.1. Builds on ADRs 2378, 2461 and 2486.

## Context

A font whose collection is `Adobe-Identity` and whose program is absent is re-keyed: each CID it shows is given the
glyph of the character its own `/ToUnicode` states (ADR 2378). Two such fonts may name one descriptor, and the route
wrote one program for both, holding the union of what they show. Where the two stated different characters for one CID
the earlier font's entry replaced the later's, unasked, and the later font was archived showing another letter.

`/ToUnicode` is an entry of one Type 0 font (Table 119), and `/W` of one `CIDFont` (§9.7.4.3). Neither is a statement
about the descriptor.

## Decision

- Two fonts share the program where every CID both show has one character and one width in both.
- Where one CID differs, the later `CIDFont` is given a descriptor object of its own: the producer's entries, the
  program and the program's name. This is what the CJK pack's route does for widths (ADR 2461).
- A `CIDFont` met again is looked up at the descriptor this conversion gave it, by its own entry rather than by a scan
  of the descriptors written.
- Two Type 0 fonts over **one** `CIDFont` that state two characters for a CID are refused by a sentence naming the case.
  That dictionary holds one descriptor and one map, so it cannot show both; a second `CIDFont` would answer it and is
  not built.

Tests: `rekeyed::two_fonts_over_one_descriptor_each_draw_their_own_character`,
`two_fonts_over_one_descriptor_each_keep_their_own_width`,
`two_characters_for_one_cid_of_one_descendant_are_refused`.
