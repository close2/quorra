# 8309 — A /Differences name outside the Adobe Glyph List is named by the character its /ToUnicode states

Session 3013. Status: **accepted, built**. Widens ADR 1942 section 2 item 3 to the third paragraph
of ISO 19005-2 section 6.2.11.6 and ISO 19005-4 section 6.2.10.6
(`fonts/non-symbolic-truetype-differences-are-listed-names`, `doc/todo/72` section 2, item 8).
Context: ADRs 0816, 1942, 1943, 2520, 2540, 2590. Clauses: ISO 32000-2 §9.6.5.4, §9.10.3.

## The question

The row holds a non-symbolic TrueType font to a `/Differences` array "only when every name in it is
in the Adobe Glyph List" (the row's own wording of the paragraph; ADR 2540 reads *in the list* as
the 2002 list's rows, not the Specification's derived `uniXXXX` names). The todo listed it as ADR
0816's fence. It is not fenced: since ADR 2520 the restated `cmap` answers it, turning the font into
§9.6.5.4's symbolic font and copying its program with Mac Roman (1, 0) and Symbol (3, 0) subtables.
That answer changes a descriptor and a program and is bounded by 32 MiB of copied program. ADR 1942
already answers the neighbouring route row in the font dictionary alone.

## The reading

§9.6.5.4's non-symbolic route is, verbatim:

> - A character code shall be first mapped to a glyph name using the table described above.
> - The glyph name shall then be mapped to a Unicode value by consulting the Adobe Glyph List and Adobe Glyph List for New Fonts .
> - Finally, the Unicode value shall be mapped to a glyph description according to the (3, 1) subtable.

A name outside the list stops the route at its second step, so the glyph this reader drew for the
code came from a mapping of its choosing: the `post` table, or the character the `/ToUnicode`
states (ADR 1943). Where it came through the `/ToUnicode`, the file has said which character the
code is (§9.10.3), and the list's own name for that character takes the route to the glyph that
was drawn. That is ADR 1942's construction, with the name chosen for a different reason.

## Decision

1. `sites::standard_route_names` answers both rows (`STANDARD_ROUTE_NAME_ROWS`). For each font it
   also replaces, at its code, every `/Differences` name `pdf_font::encoding::is_listed` rejects,
   **shown or not**, because the row asks of every name in the array. The new name is the list's
   own for the code's one stated character, and only a listed name is accepted (no `uniXXXX`).
2. **The proof** is ADR 1942's, made wider: the font is loaded again with the array written, and
   every shown code and every renamed code must select the glyph it selected before by
   §9.6.5.4's own steps. The array written is then asked the validator's own question
   (`pdf_font::stated::unlisted_differences`), which must name nothing.
3. The row's answer becomes `OrStated(StandardRouteNames, TrueTypeCmapRestated)`. It moves from
   the restatement's own rows (`truetype_cmap::ANSWERED`) to the rows it answers where their own
   preparation refuses (`STANDARD_ROUTE_ROWS`), so a font the names answer is not also copied.
4. **The refusal stays where the names cannot be proved**, by name: no `/ToUnicode`, a code it maps
   to no character or to several, a character the list names nothing for (U+E000), or a glyph
   that moves. The restated `cmap` is then tried. Where both refuse, ADR 2590's rule gives the
   names' sentence, which now names both rows' conditions. The budget sentence stands at the
   rows only the restatement answers.
5. `Stated`, with `STANDARD_ROUTE_REINTERPRETS` widened by one sentence: a reader that took
   another mapping for an unlisted name drew another glyph before and draws this one now.

## Consequences

The program, the descriptor and the content streams are the producer's bytes. The census over
pdf.js, `doc/corpora` and the veraPDF corpus is in the round's record. The row had no refusal
there before this change; it moves documents from the restatement to the names, not from refused
to converted. Tests: `truetype_cmap::a_difference_outside_the_list_is_named_by_its_stated_character`
(three codes, one unshown) and `…whose_stated_character_the_list_does_not_name_is_restated_in_the_program`.
