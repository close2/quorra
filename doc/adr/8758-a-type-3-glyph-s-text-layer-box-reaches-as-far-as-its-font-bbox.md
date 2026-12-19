# 8758 — A Type 3 glyph's text-layer box reaches as far as its `/FontBBox`

Session 3070. Status: **accepted**. Context: review 2331's N04; ISO 32000-2 §9.6.4 Table 110,
§9.8.1 Table 120, §7.9.5.

The text layer's box for a glyph is its advance by the font's reach above and below the baseline. For a
font program that reach is Table 120's `/Ascent` and `/Descent`; those are "Required, except for Type 3
fonts", so a Type 3 glyph was given the em box, one em up and nothing down. But Table 110 requires
`/FontBBox` of a Type 3 font, "expressed in the glyph coordinate system", and that is the font's own
statement of where its marks fall: descenders were outside their selection and search highlight while
the file said where they were.

`Type3Font::extent` now carries the box's four corners through `/FontMatrix` and takes the highest and
lowest, so a sheared or turned glyph space still gives the box's reach. Table 110's own sentence decides
the fallback: "If all four elements of the rectangle are zero, a PDF processor shall make no assumptions
about glyph sizes based on the font bounding box." A box of four zeros, an absent or unreadable one,
and one whose reach is not finite give the em box, as a documented choice. Pixels do not move: no
drawing path reads the box (the ledger's §9.6.4 row says why that conforms).

Tests: `a_type3_glyphs_box_reaches_as_far_as_its_font_bbox` (fails before: 0 to 20, not -4 to 14) and
`a_type3_font_bbox_of_four_zeros_says_nothing_of_its_reach`.
