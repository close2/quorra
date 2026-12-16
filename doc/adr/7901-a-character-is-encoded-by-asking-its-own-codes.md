# 7901 — A character is encoded by asking its own codes which glyph they reach

Session 2962. Status: **accepted**, in `crates/pdf-font/src/loading/codes.rs`. Context: ISO 32000-2
§12.7.4.3 (a processor writes a field's content stream), §9.10.2, §9.7.6.2; ADRs 0337 (the codespace
inverted), 3067 (a substituted composite font borrows a face per character), 5021 (a witness claims
what it counts); round 2951's slow `assembly` units.

## Context

`LoadedFont::code_for` answers which code draws a character, for §12.7.4.3's variable text. It was
built as one table on first use: every code the font's `CMap` states (up to `MAX_ADDRESSABLE_CODES`,
2^17) was asked what it means *and which glyph it reaches*, and the first code per character that
did both was kept. For a substituted composite font the second question is not a table lookup:
a character the stand-in face does not draw is a search of this machine's fonts (ADR 3067), memoised
per character. So the first field constructed in a font such as `Identity-H` or `UniJIS-UTF16-H`
searched the catalogue once for each of the codespace's characters the face lacked — 15 279 on the
fixture machine of `tests/borrowed_face.rs`, 5.9 s of a merge on this machine for one widget of a
fuzzed file (`assembly` slow unit `c00aaa4f…`), where the field's value is a few characters. The work
was the file's codespace times the machine's catalogue, not what the file asked to be written.

## Decision

The table keeps, for each character, every code that means it, in the walk's order; only meaning is
asked while it is built. `code_for(c)` then asks those codes alone, in order, which glyph they reach,
and returns the first that reaches one. The answer is the old table's answer by construction — the
same codes, considered in the same order, under the same two conditions — and the corpus test
`a_code_for_a_character_means_that_character` now goes through `code_for` itself. The machine is
searched for the characters a caller encodes, which is proportional to the text the document asks to
be written; the meaning walk stays bounded by `MAX_ADDRESSABLE_CODES` as before.

No budget is added: the work was disproportionate, not large, and a walk that no longer happens needs
no allowance.

## Consequences

- The table holds every meaningful code rather than one per character: at most
  `MAX_ADDRESSABLE_CODES` entries, a few megabytes in the worst case, for a font that constructs an
  appearance at all.
- The witness counts searches, not seconds (ADR 5021): `encoding_a_character_searches_the_machine_for_that_character_alone`
  in `tests/borrowed_face.rs` asserts that the fixture broker is asked for no character beyond the
  ones the tests show, and fails with 15 279 under the old construction.
