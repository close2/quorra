# 8382 — A code whose /ToUnicode states no listed character is named for a character the program's own subtable maps to its glyph

Session 3022. Status: **accepted, built**. Widens ADR 8309 (its decision 4) and ADR 1942 section 2
item 3 (`doc/todo/72` section 2, item 8's remainder). Context: ADRs 1942, 1943, 2520, 2540, 2590,
8309. Clauses: ISO 32000-2 §9.6.5.4, §9.10.2, §9.10.3, Annex D; ISO 19005-2 section 6.2.11.6 and
ISO 19005-4 section 6.2.10.6.

## The question

ADR 8309 renames a `/Differences` name outside the Adobe Glyph List to the list's name for the one
character the font's `/ToUnicode` states for its code. Where the `/ToUnicode` states several
characters (a ligature, "fi"), or one the list names nothing for (U+E000), the names refused and
the restated `cmap` (ADR 2520) was tried, which copies and rewrites the program.

## The reading

§9.6.5.4's route for a non-symbolic font is name, list, Unicode value, and then "the Unicode value
shall be mapped to a glyph description according to the (3, 1) subtable". So a listed name reaches
a glyph wherever the program's own (3, 1) subtable maps that name's character to it. That is a
statement the producer's program makes, not one this reader infers. §9.10.2 ranks the
`/ToUnicode` first among the ways to a code's text, so where it maps the code at all, the name
written decides the glyph and leaves the text alone. Where it maps the code to nothing, the second
method would read the text from the name written, which the file never stated. Annex D lists
names and their characters, and says nothing that would choose among them.

## Decision

1. `sites::Naming::listed_name` takes, in order: the list's name for the `/ToUnicode`'s one stated
   character (ADR 8309); or, where the `/ToUnicode` maps the code to anything, the list's name for
   the lowest character the program's (3, 1) subtable maps to the glyph this reader drew. Glyph 0,
   the missing glyph, is never named.
2. **Which character is a choice.** Any character the subtable maps to the glyph reaches it, and
   the text is the `/ToUnicode`'s either way. The lowest is taken so that the choice is fixed.
3. The proof is ADR 8309's, unchanged: the font reloads with the array written, every shown and
   every renamed code selects its glyph by the route, and the array passes the validator's predicate.
4. **The refusal stays**, by name, for a code the `/ToUnicode` does not map, and for a glyph no
   listed character reaches in the subtable. The restated `cmap` is tried next, as before.
5. `Stated`; `STANDARD_ROUTE_REINTERPRETS` gains one sentence for the new case.

## Consequences

The program, the descriptor and the content streams stay the producer's bytes. Test:
`truetype_cmap::a_difference_whose_to_unicode_states_a_ligature_is_named_by_the_programs_own_character`.
Liberation Sans's `uniFB01` is shown under a `/ToUnicode` "fi" and named `fi`, its glyph and text
unchanged. ADR 8309's U+E000 fixture drew code 65 as the "A" glyph, which a listed character
reaches, so the names now answer it. Its test now pins the limit with `uniF004`, a glyph the
subtable reaches from no character, and is renamed
`a_difference_whose_glyph_no_listed_character_reaches_is_restated_in_the_program`. The census is in
the round's record.
