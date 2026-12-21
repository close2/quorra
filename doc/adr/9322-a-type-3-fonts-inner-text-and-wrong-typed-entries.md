# 9322 — A Type 3 glyph's own text places no text-layer entry, and its malformed entries are said

Status: accepted. Session 3140. Answers review 2386's J03, J04 and J05. Extends ADR 3356. Clauses: ISO 32000-2
§9.6.4 and its Table 110, §7.3.10, §14.8.

## J03: the text layer

ADR 3356 keeps text that a glyph description shows out of the readback, the word-gap measure and the cursor.
Table 110 says the description is a content stream that "constructs and paints the glyph for that character", so
that text is how the outer glyph is drawn and is not text of the page. `place_in_text_layer` had no such gate. Every code a description showed
pushed a `Placed` entry: an empty span at the outer glyph's end, which selection highlighted and hit tests
weighed. The gate now stands there too, for both the entry and the reversed-run quad, under the same reason. §14.8
agrees: a tagged page's content is the page's own marked content, and a glyph's implementation marks nothing.

The fixture of `text_shown_inside_a_glyph_description_is_not_read_back` renamed the glyphs in `/Differences` and
not in `/CharProcs`, so no description ran and the test passed whatever the gate said. Its `/CharProcs` is now
keyed by the new names, as the new test's is.

## J04: `/FontMatrix`

Table 110 requires "[a]n array of six numbers". The six are positional. The reader used to drop non-numbers and
take the first six that remained, which moved every coefficient after a dropped element one place. Now an array
whose first six elements are not all numbers states no matrix and refuses as `NoFontMatrix`. An array of six
numbers followed by more is read from its first six, with `model/type3-font-matrix-long` recorded.

## J05: `/Resources` and `/CharProcs` values

§9.6.4 defines outcomes for a `/Resources` that is absent and for a glyph name "not present as a key in
CharProcs". A value present with the wrong type is a damaged entry. It is drawn as its absence is and recorded:
`model/type3-resources-not-a-dictionary` and `model/type3-glyph-not-a-stream`. A null value is absent (§7.3.10)
and says nothing. `pdf-archive` maps the three classes to section 5.1 alone.

Tests: `pdf-model` `type3::tests::a_font_matrix_not_of_six_numbers_is_said_or_refused` and
`a_wrong_typed_resources_or_glyph_is_said`; `text_suite`
`type3::text_shown_inside_a_glyph_description_places_no_text_layer_entry`, which failed with `["A", "", ":"]`
before the gate.
